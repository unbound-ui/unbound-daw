use unbound_app::Edges;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audition_deck_ui::copy::{
    COPY_ACC_CONTROLS_BAR, COPY_ACC_FOOTER_BAR, COPY_ACC_ROOT, COPY_ACC_WAVEFORM_CANVAS,
    COPY_BTN_AUTO_AUDITION, COPY_BTN_LOOP, COPY_BTN_LOUDNESS_MATCH, COPY_BTN_PLAY,
    COPY_BTN_RESET_LOOP, COPY_BTN_STOP, COPY_BTN_SYNC_BPM, COPY_BTN_SYNC_KEY, COPY_BTN_VOL_DOWN,
    COPY_BTN_VOL_UP, COPY_EMPTY_SAMPLE_NAME, COPY_LABEL_LEFT_CH, COPY_LABEL_METER,
    COPY_LABEL_PLAYING, COPY_LABEL_RIGHT_CH, COPY_LABEL_STANDBY, COPY_LABEL_VOLUME,
    COPY_LABEL_WAITING_BAR, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_QUANTIZE_SECTION,
    COPY_SEND_SAMPLER, COPY_SEND_TRACK, format_bpm_sync_badge, format_key_sync_badge,
    format_loop_range_readout, format_loudness_badge, format_volume_db,
};
use crate::views::audition_deck_ui::state::{
    AuditionDeckState, KEY_AUDITION_AUTO_BTN, KEY_AUDITION_CANVAS, KEY_AUDITION_CONTROLS,
    KEY_AUDITION_FOOTER, KEY_AUDITION_HEADER, KEY_AUDITION_LOOP_BTN, KEY_AUDITION_LOUDNESS_BTN,
    KEY_AUDITION_PLAY_BTN, KEY_AUDITION_QUANTIZE_BASE, KEY_AUDITION_RESET_LOOP_BTN,
    KEY_AUDITION_ROOT, KEY_AUDITION_SEND_SAMPLER_BTN, KEY_AUDITION_SEND_TRACK_BTN,
    KEY_AUDITION_STOP_BTN, KEY_AUDITION_SYNC_BPM_BTN, KEY_AUDITION_SYNC_KEY_BTN,
    KEY_AUDITION_VOL_DOWN_BTN, KEY_AUDITION_VOL_UP_BTN, audition_ui_key, indexed_audition_key,
};
use crate::views::audition_deck_ui::theme_bridge::AuditionDeckThemeBridge;
use crate::views::audition_deck_ui::types::{
    AuditionDeckAction, AuditionDeckViewportMetrics, AuditionQuantizeMode, Rect2d, sanitize_unit,
};
use crate::views::audition_deck_ui::waveform::append_waveform_canvas_commands;
use crate::views::studio_theme::ssot::DawThemeId;

