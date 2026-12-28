use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::Track;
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
    linear_to_dbfs,
};
use crate::views::mixer::MIXER_FADER_DEFAULT_DB;
use crate::views::mixer::fader_math::{fader_db_to_norm, format_gain_diff_badge};
use crate::views::mixer::fx_sends::{
    build_fx_slots_section, build_pan_send_row, collect_track_fx_slots,
};
use crate::views::viewmodel::{WorkspaceAction, track_color_draw};

pub const MIXER_STRIP_WIDTH_PX: f32 = 138.0;
pub const MIXER_STRIP_BOTTOM_PADDING_PX: f32 = 8.0;

pub const fn compute_mixer_fader_canvas_height(fx_slot_count: usize) -> f32 {
    match fx_slot_count {
        0 => 88.0,
        1 | 2 => 72.0,
        _ => 60.0,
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
