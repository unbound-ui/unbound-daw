use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SliderDesc, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::TransportState;
use crate::views::studio_transport::copy::{
    COPY_ACC_BPM_DOWN, COPY_ACC_BPM_UP, COPY_ACC_LCD_CANVAS, COPY_ACC_METRONOME_LED,
    COPY_ACC_METRONOME_VOLUME, COPY_ACC_TOGGLE_TIMEBASE, COPY_ACC_TRANSPORT_BAR, COPY_BPM_DOWN,
    COPY_BPM_UP, COPY_LOOP, COPY_METRONOME, COPY_METRONOME_SHORT, COPY_PAUSE, COPY_PLAY,
    COPY_RECORD, COPY_RECORD_ACTIVE, COPY_REDO, COPY_STOP, COPY_TAP_COMMIT, COPY_TAP_RESET,
    COPY_TAP_SHORT, COPY_TAP_TEMPO, COPY_TIMEBASE_MUSICAL, COPY_TIMEBASE_PHYSICAL,
    COPY_TIMEBASE_SWITCH, COPY_UNDO, format_bpm, format_metronome_volume_percent,
    format_tap_candidate, format_time_signature,
};
use crate::views::studio_transport::metronome::{
    build_metronome_led_commands, compute_beat_led_snapshot,
};
use crate::views::studio_transport::state::{
    KEY_STUDIO_BPM_DOWN_BTN, KEY_STUDIO_BPM_UP_BTN, KEY_STUDIO_COUNT_IN_BTN,
    KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_LCD_TOGGLE_BTN, KEY_STUDIO_LOOP_BTN,
    KEY_STUDIO_METRONOME_BTN, KEY_STUDIO_METRONOME_LED_CANVAS, KEY_STUDIO_METRONOME_VOL_SLIDER,
    KEY_STUDIO_PLAY_BTN, KEY_STUDIO_RECORD_BTN, KEY_STUDIO_REDO_BTN, KEY_STUDIO_STOP_BTN,
    KEY_STUDIO_TAP_COMMIT_BTN, KEY_STUDIO_TAP_RESET_BTN, KEY_STUDIO_TAP_TEMPO_BTN,
    KEY_STUDIO_TRANSPORT_BAR, KEY_STUDIO_UNDO_BTN, StudioTransportAction, StudioTransportState,
    StudioViewportMetrics, studio_transport_key,
};
use crate::views::studio_transport::timecode::{
    DualTimebaseReadout, PrimaryTimebase, TimeSignatureSpec, compute_dual_timebase_readout,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy)]
pub struct LcdRenderSpec {
    pub primary_timebase: PrimaryTimebase,
    pub bpm_milli: u32,
    pub time_sig: TimeSignatureSpec,
    pub is_playing: bool,
    pub is_recording: bool,
    pub dark: bool,
    pub size: Vec2,
}

