use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, CardDesc, DividerDesc, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::app::DawAppState;
use crate::bridge::LOOP_LENGTH_TICKS;
use crate::views::{DawAction, KEY_PATTERN_CANVAS, KEY_TRACKS_CARD};

const PATTERN_WIDTH: f32 = 560.0;
const PATTERN_HEIGHT: f32 = 220.0;

pub fn build_tracks_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container().flex_grow(2.0).gap(8.0);
    view.container(ui_key!("daw_tracks_col"), col_desc, |col| {
        col.card(KEY_TRACKS_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_tracks_heading"),
                "音轨与乐段",
                TextStyle::sized(15.0),
            );
            card.divider(ui_key!("daw_tracks_div"), DividerDesc::rule());

            for (idx, track) in state.snapshot.tracks.iter().enumerate() {
                let is_selected = idx == state.snapshot.active_track_index;
                let row_key = ui_key!("daw_track_row") ^ (idx as u64 + 1);
                let sel_key = ui_key!("daw_track_sel") ^ (idx as u64 + 1);
                let mute_key = ui_key!("daw_track_mute") ^ (idx as u64 + 1);
                let solo_key = ui_key!("daw_track_solo") ^ (idx as u64 + 1);
                let gain_key = ui_key!("daw_track_gain") ^ (idx as u64 + 1);

                card.row(row_key, |row| {
                    let select_btn = ButtonDesc::list_item(track.name.clone(), is_selected)
                        .with_shell_icon(FluentIcon::Music)
                        .compact()
                        .with_accessible_name(format!("选择音轨 {}", track.name));
                    row.button_action(sel_key, select_btn, DawAction::SelectTrack(idx));

                    let mute_btn = ButtonDesc::toggle_button("静音", track.mute)
                        .with_shell_icon(if track.mute {
                            FluentIcon::VolumeMute
                        } else {
                            FluentIcon::Volume
                        })
                        .compact()
                        .with_accessible_name(format!("静音 {}", track.name));
                    row.button_action(mute_key, mute_btn, DawAction::ToggleTrackMute(idx));

                    let solo_btn = ButtonDesc::toggle_button("独奏", track.solo)
                        .compact()
                        .with_accessible_name(format!("独奏 {}", track.name));
                    row.button_action(solo_key, solo_btn, DawAction::ToggleTrackSolo(idx));

                    let gain_label = format!("{:+.1} dB", track.gain_db);
                    row.badge(gain_key, BadgeDesc::label(gain_label));
                });
            }

            card.divider(ui_key!("daw_pattern_div"), DividerDesc::rule());
            card.text(
                ui_key!("daw_pattern_title"),
                "MIDI 音符预览（4 小节循环）",
                TextStyle::sized(13.0),
            );

            let commands = build_pattern_draw_commands(state);
            card.canvas_draw_list(
                KEY_PATTERN_CANVAS,
                Some(Vec2::new(PATTERN_WIDTH, PATTERN_HEIGHT)),
                commands,
            );
            card.declare_semantic(KEY_PATTERN_CANVAS, Role::Canvas, "音符排列预览");
        });
    });
}

fn build_pattern_draw_commands(state: &DawAppState) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::new();
    let full_rect = Rect::new(0.0, 0.0, PATTERN_WIDTH, PATTERN_HEIGHT);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: full_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for bar in 1..4 {
        let x = (bar as f32 / 4.0) * PATTERN_WIDTH;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, PATTERN_HEIGHT),
            color: Draw2dColor::Token(Token::GRID),
            width: 1.0,
            opacity: 0.9,
        });
    }

    for beat in 1..16 {
        if beat % 4 == 0 {
            continue;
        }
        let x = (beat as f32 / 16.0) * PATTERN_WIDTH;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, 0.0),
            end: Vec2::new(x, PATTERN_HEIGHT),
            color: Draw2dColor::Token(Token::GRID),
            width: 0.75,
            opacity: 0.35,
        });
    }

    let min_pitch = 36.0_f32;
    let max_pitch = 84.0_f32;
    let pitch_span = max_pitch - min_pitch;

    for (idx, track) in state.snapshot.tracks.iter().enumerate() {
        let is_active = idx == state.snapshot.active_track_index;
        let fill_token = if track.mute {
            Token::DISABLED
        } else if is_active {
            Token::PRIMARY
        } else {
            Token::ACCENT
        };
        let opacity = if is_active { 0.95 } else { 0.45 };

        for note in &track.notes {
            let x = (note.start_tick as f32 / LOOP_LENGTH_TICKS as f32) * PATTERN_WIDTH;
            let w =
                ((note.duration_ticks as f32 / LOOP_LENGTH_TICKS as f32) * PATTERN_WIDTH).max(6.0);
            let norm_pitch = ((f32::from(note.pitch) - min_pitch) / pitch_span).clamp(0.0, 1.0);
            let y = (1.0 - norm_pitch) * (PATTERN_HEIGHT - 20.0) + 6.0;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 1.0, y, (w - 2.0).max(4.0), 10.0),
                radii: [3.0; 4],
                fill: Draw2dColor::Token(fill_token),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity,
            });
        }
    }

    let playhead_ratio =
        (state.snapshot.playhead_tick as f32 / LOOP_LENGTH_TICKS as f32).clamp(0.0, 1.0);
    let playhead_x = playhead_ratio * PATTERN_WIDTH;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, 0.0),
        end: Vec2::new(playhead_x, PATTERN_HEIGHT),
        color: Draw2dColor::Token(Token::WARNING),
        width: 2.0,
        opacity: 1.0,
    });

    cmds
}
