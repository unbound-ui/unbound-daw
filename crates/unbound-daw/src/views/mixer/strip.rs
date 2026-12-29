use std::collections::BTreeMap;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::BusId;
use unbound_daw_core::model::{BusTarget, MixerBus, Track};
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
    COPY_MIXER_BTN_MUTE, COPY_MIXER_BTN_REC_ARM, COPY_MIXER_BTN_RESET_COMPACT,
    COPY_MIXER_BTN_RESET_ZERO_DB, COPY_MIXER_BTN_SOLO, COPY_MIXER_GR_RESET_PEAK,
    COPY_MIXER_GR_TITLE, format_acc_mute, format_acc_record_arm, format_acc_reset_fader,
    format_acc_reset_pan, format_acc_solo, format_acc_track_gr, format_acc_track_meter,
    format_route_target_label,
};
use crate::views::mixer::fader_math::{fader_db_to_norm, format_gain_diff_badge};
use crate::views::mixer::fx_drag::{FxDragState, collect_track_fx_details};
use crate::views::mixer::fx_sends::{
    build_fx_slots_section, build_pan_send_row, build_panorama_fx_slots_section,
    collect_track_fx_slots, format_compact_pan_label,
};
use crate::views::mixer::gr_meter::{
    ChannelGrTelemetry, build_gr_meter_draw_commands, build_standalone_gr_meter_draw_commands,
    format_gr_readout,
};
use crate::views::mixer::send_matrix::{
    available_send_target_buses, build_send_matrix_section, collect_track_send_slots,
};
use crate::views::mixer::{MIXER_FADER_DEFAULT_DB, MixerPanoramaAction};
use crate::views::viewmodel::{WorkspaceAction, track_color_draw};