pub fn build_lcd_draw_commands(
    readout: &DualTimebaseReadout,
    spec: LcdRenderSpec,
) -> Vec<Draw2dCommand> {
    let width = spec.size.x.max(180.0);
    let height = spec.size.y.max(40.0);
    let bg = if spec.dark {
        Draw2dColor::Rgba([14, 18, 26, 255])
    } else {
        Draw2dColor::Rgba([28, 34, 46, 255])
    };
    let border = if spec.dark {
        Draw2dColor::Rgba([62, 74, 96, 255])
    } else {
        Draw2dColor::Rgba([88, 102, 126, 255])
    };
    let bezel_top = Draw2dColor::Rgba([255, 255, 255, 28]);
    let divider_color = Draw2dColor::Rgba([76, 92, 118, 160]);
    let primary_text = Draw2dColor::Rgba([130, 242, 212, 255]);
    let secondary_text = Draw2dColor::Rgba([168, 188, 216, 235]);
    let bpm_text_color = Draw2dColor::Rgba([248, 206, 112, 255]);
    let status_dot_color = if spec.is_recording {
        Draw2dColor::Rgba([242, 76, 76, 255])
    } else if spec.is_playing {
        Draw2dColor::Rgba([64, 218, 148, 255])
    } else {
        Draw2dColor::Rgba([112, 126, 148, 255])
    };

    let (primary_str, secondary_str) = match spec.primary_timebase {
        PrimaryTimebase::Musical => (&readout.musical_display, &readout.physical_display),
        PrimaryTimebase::Physical => (&readout.physical_display, &readout.musical_display),
    };

    let split_x = (width * 0.62).clamp(112.0, width - 72.0);
    let mut cmds = Vec::with_capacity(9);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, width, height),
        radius: 8.0,
        fill: bg,
        stroke: border,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(8.0, 1.5),
        end: Vec2::new(width - 8.0, 1.5),
        color: bezel_top,
        width: 1.0,
        opacity: 0.9,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(12.0, 15.0),
        radius: 3.5,
        fill: status_dot_color,
        stroke: status_dot_color,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(
        Draw2dCommand::text(
            Rect::new(22.0, 5.0, (split_x - 26.0).max(60.0), 21.0),
            primary_str.clone(),
            16.0,
            primary_text,
        )
        .with_opacity(1.0),
    );
    cmds.push(
        Draw2dCommand::text(
            Rect::new(22.0, 26.0, (split_x - 26.0).max(60.0), 16.0),
            secondary_str.clone(),
            11.0,
            secondary_text,
        )
        .with_opacity(0.92),
    );
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(split_x, 6.0),
        end: Vec2::new(split_x, height - 6.0),
        color: divider_color,
        width: 1.0,
        opacity: 0.9,
    });
    cmds.push(
        Draw2dCommand::text(
            Rect::new(split_x + 8.0, 6.0, (width - split_x - 12.0).max(52.0), 18.0),
            format_bpm(spec.bpm_milli),
            12.0,
            bpm_text_color,
        )
        .with_opacity(1.0),
    );
    let right_sub = readout
        .loop_range_display
        .clone()
        .unwrap_or_else(|| format_time_signature(spec.time_sig.numerator, spec.time_sig.denominator));
    cmds.push(
        Draw2dCommand::text(
            Rect::new(split_x + 8.0, 26.0, (width - split_x - 12.0).max(52.0), 16.0),
            right_sub,
            10.5,
            secondary_text,
        )
        .with_opacity(0.88),
    );

    cmds
}

pub fn build_studio_transport_bar(
    state: &StudioTransportState,
    metrics: StudioViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let dark = is_dark_theme(state.theme);
    let is_playing = state.transport.transport == TransportState::Playing;
    let readout = compute_dual_timebase_readout(
        state.transport.playhead_tick,
        state.transport.bpm_milli,
        state.transport.time_sig,
        state.transport.sample_rate_hz,
        if state.transport.loop_enabled {
            state.transport.loop_range_ticks
        } else {
            None
        },
    );

    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 6.0 } else { 10.0 },
            4.0,
            if metrics.narrow { 6.0 } else { 10.0 },
            4.0,
        ))
        .gap(if metrics.narrow { 6.0 } else { 10.0 });

    view.container(KEY_STUDIO_TRANSPORT_BAR, bar_desc, |bar| {
        build_playback_capsule(state, is_playing, metrics, bar);
        build_lcd_capsule(state, &readout, is_playing, dark, metrics, bar);
        build_tempo_and_tap_capsule(state, metrics, bar);
        build_metronome_capsule(state, &readout, is_playing, dark, metrics, bar);
    });
    view.declare_semantic(KEY_STUDIO_TRANSPORT_BAR, Role::Group, COPY_ACC_TRANSPORT_BAR);
}

