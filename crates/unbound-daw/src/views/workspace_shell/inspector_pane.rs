use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, DividerDesc, RawNodeDesc, Role, ScrollViewConfig,
    TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::tracks::is_dark_theme;
use crate::views::workspace_shell::copy::{
    COPY_ACC_METER_SUMMARY, COPY_ACC_RIGHT_INSPECTOR, COPY_INSPECTOR_BTN_FREEZE,
    COPY_INSPECTOR_BTN_MUTE, COPY_INSPECTOR_BTN_SOLO, COPY_INSPECTOR_BTN_UNFREEZE,
    COPY_INSPECTOR_CLIP_ELASTIC, COPY_INSPECTOR_CLIP_ELASTIC_OFF, COPY_INSPECTOR_CLIP_ELASTIC_ON,
    COPY_INSPECTOR_CLIP_GAIN, COPY_INSPECTOR_CLIP_LENGTH, COPY_INSPECTOR_CLIP_NAME,
    COPY_INSPECTOR_CLIP_POSITION, COPY_INSPECTOR_CLIP_TRANSPOSE,
    COPY_INSPECTOR_CLIP_TRANSPOSE_DOWN, COPY_INSPECTOR_CLIP_TRANSPOSE_UP, COPY_INSPECTOR_TAB_CLIP,
    COPY_INSPECTOR_TAB_TRACK, COPY_INSPECTOR_TITLE, COPY_INSPECTOR_TRACK_COLOR,
    COPY_INSPECTOR_TRACK_FREEZE, COPY_INSPECTOR_TRACK_FROZEN, COPY_INSPECTOR_TRACK_GAIN,
    COPY_INSPECTOR_TRACK_INPUT, COPY_INSPECTOR_TRACK_LIVE, COPY_INSPECTOR_TRACK_NAME,
    COPY_INSPECTOR_TRACK_OUTPUT, COPY_INSPECTOR_TRACK_PAN, COPY_METER_LEFT_CHANNEL,
    COPY_METER_PEAK_HOLD, COPY_METER_RIGHT_CHANNEL, COPY_METER_STATUS_CLIP, COPY_METER_STATUS_SAFE,
    COPY_METER_SUMMARY_TITLE, format_clip_length, format_clip_position, format_db_value,
    format_pan_value, format_transpose_semitones,
};
use crate::views::workspace_shell::state::WorkspaceShellState;
use crate::views::workspace_shell::types::{
    ClipInspectorData, InspectorContext, KEY_INSPECTOR_CLIP_CARD, KEY_INSPECTOR_CLIP_ELASTIC_BTN,
    KEY_INSPECTOR_CLIP_TRANSPOSE_DOWN_BTN, KEY_INSPECTOR_CLIP_TRANSPOSE_UP_BTN,
    KEY_INSPECTOR_METER_CANVAS, KEY_INSPECTOR_METER_CARD, KEY_INSPECTOR_MODE_SWITCH,
    KEY_INSPECTOR_PANE, KEY_INSPECTOR_SCROLL, KEY_INSPECTOR_TRACK_CARD,
    KEY_INSPECTOR_TRACK_COLOR_CANVAS, KEY_INSPECTOR_TRACK_FREEZE_BTN, KEY_INSPECTOR_TRACK_MUTE_BTN,
    KEY_INSPECTOR_TRACK_SOLO_BTN, MeterSummaryData, TrackInspectorData, WorkspaceShellAction,
    workspace_shell_key,
};

