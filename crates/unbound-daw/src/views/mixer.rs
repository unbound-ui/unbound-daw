use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, CardDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_daw_core::model::{Project, Track};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::meters::{
    METER_RED_THRESHOLD_DBFS, METER_YELLOW_THRESHOLD_DBFS, TrackMeterReading, WorkspaceTelemetry,
    dbfs_to_meter_norm, format_dbfs, linear_to_dbfs,
};
use crate::views::viewmodel::{WorkspaceAction, track_color_token};

pub const KEY_MIXER_PANEL: u64 = 0xD2B0_0001;
pub const KEY_MIXER_MASTER_CANVAS: u64 = 0xD2B0_0002;

pub fn build_mixer_panel(
    project: &Project,
    telemetry: &WorkspaceTelemetry,
    master_peak_l: f32,
    master_peak_r: f32,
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
            build_track_mixer_strip(track, idx, meter, row);
        }

        let master_desc = RawNodeDesc::container()
            .width(Dim::px(116.0))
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
                        72.0,
                        112.0,
                    );
                    card.canvas_draw_list(
                        KEY_MIXER_MASTER_CANVAS,
                        Some(Vec2::new(72.0, 112.0)),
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
    view: &mut ViewBuilder<'_>,
) {
    let seed = (idx as u64 + 1).wrapping_mul(0x9E37_79B9);
    let col_desc = RawNodeDesc::container()
        .width(Dim::px(108.0))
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
                let cmds = build_mixer_strip_draw_commands(
                    meter.peak_l,
                    meter.peak_r,
                    track_color_token(track.color_index),
                    64.0,
                    96.0,
                );
                let canvas_key = ui_key!("daw_mix_meter") ^ seed;
                card.canvas_draw_list(canvas_key, Some(Vec2::new(64.0, 96.0)), cmds);
                card.declare_semantic(
                    canvas_key,
                    Role::Meter,
                    format!("{} 电平", track.name.as_str()),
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
                });

                let gain_text = format!("{:+.1} dB", track.gain_db.get());
                card.badge(ui_key!("daw_mix_gain") ^ seed, BadgeDesc::label(gain_text));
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
    let yellow_norm = dbfs_to_meter_norm(METER_YELLOW_THRESHOLD_DBFS);
    let red_norm = dbfs_to_meter_norm(METER_RED_THRESHOLD_DBFS);

    for (x, peak) in [(left_x, peak_l), (right_x, peak_r)] {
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

    cmds
}
