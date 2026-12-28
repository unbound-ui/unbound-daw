use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, CardDesc, Dim, DividerDesc, RawNodeDesc, Role, TextStyle,
    ui_key,
};
use unbound_daw_core::audio_record::AudioRecordState;
use unbound_daw_core::model::Track;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::app::DawAppState;
use crate::bridge::{DEFAULT_SAMPLE_RATE_HZ, LOOP_LENGTH_TICKS};
use crate::views::freeze_panel::{
    FreezeBadgeProps, FreezePanelAction, FreezeWorkspaceState, build_freeze_status_badge,
    track_scoped_key,
};
use crate::views::project_ux::track_audio_record_badges;
use crate::views::viewmodel::{
    MAX_TRACK_COLOR_INDEX, TRACK_COLOR_COUNT, WorkspaceAction, track_color_draw, track_color_label,
};
use crate::views::{DawAction, KEY_PATTERN_CANVAS, KEY_TRACKS_CARD};

const PATTERN_WIDTH: f32 = 680.0;
const PATTERN_HEIGHT: f32 = 340.0;

pub const fn is_dark_theme(theme: ThemeKind) -> bool {
    !matches!(theme, ThemeKind::Light)
}

pub fn format_pan_label(pan: f64) -> String {
    if pan.abs() < 0.03 {
        "C".to_string()
    } else if pan < 0.0 {
        format!("L{:.0}", (-pan * 100.0).round())
    } else {
        format!("R{:.0}", (pan * 100.0).round())
    }
}

pub fn build_tracks_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container()
        .flex_grow(2.2)
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(ui_key!("daw_tracks_col"), col_desc, |col| {
        col.card(KEY_TRACKS_CARD, CardDesc::default(), |card| {
            card.text(
                ui_key!("daw_tracks_heading"),
                "多轨编曲与乐段总览",
                TextStyle::sized(14.0),
            );
            card.divider(ui_key!("daw_tracks_div"), DividerDesc::rule());

            for (idx, track) in state.snapshot.tracks.iter().enumerate() {
                let is_selected = idx == state.snapshot.active_track_index;
                let row_key = ui_key!("daw_track_row") ^ (idx as u64 + 1);
                let sel_key = ui_key!("daw_track_sel") ^ (idx as u64 + 1);
                let mute_key = ui_key!("daw_track_mute") ^ (idx as u64 + 1);
                let solo_key = ui_key!("daw_track_solo") ^ (idx as u64 + 1);
                let gain_key = ui_key!("daw_track_gain") ^ (idx as u64 + 1);
                let pan_key = ui_key!("daw_track_pan") ^ (idx as u64 + 1);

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

                    let pan_label = format_pan_label(track.pan);
                    row.badge(pan_key, BadgeDesc::label(pan_label));
                });
            }

            card.divider(ui_key!("daw_pattern_div"), DividerDesc::rule());
            card.text(
                ui_key!("daw_pattern_title"),
                "编曲时间轴与 MIDI 音符预览（4 小节循环）",
                TextStyle::sized(12.0),
            );

            let commands = build_pattern_draw_commands(state);
            card.canvas_draw_list(
                KEY_PATTERN_CANVAS,
                Some(Vec2::new(PATTERN_WIDTH, PATTERN_HEIGHT)),
                commands,
            );
            card.declare_semantic(KEY_PATTERN_CANVAS, Role::Canvas, "编曲时间轴与音符预览");
        });
    });
}

pub fn build_track_header_list(
    tracks: &[&Track],
    selected_track_id: Option<unbound_daw_core::id::TrackId>,
    header_width_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_track_header_list_with_audio_record(
        tracks,
        selected_track_id,
        header_width_px,
        None,
        view,
    );
}