pub fn build_meter_summary_commands(
    meter: MeterSummaryData,
    canvas_w: f32,
    canvas_h: f32,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_w.max(100.0);
    let h = canvas_h.max(36.0);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([234, 239, 247, 255])
    };
    let track_bg = if dark {
        Draw2dColor::Rgba([38, 44, 58, 255])
    } else {
        Draw2dColor::Rgba([214, 222, 234, 255])
    };

    let bar_fill = |db: f32| -> Draw2dColor {
        if db >= -1.0 {
            Draw2dColor::Token(Token::ERROR)
        } else if db >= -6.0 {
            Draw2dColor::Token(Token::WARNING)
        } else {
            Draw2dColor::Token(Token::SUCCESS)
        }
    };

    let norm = |db: f32| -> f32 { ((db + 60.0) / 60.0).clamp(0.0, 1.0) };
    let pad = 4.0;
    let inner_w = (w - pad * 2.0).max(20.0);
    let bar_h = ((h - pad * 3.0) * 0.5).max(8.0);

    let left_w = inner_w * norm(meter.left_peak_db);
    let right_w = inner_w * norm(meter.right_peak_db);
    let hold_x = pad + inner_w * norm(meter.peak_hold_db);

    let mut cmds = Vec::with_capacity(8);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: bg,
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, pad, inner_w, bar_h),
        radii: [2.0; 4],
        fill: track_bg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    if left_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pad, pad, left_w, bar_h),
            radii: [2.0; 4],
            fill: bar_fill(meter.left_peak_db),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }
    let second_y = pad * 2.0 + bar_h;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, second_y, inner_w, bar_h),
        radii: [2.0; 4],
        fill: track_bg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    if right_w > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(pad, second_y, right_w, bar_h),
            radii: [2.0; 4],
            fill: bar_fill(meter.right_peak_db),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(hold_x, pad),
        end: Vec2::new(hold_x, h - pad),
        color: if meter.clipping {
            Draw2dColor::Token(Token::ERROR)
        } else {
            Draw2dColor::Token(Token::ACCENT)
        },
        width: 1.5,
        opacity: 0.95,
    });
    cmds
}

pub fn build_inspector_pane(
    state: &WorkspaceShellState,
    rect: Rect,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let pad = if compact { 6.0 } else { 8.0 };
    let is_track = matches!(state.inspector_context, InspectorContext::Track(_));

    let pane_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.width()))
        .height(Dim::px(rect.height()))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(pad, pad, pad, pad))
        .gap(6.0);

    view.container(KEY_INSPECTOR_PANE, pane_desc, |pane| {
        pane.text(
            workspace_shell_key("ws_inspector_header_title"),
            COPY_INSPECTOR_TITLE,
            TextStyle::sized(13.0),
        );

        let switch_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        pane.container(KEY_INSPECTOR_MODE_SWITCH, switch_desc, |row| {
            let track_btn = ButtonDesc::toggle_button(COPY_INSPECTOR_TAB_TRACK, is_track)
                .compact()
                .with_accessible_name(COPY_INSPECTOR_TAB_TRACK);
            row.button_action(
                workspace_shell_key("ws_inspector_mode_track_btn"),
                track_btn,
                WorkspaceShellAction::SwitchInspectorToTrack,
            );

            let clip_btn = ButtonDesc::toggle_button(COPY_INSPECTOR_TAB_CLIP, !is_track)
                .compact()
                .with_accessible_name(COPY_INSPECTOR_TAB_CLIP);
            row.button_action(
                workspace_shell_key("ws_inspector_mode_clip_btn"),
                clip_btn,
                WorkspaceShellAction::SwitchInspectorToClip,
            );
        });
        pane.declare_semantic(
            KEY_INSPECTOR_MODE_SWITCH,
            Role::TabList,
            COPY_INSPECTOR_TITLE,
        );

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(6.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        let meter_w = (rect.width() - pad * 2.0 - 16.0).max(140.0);
        pane.scroll_view(KEY_INSPECTOR_SCROLL, scroll_cfg, |sv| {
            match &state.inspector_context {
                InspectorContext::Track(track) => build_track_inspector_card(track, meter_w, sv),
                InspectorContext::Clip(clip) => build_clip_inspector_card(clip, sv),
            }
            sv.divider(
                workspace_shell_key("ws_inspector_meter_div"),
                DividerDesc::rule(),
            );
            build_meter_summary_card(state.meter_summary, meter_w, dark, sv);
        });
    });

    view.declare_semantic(KEY_INSPECTOR_PANE, Role::Group, COPY_ACC_RIGHT_INSPECTOR);
}