fn build_playback_capsule(
    state: &StudioTransportState,
    is_playing: bool,
    metrics: StudioViewportMetrics,
    bar: &mut ViewBuilder<'_>,
) {
    let capsule_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
        .gap(if metrics.narrow { 3.0 } else { 5.0 });

    bar.container(
        studio_transport_key("studio_transport_playback_capsule"),
        capsule_desc,
        |group| {
            let play_label = if is_playing { COPY_PAUSE } else { COPY_PLAY };
            let play_icon = if is_playing {
                FluentIcon::Pause
            } else {
                FluentIcon::Play
            };
            let play_btn = ButtonDesc::new(Rect::ZERO, play_label)
                .with_variant(ButtonVariant::Primary)
                .with_shell_icon(play_icon)
                .compact()
                .with_accessible_name(play_label);
            group.button_action(
                KEY_STUDIO_PLAY_BTN,
                play_btn,
                StudioTransportAction::TogglePlay,
            );
            group.declare_semantic(KEY_STUDIO_PLAY_BTN, Role::Button, play_label);

            let stop_btn = ButtonDesc::new(Rect::ZERO, COPY_STOP)
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Stop)
                .compact()
                .with_accessible_name(COPY_STOP);
            group.button_action(KEY_STUDIO_STOP_BTN, stop_btn, StudioTransportAction::Stop);
            group.declare_semantic(KEY_STUDIO_STOP_BTN, Role::Button, COPY_STOP);

            let rec_label = if state.transport.recording {
                COPY_RECORD_ACTIVE
            } else {
                COPY_RECORD
            };
            let rec_btn = ButtonDesc::toggle_button(rec_label, state.transport.recording)
                .compact()
                .with_accessible_name(rec_label);
            group.button_action(
                KEY_STUDIO_RECORD_BTN,
                rec_btn,
                StudioTransportAction::ToggleRecord,
            );
            group.declare_semantic(KEY_STUDIO_RECORD_BTN, Role::Button, rec_label);

            let loop_btn = ButtonDesc::toggle_button(COPY_LOOP, state.transport.loop_enabled)
                .compact()
                .with_accessible_name(COPY_LOOP);
            group.button_action(
                KEY_STUDIO_LOOP_BTN,
                loop_btn,
                StudioTransportAction::ToggleLoop,
            );
            group.declare_semantic(KEY_STUDIO_LOOP_BTN, Role::Button, COPY_LOOP);

            let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_UNDO)
                .with_variant(ButtonVariant::Subtle)
                .with_shell_icon(FluentIcon::Undo)
                .compact()
                .with_accessible_name(COPY_UNDO);
            group.button_action(KEY_STUDIO_UNDO_BTN, undo_btn, StudioTransportAction::Undo);
            group.declare_semantic(KEY_STUDIO_UNDO_BTN, Role::Button, COPY_UNDO);

            if !metrics.narrow {
                let redo_btn = ButtonDesc::new(Rect::ZERO, COPY_REDO)
                    .with_variant(ButtonVariant::Subtle)
                    .with_shell_icon(FluentIcon::Redo)
                    .compact()
                    .with_accessible_name(COPY_REDO);
                group.button_action(KEY_STUDIO_REDO_BTN, redo_btn, StudioTransportAction::Redo);
                group.declare_semantic(KEY_STUDIO_REDO_BTN, Role::Button, COPY_REDO);
            }
        },
    );
}