pub const MIXER_STRIP_WIDTH_PX: f32 = 138.0;
pub const MIXER_PANORAMA_STRIP_WIDTH_PX: f32 = 184.0;
pub const MIXER_STRIP_BOTTOM_PADDING_PX: f32 = 8.0;
pub const MIXER_PANORAMA_MIN_FADER_HEIGHT_PX: f32 = 140.0;
pub const MIXER_PANORAMA_MAX_FADER_HEIGHT_PX: f32 = 240.0;
pub const MIXER_PANORAMA_FADER_SCALE_TICKS_DB: [f64; 6] = [6.0, 0.0, -6.0, -12.0, -24.0, -48.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MixerLayoutMode {
    #[default]
    Compact,
    Panorama,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerSectionVisibility {
    pub show_fx_inserts: bool,
    pub show_send_matrix: bool,
    pub show_dynamics_routing: bool,
}

impl Default for MixerSectionVisibility {
    fn default() -> Self {
        Self {
            show_fx_inserts: true,
            show_send_matrix: true,
            show_dynamics_routing: true,
        }
    }
}

impl MixerSectionVisibility {
    pub const fn compact_default() -> Self {
        Self {
            show_fx_inserts: true,
            show_send_matrix: false,
            show_dynamics_routing: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixerStripGeometry {
    pub strip_width_px: f32,
    pub canvas_width_px: f32,
    pub fader_height_px: f32,
    pub gr_bar_width_px: f32,
    pub show_gr_bar_in_canvas: bool,
}

pub const fn compute_mixer_fader_canvas_height(fx_slot_count: usize) -> f32 {
    match fx_slot_count {
        0 => 88.0,
        1 | 2 => 72.0,
        _ => 60.0,
    }
}

pub fn compute_mixer_strip_geometry(
    mode: MixerLayoutMode,
    sections: MixerSectionVisibility,
    fx_slot_count: usize,
    send_slot_count: usize,
    viewport_height_px: f32,
) -> MixerStripGeometry {
    match mode {
        MixerLayoutMode::Compact => MixerStripGeometry {
            strip_width_px: MIXER_STRIP_WIDTH_PX,
            canvas_width_px: 108.0,
            fader_height_px: compute_mixer_fader_canvas_height(fx_slot_count),
            gr_bar_width_px: 8.0,
            show_gr_bar_in_canvas: sections.show_dynamics_routing,
        },
        MixerLayoutMode::Panorama => {
            let vh = if viewport_height_px.is_finite() {
                viewport_height_px.max(360.0)
            } else {
                680.0
            };
            let fx_budget = if sections.show_fx_inserts {
                26.0 + (fx_slot_count.min(4) as f32) * 32.0
            } else {
                0.0
            };
            let send_budget = if sections.show_send_matrix {
                24.0 + (send_slot_count.min(3) as f32) * 44.0
            } else {
                0.0
            };
            let dyn_budget = if sections.show_dynamics_routing {
                54.0
            } else {
                0.0
            };
            let chrome_budget = 148.0 + fx_budget + send_budget + dyn_budget;
            let fader_h = (vh - chrome_budget).clamp(
                MIXER_PANORAMA_MIN_FADER_HEIGHT_PX,
                MIXER_PANORAMA_MAX_FADER_HEIGHT_PX,
            );
            MixerStripGeometry {
                strip_width_px: MIXER_PANORAMA_STRIP_WIDTH_PX,
                canvas_width_px: 152.0,
                fader_height_px: fader_h,
                gr_bar_width_px: 12.0,
                show_gr_bar_in_canvas: true,
            }
        }
    }
}

pub fn resolve_track_route_label(track: &Track, buses: &BTreeMap<BusId, MixerBus>) -> String {
    match track.output_target {
        BusTarget::Master => format_route_target_label(None),
        BusTarget::Bus(bus_id) => {
            let name = buses.get(&bus_id).map(|b| b.name.as_str());
            format_route_target_label(name)
        }
    }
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
                    format_acc_track_meter(track.name.as_str()),
                );

                let ms_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(3.0);
                card.container(ui_key!("daw_mix_ms") ^ seed, ms_desc, |ms| {
                    let mute_btn = ButtonDesc::toggle_button(COPY_MIXER_BTN_MUTE, track.mute)
                        .compact()
                        .with_accessible_name(format_acc_mute(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_m") ^ seed,
                        mute_btn,
                        WorkspaceAction::ToggleTrackMute { track_id: track.id },
                    );

                    let solo_btn = ButtonDesc::toggle_button(COPY_MIXER_BTN_SOLO, track.solo)
                        .compact()
                        .with_accessible_name(format_acc_solo(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_s") ^ seed,
                        solo_btn,
                        WorkspaceAction::ToggleTrackSolo { track_id: track.id },
                    );

                    let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_MIXER_BTN_RESET_COMPACT)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format_acc_reset_fader(track.name.as_str()));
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

#[expect(clippy::too_many_arguments)]
pub fn build_panorama_track_strip(
    track: &Track,
    buses: &BTreeMap<BusId, MixerBus>,
    idx: usize,
    meter: TrackMeterReading,
    gr_telemetry: ChannelGrTelemetry,
    gain_diff: Option<(f64, f64)>,
    mode: MixerLayoutMode,
    sections: MixerSectionVisibility,
    active_drag: Option<&FxDragState>,
    viewport_height_px: f32,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9);
    let fx_details = collect_track_fx_details(track);
    let send_slots = collect_track_send_slots(track, buses);
    let available_buses = available_send_target_buses(track, buses);
    let geom = compute_mixer_strip_geometry(
        mode,
        sections,
        fx_details.len(),
        send_slots.len(),
        viewport_height_px,
    );

    let col_desc = RawNodeDesc::container()
        .width(Dim::px(geom.strip_width_px))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(0.0, 0.0, 0.0, MIXER_STRIP_BOTTOM_PADDING_PX))
        .gap(4.0);
    view.container(ui_key!("daw_mix_pano_col") ^ seed, col_desc, |col| {
        col.card(
            ui_key!("daw_mix_pano_card") ^ seed,
            CardDesc::default(),
            |card| {
                let accent = track_color_draw(track.color_index, is_dark);
                let header_bar = vec![Draw2dCommand::RoundedRect {
                    rect: Rect::new(0.0, 0.0, geom.canvas_width_px, 5.0),
                    radii: [2.5; 4],
                    fill: accent,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 1.0,
                }];
                card.canvas_draw_list(
                    ui_key!("daw_mix_pano_accent") ^ seed,
                    Some(Vec2::new(geom.canvas_width_px, 5.0)),
                    header_bar,
                );

                card.text(
                    ui_key!("daw_mix_pano_name") ^ seed,
                    track.name.as_str().to_string(),
                    TextStyle::sized(12.5),
                );
                card.badge(
                    ui_key!("daw_mix_pano_route") ^ seed,
                    BadgeDesc::label(resolve_track_route_label(track, buses)),
                );

                if sections.show_fx_inserts {
                    build_panorama_fx_slots_section(
                        track,
                        &fx_details,
                        active_drag,
                        seed,
                        geom.canvas_width_px,
                        is_dark,
                        MixerPanoramaAction::FxSlot,
                        card,
                    );
                }

                if sections.show_send_matrix {
                    build_send_matrix_section(
                        track,
                        &send_slots,
                        &available_buses,
                        seed,
                        geom.canvas_width_px,
                        is_dark,
                        MixerPanoramaAction::SendMatrix,
                        card,
                    );
                }

                if sections.show_dynamics_routing {
                    let dyn_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(3.0);
                    card.container(ui_key!("daw_mix_pano_dyn") ^ seed, dyn_desc, |dyn_col| {
                        let pan_btn =
                            ButtonDesc::new(Rect::ZERO, format_compact_pan_label(track.pan.get()))
                                .with_variant(ButtonVariant::Subtle)
                                .compact()
                                .with_accessible_name(format_acc_reset_pan(track.name.as_str()));
                        dyn_col.button_action(
                            ui_key!("daw_mix_pano_pan") ^ seed,
                            pan_btn,
                            MixerPanoramaAction::SetTrackPan {
                                track_id: track.id,
                                pan: 0.0,
                            },
                        );

                        if mode == MixerLayoutMode::Panorama {
                            let gr_w = geom.canvas_width_px;
                            let gr_h = 46.0;
                            let gr_cmds = build_standalone_gr_meter_draw_commands(
                                gr_telemetry,
                                gr_w,
                                gr_h,
                                is_dark,
                            );
                            let gr_key = ui_key!("daw_mix_pano_gr_card") ^ seed;
                            dyn_col.canvas_draw_list(gr_key, Some(Vec2::new(gr_w, gr_h)), gr_cmds);
                            dyn_col.declare_semantic(
                                gr_key,
                                Role::Meter,
                                format_acc_track_gr(track.name.as_str()),
                            );
                            if gr_telemetry.is_active() {
                                let reset_gr_btn =
                                    ButtonDesc::new(Rect::ZERO, COPY_MIXER_GR_RESET_PEAK)
                                        .with_variant(ButtonVariant::Subtle)
                                        .compact()
                                        .with_accessible_name(format!(
                                            "清零 {} 压缩增益衰减峰值",
                                            track.name.as_str()
                                        ));
                                dyn_col.button_action(
                                    ui_key!("daw_mix_pano_gr_reset") ^ seed,
                                    reset_gr_btn,
                                    MixerPanoramaAction::ResetChannelGrPeak { track_id: track.id },
                                );
                            }
                        } else {
                            dyn_col.badge(
                                ui_key!("daw_mix_pano_gr_badge") ^ seed,
                                BadgeDesc::label(format!(
                                    "{COPY_MIXER_GR_TITLE} {}",
                                    format_gr_readout(gr_telemetry)
                                )),
                            );
                        }
                    });
                }

                let cmds = build_panorama_strip_canvas_draw_commands(
                    meter.peak_l,
                    meter.peak_r,
                    track.gain_db.get(),
                    gain_diff,
                    gr_telemetry,
                    accent,
                    geom,
                    is_dark,
                );
                let canvas_key = ui_key!("daw_mix_pano_canvas") ^ seed;
                card.canvas_draw_list(
                    canvas_key,
                    Some(Vec2::new(geom.canvas_width_px, geom.fader_height_px)),
                    cmds,
                );
                card.declare_semantic(
                    canvas_key,
                    Role::Meter,
                    format_acc_track_meter(track.name.as_str()),
                );

                let peak_db = linear_to_dbfs(meter.peak_l.max(meter.peak_r));
                let readout_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(3.0);
                card.container(
                    ui_key!("daw_mix_pano_readouts") ^ seed,
                    readout_row,
                    |rrow| {
                        if let Some((before_db, after_db)) = gain_diff {
                            rrow.badge(
                                ui_key!("daw_mix_pano_gain_diff") ^ seed,
                                BadgeDesc::label(format_gain_diff_badge(before_db, after_db)),
                            );
                        } else {
                            rrow.badge(
                                ui_key!("daw_mix_pano_gain") ^ seed,
                                BadgeDesc::label(format!("{:+.1} dB", track.gain_db.get())),
                            );
                        }
                        rrow.badge(
                            ui_key!("daw_mix_pano_peak") ^ seed,
                            BadgeDesc::label(format_dbfs(peak_db)),
                        );
                    },
                );

                let ms_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(3.0);
                card.container(ui_key!("daw_mix_pano_ms") ^ seed, ms_desc, |ms| {
                    let mute_btn = ButtonDesc::toggle_button(COPY_MIXER_BTN_MUTE, track.mute)
                        .compact()
                        .with_accessible_name(format_acc_mute(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_pano_m") ^ seed,
                        mute_btn,
                        MixerPanoramaAction::ToggleTrackMute { track_id: track.id },
                    );

                    let solo_btn = ButtonDesc::toggle_button(COPY_MIXER_BTN_SOLO, track.solo)
                        .compact()
                        .with_accessible_name(format_acc_solo(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_pano_s") ^ seed,
                        solo_btn,
                        MixerPanoramaAction::ToggleTrackSolo { track_id: track.id },
                    );

                    let arm_btn =
                        ButtonDesc::toggle_button(COPY_MIXER_BTN_REC_ARM, track.record_arm.armed)
                            .compact()
                            .with_accessible_name(format_acc_record_arm(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_pano_arm") ^ seed,
                        arm_btn,
                        MixerPanoramaAction::ToggleTrackRecordArm { track_id: track.id },
                    );

                    let reset_label = if mode == MixerLayoutMode::Panorama {
                        COPY_MIXER_BTN_RESET_ZERO_DB
                    } else {
                        COPY_MIXER_BTN_RESET_COMPACT
                    };
                    let reset_btn = ButtonDesc::new(Rect::ZERO, reset_label)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format_acc_reset_fader(track.name.as_str()));
                    ms.button_action(
                        ui_key!("daw_mix_pano_reset") ^ seed,
                        reset_btn,
                        MixerPanoramaAction::SetTrackGainDb {
                            track_id: track.id,
                            gain_db: MIXER_FADER_DEFAULT_DB,
                        },
                    );
                });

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
                    snapshot: freeze_snap,
                    compact: true,
                    theme,
                };
                build_freeze_status_badge(&badge_props, card);
            },
        );
    });
}

#[expect(clippy::too_many_arguments)]
pub fn build_panorama_strip_canvas_draw_commands(
    peak_l: f32,
    peak_r: f32,
    gain_db: f64,
    gain_diff: Option<(f64, f64)>,
    gr_telemetry: ChannelGrTelemetry,
    accent: Draw2dColor,
    geom: MixerStripGeometry,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let width = geom.canvas_width_px.max(96.0);
    let height = geom.fader_height_px.max(60.0);
    let mut cmds = Vec::with_capacity(48);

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
    let fader_cx = 28.0;

    for tick_db in MIXER_PANORAMA_FADER_SCALE_TICKS_DB {
        let norm = fader_db_to_norm(tick_db);
        let y = track_y + track_h * (1.0 - norm);
        let is_zero = tick_db.abs() < 0.01;
        let half_w = if is_zero { 13.0 } else { 8.0 };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(fader_cx - half_w, y),
            end: Vec2::new(fader_cx + half_w, y),
            color: Draw2dColor::Token(if is_zero {
                Token::OUTLINE_STRONG
            } else {
                Token::OUTLINE
            }),
            width: if is_zero { 1.4 } else { 0.75 },
            opacity: if is_zero { 0.92 } else { 0.5 },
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
            rect: Rect::new(fader_cx - 4.0, lo_y, 8.0, (hi_y - lo_y).max(2.0)),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.55,
        });
    }

    let thumb_norm = fader_db_to_norm(gain_db);
    let thumb_h = 10.0;
    let thumb_y = (track_y + track_h * (1.0 - thumb_norm) - thumb_h * 0.5)
        .clamp(track_y, track_y + track_h - thumb_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(fader_cx - 12.0, thumb_y, 24.0, thumb_h),
        radii: [2.5; 4],
        fill: accent,
        stroke: Draw2dColor::Token(Token::ON_PRIMARY),
        stroke_width: 1.0,
        opacity: 0.98,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(fader_cx - 9.0, thumb_y + thumb_h * 0.5),
        end: Vec2::new(fader_cx + 9.0, thumb_y + thumb_h * 0.5),
        color: Draw2dColor::Token(Token::ON_PRIMARY),
        width: 1.2,
        opacity: 0.9,
    });

    let meter_left_x = 56.0;
    let gr_reserved = if geom.show_gr_bar_in_canvas {
        geom.gr_bar_width_px + 8.0
    } else {
        0.0
    };
    let bar_w = ((width - meter_left_x - gr_reserved - 12.0) * 0.5).clamp(8.0, 22.0);
    let meter_right_x = meter_left_x + bar_w + 4.0;
    push_stereo_meter_bars(
        &mut cmds,
        [(meter_left_x, peak_l), (meter_right_x, peak_r)],
        track_y,
        bar_w,
        track_h,
    );

    if geom.show_gr_bar_in_canvas {
        let gr_x = meter_right_x + bar_w + 6.0;
        let gr_w = (width - gr_x - 6.0).clamp(6.0, geom.gr_bar_width_px);
        build_gr_meter_draw_commands(
            gr_telemetry,
            Rect::new(gr_x, track_y, gr_w, track_h),
            is_dark,
            &mut cmds,
        );
    }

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