fn build_track_inspector_card(
    track: &TrackInspectorData,
    card_inner_w: f32,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
        .gap(5.0);
    view.container(KEY_INSPECTOR_TRACK_CARD, card_desc, |card| {
        card.text(
            workspace_shell_key("ws_track_name_row"),
            format!("{COPY_INSPECTOR_TRACK_NAME}：{}", track.name),
            TextStyle::sized(12.0),
        );
        let swatch_w = card_inner_w.clamp(80.0, 180.0);
        let swatch_cmds = vec![Draw2dCommand::RoundedRect {
            rect: Rect::new(0.0, 0.0, swatch_w, 8.0),
            radii: [4.0; 4],
            fill: Draw2dColor::Rgba(track.color_rgba),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 0.5,
            opacity: 1.0,
        }];
        card.canvas_draw_list(
            KEY_INSPECTOR_TRACK_COLOR_CANVAS,
            Some(Vec2::new(swatch_w, 8.0)),
            swatch_cmds,
        );
        card.declare_semantic(
            KEY_INSPECTOR_TRACK_COLOR_CANVAS,
            Role::Canvas,
            COPY_INSPECTOR_TRACK_COLOR,
        );
        card.text(
            workspace_shell_key("ws_track_gain_row"),
            format!(
                "{COPY_INSPECTOR_TRACK_GAIN}：{}",
                format_db_value(track.gain_db)
            ),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_track_pan_row"),
            format!(
                "{COPY_INSPECTOR_TRACK_PAN}：{}",
                format_pan_value(track.pan)
            ),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_track_in_row"),
            format!("{COPY_INSPECTOR_TRACK_INPUT}：{}", track.input_route),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_track_out_row"),
            format!("{COPY_INSPECTOR_TRACK_OUTPUT}：{}", track.output_route),
            TextStyle::sized(11.5),
        );
        let freeze_status = if track.frozen {
            COPY_INSPECTOR_TRACK_FROZEN
        } else {
            COPY_INSPECTOR_TRACK_LIVE
        };
        card.badge(
            workspace_shell_key("ws_track_freeze_badge"),
            BadgeDesc::label(format!("{COPY_INSPECTOR_TRACK_FREEZE}：{freeze_status}")),
        );

        let actions_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        card.container(
            workspace_shell_key("ws_track_action_row"),
            actions_desc,
            |row| {
                let mute_btn = ButtonDesc::toggle_button(COPY_INSPECTOR_BTN_MUTE, track.muted)
                    .compact()
                    .with_accessible_name("切换轨道静音状态");
                row.button_action(
                    KEY_INSPECTOR_TRACK_MUTE_BTN,
                    mute_btn,
                    WorkspaceShellAction::ToggleTrackMute,
                );

                let solo_btn = ButtonDesc::toggle_button(COPY_INSPECTOR_BTN_SOLO, track.soloed)
                    .compact()
                    .with_accessible_name("切换轨道独奏状态");
                row.button_action(
                    KEY_INSPECTOR_TRACK_SOLO_BTN,
                    solo_btn,
                    WorkspaceShellAction::ToggleTrackSolo,
                );

                let freeze_label = if track.frozen {
                    COPY_INSPECTOR_BTN_UNFREEZE
                } else {
                    COPY_INSPECTOR_BTN_FREEZE
                };
                let freeze_btn = ButtonDesc::new(Rect::ZERO, freeze_label)
                    .with_variant(if track.frozen {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name("切换轨道冻结状态");
                row.button_action(
                    KEY_INSPECTOR_TRACK_FREEZE_BTN,
                    freeze_btn,
                    WorkspaceShellAction::ToggleTrackFreeze,
                );
            },
        );
    });
    view.declare_semantic(
        KEY_INSPECTOR_TRACK_CARD,
        Role::Group,
        COPY_INSPECTOR_TAB_TRACK,
    );
}

fn build_clip_inspector_card(clip: &ClipInspectorData, view: &mut ViewBuilder<'_>) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 8.0, 8.0, 8.0))
        .gap(5.0);
    view.container(KEY_INSPECTOR_CLIP_CARD, card_desc, |card| {
        card.text(
            workspace_shell_key("ws_clip_name_row"),
            format!("{COPY_INSPECTOR_CLIP_NAME}：{}", clip.name),
            TextStyle::sized(12.0),
        );
        card.text(
            workspace_shell_key("ws_clip_pos_row"),
            format!(
                "{COPY_INSPECTOR_CLIP_POSITION}：{}",
                format_clip_position(clip.start_bar, clip.start_beat)
            ),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_clip_len_row"),
            format!(
                "{COPY_INSPECTOR_CLIP_LENGTH}：{}",
                format_clip_length(clip.length_bars)
            ),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_clip_transpose_row"),
            format!(
                "{COPY_INSPECTOR_CLIP_TRANSPOSE}：{}",
                format_transpose_semitones(clip.transpose_semitones)
            ),
            TextStyle::sized(11.5),
        );
        card.text(
            workspace_shell_key("ws_clip_gain_row"),
            format!(
                "{COPY_INSPECTOR_CLIP_GAIN}：{}",
                format_db_value(clip.gain_db)
            ),
            TextStyle::sized(11.5),
        );
        let elastic_text = if clip.elastic_stretch_enabled {
            COPY_INSPECTOR_CLIP_ELASTIC_ON
        } else {
            COPY_INSPECTOR_CLIP_ELASTIC_OFF
        };
        card.badge(
            workspace_shell_key("ws_clip_elastic_badge"),
            BadgeDesc::label(format!("{COPY_INSPECTOR_CLIP_ELASTIC}：{elastic_text}")),
        );

        let actions_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        card.container(
            workspace_shell_key("ws_clip_action_row"),
            actions_desc,
            |row| {
                let down_btn = ButtonDesc::new(Rect::ZERO, COPY_INSPECTOR_CLIP_TRANSPOSE_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("片段移调降低一个半音");
                row.button_action(
                    KEY_INSPECTOR_CLIP_TRANSPOSE_DOWN_BTN,
                    down_btn,
                    WorkspaceShellAction::AdjustClipTranspose(-1),
                );

                let up_btn = ButtonDesc::new(Rect::ZERO, COPY_INSPECTOR_CLIP_TRANSPOSE_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("片段移调升高一个半音");
                row.button_action(
                    KEY_INSPECTOR_CLIP_TRANSPOSE_UP_BTN,
                    up_btn,
                    WorkspaceShellAction::AdjustClipTranspose(1),
                );

                let elastic_btn = ButtonDesc::toggle_button(
                    COPY_INSPECTOR_CLIP_ELASTIC,
                    clip.elastic_stretch_enabled,
                )
                .compact()
                .with_accessible_name("切换片段弹性拉伸开关");
                row.button_action(
                    KEY_INSPECTOR_CLIP_ELASTIC_BTN,
                    elastic_btn,
                    WorkspaceShellAction::ToggleClipElasticStretch,
                );
            },
        );
    });
    view.declare_semantic(
        KEY_INSPECTOR_CLIP_CARD,
        Role::Group,
        COPY_INSPECTOR_TAB_CLIP,
    );
}

fn build_meter_summary_card(
    meter: MeterSummaryData,
    meter_w: f32,
    dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(4.0);
    view.container(KEY_INSPECTOR_METER_CARD, card_desc, |card| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(workspace_shell_key("ws_meter_header"), header_desc, |row| {
            row.text(
                workspace_shell_key("ws_meter_title"),
                COPY_METER_SUMMARY_TITLE,
                TextStyle::sized(12.0),
            );
            row.badge(
                workspace_shell_key("ws_meter_clip_badge"),
                BadgeDesc::label(if meter.clipping {
                    COPY_METER_STATUS_CLIP
                } else {
                    COPY_METER_STATUS_SAFE
                }),
            );
        });
        let cmds = build_meter_summary_commands(meter, meter_w, 38.0, dark);
        card.canvas_draw_list(
            KEY_INSPECTOR_METER_CANVAS,
            Some(Vec2::new(meter_w, 38.0)),
            cmds,
        );
        card.declare_semantic(
            KEY_INSPECTOR_METER_CANVAS,
            Role::Meter,
            COPY_ACC_METER_SUMMARY,
        );
        card.text(
            workspace_shell_key("ws_meter_readout"),
            format!(
                "{COPY_METER_LEFT_CHANNEL} {} · {COPY_METER_RIGHT_CHANNEL} {} · {COPY_METER_PEAK_HOLD} {}",
                format_db_value(meter.left_peak_db),
                format_db_value(meter.right_peak_db),
                format_db_value(meter.peak_hold_db),
            ),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(
        KEY_INSPECTOR_METER_CARD,
        Role::Group,
        COPY_ACC_METER_SUMMARY,
    );
}
