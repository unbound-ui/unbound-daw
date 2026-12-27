use serde_json::Value;
use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::{Project, Track};
use unbound_daw_dsp::{
    NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB,
    NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_IMAGER, NODE_KIND_FX_SVF_FILTER,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::layout::BottomDrawerTab;
use crate::views::meters::{
    METER_RED_THRESHOLD_DBFS, METER_YELLOW_THRESHOLD_DBFS, TrackMeterReading, WorkspaceTelemetry,
    dbfs_to_meter_norm, format_dbfs, linear_to_dbfs,
};
use crate::views::tracks::format_pan_label;
use crate::views::viewmodel::{WorkspaceAction, track_color_token};

pub const KEY_MIXER_PANEL: u64 = 0xD2B0_0001;
pub const KEY_MIXER_MASTER_CANVAS: u64 = 0xD2B0_0002;

pub const MIXER_FADER_MIN_DB: f64 = -60.0;
pub const MIXER_FADER_MAX_DB: f64 = 6.0;
pub const MIXER_FADER_DEFAULT_DB: f64 = 0.0;
pub const MAX_MIXER_FX_SLOTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxSlotSummary {
    pub node_id: PatchNodeId,
    pub short_label: &'static str,
    pub bypass: bool,
}

pub fn fader_db_to_norm(gain_db: f64) -> f32 {
    if !gain_db.is_finite() || gain_db <= MIXER_FADER_MIN_DB {
        return 0.0;
    }
    let clamped = gain_db.clamp(MIXER_FADER_MIN_DB, MIXER_FADER_MAX_DB);
    if clamped >= 0.0 {
        let t = clamped / MIXER_FADER_MAX_DB;
        (0.78 + 0.22 * t) as f32
    } else if clamped >= -12.0 {
        let t = (clamped + 12.0) / 12.0;
        (0.50 + 0.28 * t) as f32
    } else if clamped >= -24.0 {
        let t = (clamped + 24.0) / 12.0;
        (0.28 + 0.22 * t) as f32
    } else {
        let t = (clamped - MIXER_FADER_MIN_DB) / (-24.0 - MIXER_FADER_MIN_DB);
        (0.28 * t) as f32
    }
}

pub fn fader_norm_to_db(norm: f32) -> f64 {
    if !norm.is_finite() || norm <= 0.0 {
        return MIXER_FADER_MIN_DB;
    }
    let n = f64::from(norm.clamp(0.0, 1.0));
    if n >= 0.78 {
        ((n - 0.78) / 0.22) * MIXER_FADER_MAX_DB
    } else if n >= 0.50 {
        -12.0 + ((n - 0.50) / 0.28) * 12.0
    } else if n >= 0.28 {
        -24.0 + ((n - 0.28) / 0.22) * 12.0
    } else {
        MIXER_FADER_MIN_DB + (n / 0.28) * (-24.0 - MIXER_FADER_MIN_DB)
    }
}

pub fn step_fader_db(current_db: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    let step = if fine_shift { 0.1 } else { 1.0 };
    let delta = if wheel_steps.is_finite() {
        f64::from(wheel_steps) * step
    } else {
        0.0
    };
    (current_db + delta).clamp(MIXER_FADER_MIN_DB, MIXER_FADER_MAX_DB)
}

pub fn step_pan(current_pan: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    let step = if fine_shift { 0.02 } else { 0.1 };
    let delta = if wheel_steps.is_finite() {
        f64::from(wheel_steps) * step
    } else {
        0.0
    };
    (current_pan + delta).clamp(-1.0, 1.0)
}

pub fn step_send_db(current_db: f64, wheel_steps: f32, fine_shift: bool) -> f64 {
    step_fader_db(current_db, wheel_steps, fine_shift)
}

pub fn is_fx_node_kind(kind_id: &str) -> bool {
    matches!(
        kind_id,
        NODE_KIND_FX_PARAMETRIC_EQ
            | NODE_KIND_FX_COMPRESSOR
            | NODE_KIND_FX_STEREO_DELAY
            | NODE_KIND_FX_REVERB
            | NODE_KIND_FX_SVF_FILTER
            | NODE_KIND_FX_SOFT_LIMITER
            | NODE_KIND_FX_STEREO_CHORUS
            | NODE_KIND_FX_STEREO_IMAGER
    )
}

pub fn fx_node_short_label(kind_id: &str) -> &'static str {
    match kind_id {
        NODE_KIND_FX_PARAMETRIC_EQ => "均衡",
        NODE_KIND_FX_COMPRESSOR => "压缩",
        NODE_KIND_FX_STEREO_DELAY => "延迟",
        NODE_KIND_FX_REVERB => "混响",
        NODE_KIND_FX_SVF_FILTER => "滤波",
        NODE_KIND_FX_SOFT_LIMITER => "限幅",
        NODE_KIND_FX_STEREO_CHORUS => "合唱",
        NODE_KIND_FX_STEREO_IMAGER => "声场",
        _ => "效果",
    }
}