fn build_lcd_capsule(
    state: &StudioTransportState,
    readout: &DualTimebaseReadout,
    is_playing: bool,
    dark: bool,
    metrics: StudioViewportMetrics,
    bar: &mut ViewBuilder<'_>,
) {
    let lcd_wrap_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
        .gap(6.0);

    bar.container(
        studio_transport_key("studio_transport_lcd_capsule"),
        lcd_wrap_desc,
        |capsule| {
            let lcd_cmds = build_lcd_draw_commands(
                readout,
                LcdRenderSpec {
                    primary_timebase: state.primary_timebase,
                    bpm_milli: state.transport.bpm_milli,
                    time_sig: state.transport.time_sig,
                    is_playing,
                    is_recording: state.transport.recording,
                    dark,
                    size: metrics.lcd_size,
                },
            );
            capsule.canvas_draw_list(KEY_STUDIO_LCD_CANVAS, Some(metrics.lcd_size), lcd_cmds);
            capsule.declare_semantic(KEY_STUDIO_LCD_CANVAS, Role::Canvas, COPY_ACC_LCD_CANVAS);

            let mode_col_desc = RawNodeDesc::container().column().gap(3.0);
            capsule.container(
                studio_transport_key("studio_transport_lcd_mode_col"),
                mode_col_desc,
                |col| {
                    let mode_label = match state.primary_timebase {
                        PrimaryTimebase::Musical => COPY_TIMEBASE_MUSICAL,
                        PrimaryTimebase::Physical => COPY_TIMEBASE_PHYSICAL,
                    };
                    col.badge(
                        studio_transport_key("studio_transport_timebase_badge"),
                        BadgeDesc::label(mode_label),
                    );
                    let toggle_btn = ButtonDesc::new(Rect::ZERO, COPY_TIMEBASE_SWITCH)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_ACC_TOGGLE_TIMEBASE);
                    col.button_action(
                        KEY_STUDIO_LCD_TOGGLE_BTN,
                        toggle_btn,
                        StudioTransportAction::TogglePrimaryTimebase,
                    );
                    col.declare_semantic(
                        KEY_STUDIO_LCD_TOGGLE_BTN,
                        Role::Button,
                        COPY_ACC_TOGGLE_TIMEBASE,
                    );
                },
            );
        },
    );
}

fn build_tempo_and_tap_capsule(
    state: &StudioTransportState,
    metrics: StudioViewportMetrics,
    bar: &mut ViewBuilder<'_>,
) {
    let capsule_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
        .gap(if metrics.narrow { 3.0 } else { 5.0 });

    bar.container(
        studio_transport_key("studio_transport_tap_capsule"),
        capsule_desc,
        |group| {
            let down_btn = ButtonDesc::new(Rect::ZERO, COPY_BPM_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_BPM_DOWN);
            group.button_action(
                KEY_STUDIO_BPM_DOWN_BTN,
                down_btn,
                StudioTransportAction::AdjustBpmMilli(-1_000),
            );
            group.declare_semantic(KEY_STUDIO_BPM_DOWN_BTN, Role::Button, COPY_ACC_BPM_DOWN);

            let up_btn = ButtonDesc::new(Rect::ZERO, COPY_BPM_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_BPM_UP);
            group.button_action(
                KEY_STUDIO_BPM_UP_BTN,
                up_btn,
                StudioTransportAction::AdjustBpmMilli(1_000),
            );
            group.declare_semantic(KEY_STUDIO_BPM_UP_BTN, Role::Button, COPY_ACC_BPM_UP);

            let tap_label = if metrics.narrow {
                COPY_TAP_SHORT
            } else {
                COPY_TAP_TEMPO
            };
            let tap_active = state.tap_tempo.pulse_strength() > 0.2;
            let tap_btn = ButtonDesc::toggle_button(tap_label, tap_active)
                .compact()
                .with_accessible_name(COPY_TAP_TEMPO);
            let next_ms = state.next_synthetic_tap_ms();
            group.button_action(
                KEY_STUDIO_TAP_TEMPO_BTN,
                tap_btn,
                StudioTransportAction::TapTempoAtMs(next_ms),
            );
            group.declare_semantic(KEY_STUDIO_TAP_TEMPO_BTN, Role::Button, COPY_TAP_TEMPO);

            if let Some(candidate) = state.tap_tempo.candidate_bpm_milli() {
                if !metrics.narrow {
                    group.badge(
                        studio_transport_key("studio_transport_tap_candidate_badge"),
                        BadgeDesc::label(format_tap_candidate(
                            candidate,
                            state.tap_tempo.tap_count(),
                        )),
                    );
                }
                let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_TAP_COMMIT)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_TAP_COMMIT);
                group.button_action(
                    KEY_STUDIO_TAP_COMMIT_BTN,
                    commit_btn,
                    StudioTransportAction::CommitTapTempo,
                );
                group.declare_semantic(KEY_STUDIO_TAP_COMMIT_BTN, Role::Button, COPY_TAP_COMMIT);

                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_TAP_RESET)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_TAP_RESET);
                group.button_action(
                    KEY_STUDIO_TAP_RESET_BTN,
                    reset_btn,
                    StudioTransportAction::ResetTapTempo,
                );
                group.declare_semantic(KEY_STUDIO_TAP_RESET_BTN, Role::Button, COPY_TAP_RESET);
            }
        },
    );
}