#[must_use]
pub fn build_audition_deck_view(
    state: &AuditionDeckState,
    rect: Rect2d,
    theme: DawThemeId,
) -> Vec<Draw2dCommand> {
    let bridge = AuditionDeckThemeBridge::from_theme_id(theme);
    let w = if rect.size.x.is_finite() {
        rect.size.x.max(480.0)
    } else {
        960.0
    };
    let h = if rect.size.y.is_finite() {
        rect.size.y.max(160.0)
    } else {
        220.0
    };
    let ox = if rect.origin.x.is_finite() {
        rect.origin.x
    } else {
        0.0
    };
    let oy = if rect.origin.y.is_finite() {
        rect.origin.y
    } else {
        0.0
    };
    let outer = Rect::new(ox, oy, w, h);

    let mut cmds = Vec::with_capacity(320);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: outer,
        radii: [8.0; 4],
        fill: AuditionDeckThemeBridge::draw(bridge.panel_bg),
        stroke: AuditionDeckThemeBridge::draw(bridge.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 10.0_f32;
    let header_h = 28.0_f32;
    let control_h = 44.0_f32;
    let gap = 8.0_f32;

    let header_rect = Rect::new(ox + pad, oy + pad, w - pad * 2.0, header_h);
    append_header_strip(state, header_rect, &bridge, &mut cmds);

    let wave_y = header_rect.origin.y + header_rect.size.y + gap;
    let wave_h = (h - pad * 2.0 - header_h - control_h - gap * 2.0).max(56.0);
    let wave_rect = Rect::new(ox + pad, wave_y, w - pad * 2.0, wave_h);
    append_waveform_canvas_commands(state, wave_rect, &bridge, &mut cmds);

    let ctrl_y = wave_rect.origin.y + wave_rect.size.y + gap;
    let ctrl_rect = Rect::new(ox + pad, ctrl_y, w - pad * 2.0, control_h);
    append_control_strip(state, ctrl_rect, &bridge, &mut cmds);

    cmds
}

fn append_header_strip(
    state: &AuditionDeckState,
    rect: Rect,
    bridge: &AuditionDeckThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: AuditionDeckThemeBridge::draw(bridge.card_bg),
        stroke: AuditionDeckThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let status_color = if state.waiting_for_bar {
        bridge.status_warn
    } else if state.is_playing {
        bridge.status_ok
    } else {
        bridge.text_secondary
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 12.0, rect.origin.y + rect.size.y * 0.5),
        radius: 4.5,
        fill: AuditionDeckThemeBridge::draw(status_color),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let sample_title = state
        .active_sample_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(COPY_EMPTY_SAMPLE_NAME);
    let title_w = (rect.size.x * 0.34).clamp(130.0, 320.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 24.0, rect.origin.y + 6.0, title_w, 16.0),
        sample_title,
        12.0,
        AuditionDeckThemeBridge::draw(bridge.text_primary),
    ));

    let bpm_badge = format_bpm_sync_badge(state.sync_bpm_enabled, state.source_bpm, state.host_bpm);
    let key_badge = format_key_sync_badge(
        state.sync_key_enabled,
        state.source_key_label.as_deref(),
        &state.host_key_label,
    );
    let loudness_badge = format_loudness_badge(
        state.loudness_match_enabled,
        state.loudness_gain_compensation_db(),
    );
    let quantize_badge = format!("{COPY_QUANTIZE_SECTION}·{}", state.quantize_label);

    let badges = [
        (bpm_badge, state.sync_bpm_enabled),
        (key_badge, state.sync_key_enabled),
        (loudness_badge, state.loudness_match_enabled),
        (quantize_badge, true),
    ];

    let mut bx = rect.origin.x + 28.0 + title_w;
    let max_right = rect.origin.x + rect.size.x - 8.0;
    for (text, active) in badges {
        let pill_w = ((text.chars().count() as f32) * 8.0 + 18.0).clamp(76.0, 170.0);
        if bx + pill_w > max_right {
            break;
        }
        let pill_rect = Rect::new(bx, rect.origin.y + 4.0, pill_w, rect.size.y - 8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [4.0; 4],
            fill: AuditionDeckThemeBridge::draw(if active {
                bridge.control_active_bg
            } else {
                bridge.control_bg
            }),
            stroke: AuditionDeckThemeBridge::draw(bridge.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill_rect.origin.x + 6.0,
                pill_rect.origin.y + 3.0,
                pill_w - 12.0,
                14.0,
            ),
            &text,
            10.0,
            AuditionDeckThemeBridge::draw(if active {
                bridge.text_on_accent
            } else {
                bridge.text_secondary
            }),
        ));
        bx += pill_w + 6.0;
    }
}