pub fn build_track_header_list_with_audio_record(
    tracks: &[&Track],
    selected_track_id: Option<unbound_daw_core::id::TrackId>,
    header_width_px: f32,
    audio_record_state: Option<&AudioRecordState>,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .width(Dim::px(header_width_px))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(ui_key!("daw_arr_track_headers"), col_desc, |col| {
        col.row(ui_key!("daw_arr_track_toolbar"), |bar| {
            bar.text(
                ui_key!("daw_arr_track_title"),
                format!("音轨（{}）", tracks.len()),
                TextStyle::sized(13.0),
            );
            let next_color = (tracks.len() % TRACK_COLOR_COUNT) as u8;
            let add_btn = ButtonDesc::new(Rect::ZERO, "新增音轨")
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name("新增音轨");
            bar.button_action(
                ui_key!("daw_arr_add_track"),
                add_btn,
                WorkspaceAction::AddTrack {
                    name: format!("音轨 {}", tracks.len() + 1),
                    color_index: next_color,
                },
            );
        });

        for (idx, track) in tracks.iter().enumerate() {
            let is_selected = selected_track_id == Some(track.id);
            let seed = (idx as u64 + 1).wrapping_mul(0x517C_C1B7);
            let next_color = (track.color_index + 1) % (MAX_TRACK_COLOR_INDEX + 1);
            let row_desc = RawNodeDesc::container()
                .width(Dim::percent(100.0))
                .fill(if is_selected {
                    Token::SURFACE_RAISED.raw()
                } else {
                    Token::SURFACE_SUNKEN.raw()
                })
                .gap(4.0);
            col.container(ui_key!("daw_arr_th_box") ^ seed, row_desc, |box_col| {
                box_col.row(ui_key!("daw_arr_th_top") ^ seed, |top| {
                    let select_btn =
                        ButtonDesc::list_item(track.name.as_str().to_string(), is_selected)
                            .compact()
                            .with_accessible_name(format!("选择音轨 {}", track.name.as_str()));
                    top.button_action(
                        ui_key!("daw_arr_th_sel") ^ seed,
                        select_btn,
                        WorkspaceAction::SelectTrack { track_id: track.id },
                    );

                    let color_btn =
                        ButtonDesc::new(Rect::ZERO, track_color_label(track.color_index))
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("切换 {} 轨色", track.name.as_str()));
                    top.button_action(
                        ui_key!("daw_arr_th_color") ^ seed,
                        color_btn,
                        WorkspaceAction::SetTrackColor {
                            track_id: track.id,
                            color_index: next_color,
                        },
                    );
                });

                box_col.row(ui_key!("daw_arr_th_ctrl") ^ seed, |ctrl| {
                    let arm_btn = ButtonDesc::toggle_button("录", track.record_arm.armed)
                        .compact()
                        .with_accessible_name(format!("录音待命 {}", track.name.as_str()));
                    ctrl.button_action(
                        ui_key!("daw_arr_th_arm") ^ seed,
                        arm_btn,
                        WorkspaceAction::ToggleTrackRecordArm { track_id: track.id },
                    );

                    let mute_btn = ButtonDesc::toggle_button("M", track.mute)
                        .compact()
                        .with_accessible_name(format!("静音 {}", track.name.as_str()));
                    ctrl.button_action(
                        ui_key!("daw_arr_th_m") ^ seed,
                        mute_btn,
                        WorkspaceAction::ToggleTrackMute { track_id: track.id },
                    );

                    let solo_btn = ButtonDesc::toggle_button("S", track.solo)
                        .compact()
                        .with_accessible_name(format!("独奏 {}", track.name.as_str()));
                    ctrl.button_action(
                        ui_key!("daw_arr_th_s") ^ seed,
                        solo_btn,
                        WorkspaceAction::ToggleTrackSolo { track_id: track.id },
                    );

                    if track.record_arm.armed {
                        ctrl.badge(
                            ui_key!("daw_arr_th_arm_badge") ^ seed,
                            BadgeDesc::label("待录"),
                        );
                    }

                    if let Some(rec_state) = audio_record_state {
                        for (b_idx, label) in track_audio_record_badges(rec_state, track.id)
                            .into_iter()
                            .enumerate()
                        {
                            ctrl.badge(
                                ui_key!("daw_arr_th_audio_rec_badge") ^ seed ^ (b_idx as u64 + 1),
                                BadgeDesc::label(label),
                            );
                        }
                    }

                    ctrl.badge(
                        ui_key!("daw_arr_th_gain") ^ seed,
                        BadgeDesc::label(format!("{:+.1} dB", track.gain_db.get())),
                    );
                    ctrl.badge(
                        ui_key!("daw_arr_th_pan") ^ seed,
                        BadgeDesc::label(format_pan_label(track.pan.get())),
                    );

                    if tracks.len() > 1 {
                        let del_btn = ButtonDesc::new(Rect::ZERO, "删")
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("删除音轨 {}", track.name.as_str()));
                        ctrl.button_action(
                            ui_key!("daw_arr_th_del") ^ seed,
                            del_btn,
                            WorkspaceAction::RemoveTrack { track_id: track.id },
                        );
                    }
                });

                box_col.row(ui_key!("daw_arr_th_freeze") ^ seed, |frz| {
                    let freeze_snap = FreezeWorkspaceState::default()
                        .freeze_snapshot_for_track(track, DEFAULT_SAMPLE_RATE_HZ);
                    let badge_props = FreezeBadgeProps {
                        track_id: track.id,
                        track_name: track.name.as_str().to_string(),
                        snapshot: freeze_snap,
                        compact: true,
                        theme: ThemeKind::Dark,
                    };
                    build_freeze_status_badge(&badge_props, frz);
                    let bounce_btn = ButtonDesc::new(Rect::ZERO, "并轨")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!("原地并轨 {}", track.name.as_str()));
                    frz.button_action(
                        track_scoped_key(ui_key!("daw_arr_th_bounce"), track.id),
                        bounce_btn,
                        FreezePanelAction::OpenBounceDialog { track_id: track.id },
                    );
                });
            });
        }
    });
}