fn build_metronome_capsule(
    state: &StudioTransportState,
    readout: &DualTimebaseReadout,
    is_playing: bool,
    dark: bool,
    metrics: StudioViewportMetrics,
    bar: &mut ViewBuilder<'_>,
) {
    let capsule_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(6.0, 3.0, 6.0, 3.0))
        .gap(if metrics.narrow { 4.0 } else { 6.0 });

    bar.container(
        studio_transport_key("studio_transport_metronome_capsule"),
        capsule_desc,
        |group| {
            let metro_label = if metrics.narrow {
                COPY_METRONOME_SHORT
            } else {
                COPY_METRONOME
            };
            let metro_btn = ButtonDesc::toggle_button(metro_label, state.metronome.enabled)
                .compact()
                .with_accessible_name(COPY_METRONOME);
            group.button_action(
                KEY_STUDIO_METRONOME_BTN,
                metro_btn,
                StudioTransportAction::ToggleMetronome,
            );
            group.declare_semantic(KEY_STUDIO_METRONOME_BTN, Role::Button, COPY_METRONOME);

            let count_in_label = state.metronome.count_in.label(metrics.narrow);
            let count_in_btn = ButtonDesc::toggle_button(
                count_in_label,
                state.metronome.count_in.bars() > 0,
            )
            .compact()
            .with_accessible_name(count_in_label);
            group.button_action(
                KEY_STUDIO_COUNT_IN_BTN,
                count_in_btn,
                StudioTransportAction::CycleCountIn,
            );
            group.declare_semantic(KEY_STUDIO_COUNT_IN_BTN, Role::Button, count_in_label);

            let led_snapshot = compute_beat_led_snapshot(
                &state.metronome,
                is_playing,
                readout.musical,
                state.transport.time_sig,
            );
            let led_cmds = build_metronome_led_commands(
                led_snapshot,
                dark,
                metrics.metronome_led_size.x,
                metrics.metronome_led_size.y,
            );
            group.canvas_draw_list(
                KEY_STUDIO_METRONOME_LED_CANVAS,
                Some(metrics.metronome_led_size),
                led_cmds,
            );
            group.declare_semantic(
                KEY_STUDIO_METRONOME_LED_CANVAS,
                Role::Canvas,
                COPY_ACC_METRONOME_LED,
            );

            let slider_w = if metrics.narrow { 64.0 } else { 88.0 };
            let mut slider = SliderDesc::new(Rect::ZERO, "", state.metronome.volume, 0.0, 1.0);
            slider.accessible_name = Some(COPY_ACC_METRONOME_VOLUME.to_string());
            group.slider_action_sized(
                KEY_STUDIO_METRONOME_VOL_SLIDER,
                slider,
                slider_w,
                StudioTransportAction::SetMetronomeVolume,
            );

            if !metrics.narrow {
                group.text(
                    studio_transport_key("studio_transport_metro_vol_text"),
                    format_metronome_volume_percent(state.metronome.volume),
                    TextStyle::sized(11.0),
                );
            }
        },
    );
}