fn append_control_strip(
    state: &AuditionDeckState,
    rect: Rect,
    bridge: &AuditionDeckThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: AuditionDeckThemeBridge::draw(bridge.card_bg),
        stroke: AuditionDeckThemeBridge::draw(bridge.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let toggle_items = [
        (
            if state.is_playing {
                COPY_BTN_STOP
            } else {
                COPY_BTN_PLAY
            },
            state.is_playing,
        ),
        (COPY_BTN_AUTO_AUDITION, state.auto_audition_enabled),
        (COPY_BTN_LOOP, state.loop_enabled),
        (COPY_BTN_SYNC_BPM, state.sync_bpm_enabled),
        (COPY_BTN_SYNC_KEY, state.sync_key_enabled),
        (COPY_BTN_LOUDNESS_MATCH, state.loudness_match_enabled),
    ];

    let mut cx = rect.origin.x + 8.0;
    let btn_y = rect.origin.y + 8.0;
    let btn_h = rect.size.y - 16.0;
    let meter_reserve = 280.0_f32;
    let toggles_max_x = (rect.origin.x + rect.size.x - meter_reserve).max(rect.origin.x + 180.0);

    for (label, active) in toggle_items {
        let bw = ((label.chars().count() as f32) * 11.5 + 16.0).clamp(58.0, 76.0);
        if cx + bw > toggles_max_x {
            break;
        }
        let b_rect = Rect::new(cx, btn_y, bw, btn_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: b_rect,
            radii: [4.0; 4],
            fill: AuditionDeckThemeBridge::draw(if active {
                bridge.control_active_bg
            } else {
                bridge.control_bg
            }),
            stroke: AuditionDeckThemeBridge::draw(bridge.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                b_rect.origin.x + 6.0,
                b_rect.origin.y + 6.0,
                bw - 12.0,
                15.0,
            ),
            label,
            10.5,
            AuditionDeckThemeBridge::draw(if active {
                bridge.text_on_accent
            } else {
                bridge.text_primary
            }),
        ));
        cx += bw + 6.0;
    }

    let vol_x = (cx + 8.0).min(rect.origin.x + rect.size.x - 256.0);
    let vol_w = 128.0_f32;
    if vol_x + vol_w < rect.origin.x + rect.size.x - 108.0 {
        let vol_label = format!(
            "{} {}",
            COPY_LABEL_VOLUME,
            format_volume_db(state.volume_db)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(vol_x, rect.origin.y + 4.0, vol_w, 14.0),
            &vol_label,
            10.0,
            AuditionDeckThemeBridge::draw(bridge.text_secondary),
        ));
        let track_rect = Rect::new(vol_x, rect.origin.y + 23.0, vol_w, 8.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [4.0; 4],
            fill: AuditionDeckThemeBridge::draw(bridge.recess_bg),
            stroke: AuditionDeckThemeBridge::draw(bridge.control_border),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let vol_norm = state.volume_norm();
        let fill_w = (vol_norm * track_rect.size.x).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                track_rect.origin.x,
                track_rect.origin.y,
                fill_w,
                track_rect.size.y,
            ),
            radii: [4.0; 4],
            fill: AuditionDeckThemeBridge::draw(bridge.accent_primary),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let thumb_x = track_rect.origin.x + vol_norm * track_rect.size.x;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(thumb_x, track_rect.origin.y + track_rect.size.y * 0.5),
            radius: 5.5,
            fill: AuditionDeckThemeBridge::draw(bridge.text_primary),
            stroke: AuditionDeckThemeBridge::draw(bridge.accent_primary),
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    let meter_w = 104.0_f32;
    let meter_x = rect.origin.x + rect.size.x - meter_w - 8.0;
    append_stereo_meter(
        state.peak_meter_l,
        state.peak_meter_r,
        Rect::new(meter_x, rect.origin.y + 4.0, meter_w, rect.size.y - 8.0),
        bridge,
        cmds,
    );
}