fn build_pattern_draw_commands(state: &DawAppState) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::new();
    let ruler_h = 22.0;
    let full_rect = Rect::new(0.0, 0.0, PATTERN_WIDTH, PATTERN_HEIGHT);
    let dark = is_dark_theme(state.theme);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: full_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(1.0, 1.0, PATTERN_WIDTH - 2.0, ruler_h),
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if state.snapshot.loop_enabled {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 3.0, PATTERN_WIDTH - 4.0, 6.0),
            fill: Draw2dColor::Token(Token::PRIMARY),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.78,
        });
    }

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
            start: Vec2::new(x, ruler_h),
            end: Vec2::new(x, PATTERN_HEIGHT),
            color: Draw2dColor::Token(Token::GRID),
            width: 0.75,
            opacity: 0.35,
        });
    }

    let min_pitch = 36.0_f32;
    let max_pitch = 84.0_f32;
    let pitch_span = max_pitch - min_pitch;
    let body_h = PATTERN_HEIGHT - ruler_h - 14.0;

    for (idx, track) in state.snapshot.tracks.iter().enumerate() {
        let is_active = idx == state.snapshot.active_track_index;
        let fill_color = if track.mute {
            Draw2dColor::Token(Token::DISABLED)
        } else {
            track_color_draw(idx as u8, dark)
        };
        let opacity = if is_active { 0.95 } else { 0.50 };

        for note in &track.notes {
            let x = (note.start_tick as f32 / LOOP_LENGTH_TICKS as f32) * PATTERN_WIDTH;
            let w =
                ((note.duration_ticks as f32 / LOOP_LENGTH_TICKS as f32) * PATTERN_WIDTH).max(6.0);
            let norm_pitch = ((f32::from(note.pitch) - min_pitch) / pitch_span).clamp(0.0, 1.0);
            let y = ruler_h + 6.0 + (1.0 - norm_pitch) * body_h;
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x + 1.0, y, (w - 2.0).max(4.0), 10.0),
                radii: [3.0; 4],
                fill: fill_color,
                stroke: Draw2dColor::Token(if is_active {
                    Token::ON_PRIMARY
                } else {
                    Token::NONE
                }),
                stroke_width: if is_active { 0.75 } else { 0.0 },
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