pub fn collect_track_fx_slots(track: &Track) -> Vec<FxSlotSummary> {
    track
        .patch
        .nodes
        .values()
        .filter(|node| is_fx_node_kind(node.kind.as_str()))
        .take(MAX_MIXER_FX_SLOTS)
        .map(|node| FxSlotSummary {
            node_id: node.id,
            short_label: fx_node_short_label(node.kind.as_str()),
            bypass: node.bypass,
        })
        .collect()
}

pub fn format_gain_diff_badge(before_db: f64, after_db: f64) -> String {
    format!("{before_db:+.1} → {after_db:+.1} dB")
}

fn find_track_gain_diff(overlay: &DiffOverlaySnapshot, track_id: TrackId) -> Option<(f64, f64)> {
    let tid = track_id.get().to_string();
    for item in &overlay.param_overlays {
        if item.scope == "track" && item.entity_id == tid && item.path == "gain_db" {
            let before = item.before.as_ref().and_then(Value::as_f64)?;
            let after = item.after.as_ref().and_then(Value::as_f64)?;
            return Some((before, after));
        }
    }
    None
}

pub fn build_mixer_panel(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_mixer_panel_with_diff(project, telemetry, master_peak_l, master_peak_r, None, view);
}

pub fn build_mixer_panel_with_diff(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(8.0);
    view.container(KEY_MIXER_PANEL, panel_desc, |row| {
        for (idx, track) in project.tracks.values().enumerate() {
            let meter = telemetry.track_meter(track.id.get());
            let gain_diff = diff_overlay.and_then(|d| find_track_gain_diff(d, track.id));
            build_track_mixer_strip(track, idx, meter, gain_diff, row);
        }

        let master_desc = RawNodeDesc::container()
            .width(Dim::px(124.0))
            .height(Dim::percent(100.0))
            .gap(4.0);
        row.container(ui_key!("daw_mixer_master_col"), master_desc, |col| {
            col.card(
                ui_key!("daw_mixer_master_card"),
                CardDesc::default(),
                |card| {
                    card.text(
                        ui_key!("daw_mixer_master_label"),
                        "主总线",
                        TextStyle::sized(12.0),
                    );
                    let cmds = build_mixer_strip_draw_commands(
                        master_peak_l,
                        master_peak_r,
                        Token::PRIMARY,
                        84.0,
                        112.0,
                    );
                    card.canvas_draw_list(
                        KEY_MIXER_MASTER_CANVAS,
                        Some(Vec2::new(84.0, 112.0)),
                        cmds,
                    );
                    card.declare_semantic(KEY_MIXER_MASTER_CANVAS, Role::Meter, "混音台主总线电平");
                    let peak_db = linear_to_dbfs(master_peak_l.max(master_peak_r));
                    card.badge(
                        ui_key!("daw_mixer_master_db"),
                        BadgeDesc::label(format_dbfs(peak_db)),
                    );
                },
            );
        });
    });
}