fn append_stereo_meter(
    peak_l: f32,
    peak_r: f32,
    rect: Rect,
    bridge: &AuditionDeckThemeBridge,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x, rect.origin.y, rect.size.x, 12.0),
        COPY_LABEL_METER,
        9.5,
        AuditionDeckThemeBridge::draw(bridge.text_secondary),
    ));
    let channels = [
        (
            COPY_LABEL_LEFT_CH,
            sanitize_unit(peak_l),
            rect.origin.y + 15.0,
        ),
        (
            COPY_LABEL_RIGHT_CH,
            sanitize_unit(peak_r),
            rect.origin.y + 26.0,
        ),
    ];
    let bar_x = rect.origin.x + 14.0;
    let bar_w = (rect.size.x - 16.0).max(24.0);
    let bar_h = 7.0_f32;
    let segments = 12usize;
    let seg_gap = 1.5_f32;
    let seg_w = ((bar_w - seg_gap * ((segments as f32) - 1.0)) / (segments as f32)).max(2.0);

    for (ch_label, level, cy) in channels {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x, cy - 2.0, 12.0, 12.0),
            ch_label,
            9.0,
            AuditionDeckThemeBridge::draw(bridge.text_secondary),
        ));
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, cy, bar_w, bar_h),
            fill: AuditionDeckThemeBridge::draw(bridge.meter_track_bg),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let lit = ((level * (segments as f32)).round() as usize).min(segments);
        for s in 0..lit {
            let sx = bar_x + (s as f32) * (seg_w + seg_gap);
            let seg_color = if s >= 10 {
                bridge.meter_red
            } else if s >= 7 {
                bridge.meter_yellow
            } else {
                bridge.meter_green
            };
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(sx, cy + 1.0, seg_w, bar_h - 2.0),
                fill: AuditionDeckThemeBridge::draw(seg_color),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

pub fn build_audition_deck_panel(
    state: &AuditionDeckState,
    metrics: AuditionDeckViewportMetrics,
    theme: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(16.0, 12.0, 16.0, 12.0))
        .gap(8.0);

    view.container(KEY_AUDITION_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(10.0);

        root.container(KEY_AUDITION_HEADER, header_desc, |header| {
            header.text(
                audition_ui_key("daw_audition_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(if metrics.compact { 14.0 } else { 16.0 }),
            );
            header.text(
                audition_ui_key("daw_audition_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(if metrics.compact { 10.5 } else { 12.0 }),
            );
            let status_text = if state.waiting_for_bar {
                COPY_LABEL_WAITING_BAR
            } else if state.is_playing {
                COPY_LABEL_PLAYING
            } else {
                COPY_LABEL_STANDBY
            };
            header.badge(
                audition_ui_key("daw_audition_status_badge"),
                BadgeDesc::label(status_text),
            );
            header.badge(
                audition_ui_key("daw_audition_loudness_badge"),
                BadgeDesc::label(format_loudness_badge(
                    state.loudness_match_enabled,
                    state.loudness_gain_compensation_db(),
                )),
            );
        });

        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(6.0);

        root.container(KEY_AUDITION_CONTROLS, controls_desc, |bar| {
            let play_btn = ButtonDesc::new(
                Rect::ZERO,
                if state.is_playing {
                    COPY_BTN_STOP
                } else {
                    COPY_BTN_PLAY
                },
            )
            .with_variant(if state.is_playing {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            })
            .compact()
            .with_accessible_name(COPY_BTN_PLAY);
            bar.button_action(
                KEY_AUDITION_PLAY_BTN,
                play_btn,
                AuditionDeckAction::TogglePlay,
            );

            let stop_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STOP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_STOP);
            bar.button_action(KEY_AUDITION_STOP_BTN, stop_btn, AuditionDeckAction::Stop);

            let toggle_defs = [
                (
                    KEY_AUDITION_AUTO_BTN,
                    COPY_BTN_AUTO_AUDITION,
                    state.auto_audition_enabled,
                    AuditionDeckAction::ToggleAutoAudition,
                ),
                (
                    KEY_AUDITION_LOOP_BTN,
                    COPY_BTN_LOOP,
                    state.loop_enabled,
                    AuditionDeckAction::ToggleLoop,
                ),
                (
                    KEY_AUDITION_SYNC_BPM_BTN,
                    COPY_BTN_SYNC_BPM,
                    state.sync_bpm_enabled,
                    AuditionDeckAction::ToggleSyncBpm,
                ),
                (
                    KEY_AUDITION_SYNC_KEY_BTN,
                    COPY_BTN_SYNC_KEY,
                    state.sync_key_enabled,
                    AuditionDeckAction::ToggleSyncKey,
                ),
                (
                    KEY_AUDITION_LOUDNESS_BTN,
                    COPY_BTN_LOUDNESS_MATCH,
                    state.loudness_match_enabled,
                    AuditionDeckAction::ToggleLoudnessMatch,
                ),
            ];
            for (key, label, active, action) in toggle_defs {
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                bar.button_action(key, btn, action);
            }

            bar.badge(
                audition_ui_key("daw_audition_quantize_lbl"),
                BadgeDesc::label(COPY_QUANTIZE_SECTION),
            );
            for (idx, mode) in AuditionQuantizeMode::ALL.iter().copied().enumerate() {
                let selected = state.quantize_mode == mode;
                let q_btn = ButtonDesc::new(Rect::ZERO, mode.label())
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(mode.label());
                bar.button_action(
                    indexed_audition_key(KEY_AUDITION_QUANTIZE_BASE, idx),
                    q_btn,
                    AuditionDeckAction::SetQuantizeMode(mode),
                );
            }

            let vol_down_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_VOL_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_VOL_DOWN);
            bar.button_action(
                KEY_AUDITION_VOL_DOWN_BTN,
                vol_down_btn,
                AuditionDeckAction::AdjustVolumeDb(-3.0),
            );

            let vol_up_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_VOL_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_VOL_UP);
            bar.button_action(
                KEY_AUDITION_VOL_UP_BTN,
                vol_up_btn,
                AuditionDeckAction::AdjustVolumeDb(3.0),
            );

            let reset_loop_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_LOOP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_RESET_LOOP);
            bar.button_action(
                KEY_AUDITION_RESET_LOOP_BTN,
                reset_loop_btn,
                AuditionDeckAction::ResetLoopRange,
            );
        });
        root.declare_semantic(KEY_AUDITION_CONTROLS, Role::Group, COPY_ACC_CONTROLS_BAR);

        let canvas_rect = Rect::new(0.0, 0.0, metrics.canvas_size.x, metrics.canvas_size.y);
        let cmds = build_audition_deck_view(state, canvas_rect, theme);
        root.canvas_draw_list(KEY_AUDITION_CANVAS, Some(metrics.canvas_size), cmds);
        root.declare_semantic(KEY_AUDITION_CANVAS, Role::Group, COPY_ACC_WAVEFORM_CANVAS);

        let footer_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_AUDITION_FOOTER, footer_desc, |footer| {
            let range_summary = format_loop_range_readout(
                state.loop_range.start_norm,
                state.loop_range.end_norm,
                state.transient_positions_norm.len(),
            );
            footer.badge(
                audition_ui_key("daw_audition_range_badge"),
                BadgeDesc::label(range_summary),
            );

            let send_track_btn = ButtonDesc::new(Rect::ZERO, COPY_SEND_TRACK)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_SEND_TRACK);
            footer.button_action(
                KEY_AUDITION_SEND_TRACK_BTN,
                send_track_btn,
                AuditionDeckAction::SendToAudioTrack,
            );

            let send_sampler_btn = ButtonDesc::new(Rect::ZERO, COPY_SEND_SAMPLER)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_SEND_SAMPLER);
            footer.button_action(
                KEY_AUDITION_SEND_SAMPLER_BTN,
                send_sampler_btn,
                AuditionDeckAction::SendToSampler,
            );

            if let Some(notice) = &state.last_sent_notice {
                footer.text(
                    audition_ui_key("daw_audition_sent_notice"),
                    notice,
                    TextStyle::sized(11.0),
                );
            }
        });
        root.declare_semantic(KEY_AUDITION_FOOTER, Role::Group, COPY_ACC_FOOTER_BAR);
        root.declare_semantic(KEY_AUDITION_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