fn build_track_mixer_strip(
    track: &Track,
    idx: usize,
    meter: TrackMeterReading,
    gain_diff: Option<(f64, f64)>,
    view: &mut ViewBuilder<'_>,
) {
    let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9);
    let col_desc = RawNodeDesc::container()
        .width(Dim::px(132.0))
        .height(Dim::percent(100.0))
        .gap(4.0);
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
                if !fx_slots.is_empty() {
                    let fx_col_desc = RawNodeDesc::container().width(Dim::percent(100.0)).gap(2.0);
                    card.container(ui_key!("daw_mix_fx_box") ^ seed, fx_col_desc, |fx_col| {
                        for (slot_idx, slot) in fx_slots.iter().enumerate() {
                            let slot_seed = seed ^ ((slot_idx as u64 + 1) * 0x1021);
                            fx_col.row(ui_key!("daw_mix_fx_row") ^ slot_seed, |fx_row| {
                                let open_btn = ButtonDesc::new(Rect::ZERO, slot.short_label)
                                    .with_variant(ButtonVariant::Subtle)
                                    .compact()
                                    .with_accessible_name(format!(
                                        "打开 {} {}",
                                        track.name.as_str(),
                                        slot.short_label
                                    ));
                                fx_row.button_action(
                                    ui_key!("daw_mix_fx_open") ^ slot_seed,
                                    open_btn,
                                    WorkspaceAction::SetBottomDrawerTab(BottomDrawerTab::Whitebox),
                                );

                                let bypass_btn = ButtonDesc::toggle_button("旁路", slot.bypass)
                                    .compact()
                                    .with_accessible_name(format!(
                                        "切换 {} {} 旁路",
                                        track.name.as_str(),
                                        slot.short_label
                                    ));
                                fx_row.button_action(
                                    ui_key!("daw_mix_fx_byp") ^ slot_seed,
                                    bypass_btn,
                                    WorkspaceAction::ToggleFxNodeBypass {
                                        track_id: track.id,
                                        node_id: slot.node_id,
                                    },
                                );
                            });
                        }
                    });
                }

                card.row(ui_key!("daw_mix_knobs") ^ seed, |knobs| {
                    let pan_text = format!("声像 {}", format_pan_label(track.pan.get()));
                    let pan_btn = ButtonDesc::new(Rect::ZERO, pan_text)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("复位 {} 声像", track.name.as_str()));
                    knobs.button_action(
                        ui_key!("daw_mix_pan_btn") ^ seed,
                        pan_btn,
                        WorkspaceAction::SetTrackPan {
                            track_id: track.id,
                            pan: 0.0,
                        },
                    );

                    if let Some((&send_id, send)) = track.sends.iter().next() {
                        let send_label = format!("发送 {:+.0}", send.gain_db.get());
                        let send_btn = ButtonDesc::toggle_button(send_label, send.enabled)
                            .compact()
                            .with_accessible_name(format!("切换 {} 发送量", track.name.as_str()));
                        knobs.button_action(
                            ui_key!("daw_mix_send_btn") ^ seed,
                            send_btn,
                            WorkspaceAction::ToggleTrackSendEnabled {
                                track_id: track.id,
                                send_id,
                            },
                        );
                    } else {
                        knobs.badge(
                            ui_key!("daw_mix_send_idle") ^ seed,
                            BadgeDesc::label("发送量 -∞"),
                        );
                    }
                });

                let cmds = build_mixer_strip_with_fader_draw_commands(
                    meter.peak_l,
                    meter.peak_r,
                    track.gain_db.get(),
                    gain_diff,
                    track_color_token(track.color_index),
                    104.0,
                    92.0,
                );
                let canvas_key = ui_key!("daw_mix_meter") ^ seed;
                card.canvas_draw_list(canvas_key, Some(Vec2::new(104.0, 92.0)), cmds);
                card.declare_semantic(
                    canvas_key,
                    Role::Meter,
                    format!("{} 推子与电平", track.name.as_str()),
                );

                card.row(ui_key!("daw_mix_ms") ^ seed, |ms| {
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
            },
        );
    });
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
        fill: Draw2dColor::Token(accent),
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
        fill: Draw2dColor::Token(accent),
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
