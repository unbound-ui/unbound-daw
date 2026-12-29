use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ui_key};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::bridge::TransportState;
use crate::views::studio_transport::copy::{
    COPY_ACC_BPM_DOWN, COPY_ACC_BPM_UP, COPY_ACC_LCD_PANEL, COPY_ACC_LOOP, COPY_ACC_PLAY,
    COPY_ACC_RECORD, COPY_ACC_RETURN_ZERO, COPY_ACC_STOP, COPY_ACC_TAP_APPLY, COPY_ACC_TAP_RESET,
    COPY_ACC_TAP_TEMPO, COPY_ACC_TOGGLE_TIMEBASE, COPY_ACC_TRANSPORT_BAR, COPY_BTN_BPM_DOWN,
    COPY_BTN_BPM_UP, COPY_BTN_LOOP, COPY_BTN_PAUSE, COPY_BTN_PLAY, COPY_BTN_RECORD,
    COPY_BTN_RETURN_ZERO, COPY_BTN_STOP, COPY_BTN_TAP_APPLY, COPY_BTN_TAP_RESET,
    COPY_BTN_TAP_TEMPO, COPY_BTN_TAP_TEMPO_NARROW, COPY_BTN_TOGGLE_TIMEBASE,
    COPY_BTN_TOGGLE_TIMEBASE_NARROW, COPY_TAP_WAITING, format_tap_candidate_badge,
};
use crate::views::studio_transport::metronome::build_metronome_control_strip;
use crate::views::studio_transport::state::{
    KEY_STUDIO_BPM_DOWN_BTN, KEY_STUDIO_BPM_UP_BTN, KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_LCD_GROUP,
    KEY_STUDIO_LCD_TOGGLE_BTN, KEY_STUDIO_LOOP_BTN, KEY_STUDIO_PLAY_BTN, KEY_STUDIO_PLAYBACK_GROUP,
    KEY_STUDIO_RECORD_BTN, KEY_STUDIO_RETURN_ZERO_BTN, KEY_STUDIO_STOP_BTN,
    KEY_STUDIO_TAP_APPLY_BTN, KEY_STUDIO_TAP_RESET_BTN, KEY_STUDIO_TAP_TEMPO_BTN,
    KEY_STUDIO_TEMPO_GROUP, KEY_STUDIO_TRANSPORT_BAR, STUDIO_NARROW_VIEWPORT_PX,
    StudioTransportAction, StudioTransportProps, StudioTransportState,
};
use crate::views::studio_transport::timecode::build_dual_timecode_lcd_commands;
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioTransportLayoutSpec {
    pub narrow: bool,
    pub bar_gap_px: f32,
    pub group_gap_px: f32,
    pub lcd_width_px: f32,
    pub lcd_height_px: f32,
    pub show_return_zero: bool,
}

impl StudioTransportLayoutSpec {
    pub fn for_viewport(viewport_width: f32) -> Self {
        let narrow = viewport_width.is_finite() && viewport_width <= STUDIO_NARROW_VIEWPORT_PX;
        if narrow {
            Self {
                narrow: true,
                bar_gap_px: 4.0,
                group_gap_px: 3.0,
                lcd_width_px: 196.0,
                lcd_height_px: 40.0,
                show_return_zero: false,
            }
        } else {
            Self {
                narrow: false,
                bar_gap_px: 8.0,
                group_gap_px: 5.0,
                lcd_width_px: 264.0,
                lcd_height_px: 42.0,
                show_return_zero: true,
            }
        }
    }
}

pub fn build_studio_transport_bar(
    state: &StudioTransportState,
    props: &StudioTransportProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let layout = StudioTransportLayoutSpec::for_viewport(props.viewport_width);
    let dark = is_dark_theme(props.theme);
    let is_playing = props.transport == TransportState::Playing;
    let readout = state.build_readout(props);

    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
        .gap(layout.bar_gap_px);

    view.container(KEY_STUDIO_TRANSPORT_BAR, bar_desc, |bar| {
        build_playback_controls(props, is_playing, layout, bar);
        build_dual_lcd_section(&readout, props, is_playing, dark, layout, bar);
        build_tempo_and_tap_section(state, layout, bar);
        build_metronome_control_strip(
            &state.metronome,
            props.time_sig_numerator,
            layout.narrow,
            dark,
            bar,
        );
    });
    view.declare_semantic(
        KEY_STUDIO_TRANSPORT_BAR,
        Role::Group,
        COPY_ACC_TRANSPORT_BAR,
    );
}

fn build_playback_controls(
    props: &StudioTransportProps<'_>,
    is_playing: bool,
    layout: StudioTransportLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);

    bar.container(KEY_STUDIO_PLAYBACK_GROUP, group_desc, |group| {
        if layout.show_return_zero {
            let rtz_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_RETURN_ZERO)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_RETURN_ZERO);
            group.button_action(
                KEY_STUDIO_RETURN_ZERO_BTN,
                rtz_btn,
                StudioTransportAction::ReturnToZero,
            );
        }

        let play_label = if is_playing {
            COPY_BTN_PAUSE
        } else {
            COPY_BTN_PLAY
        };
        let play_icon = if is_playing {
            FluentIcon::Pause
        } else {
            FluentIcon::Play
        };
        let play_btn = ButtonDesc::new(Rect::ZERO, play_label)
            .with_variant(ButtonVariant::Primary)
            .with_shell_icon(play_icon)
            .compact()
            .with_accessible_name(COPY_ACC_PLAY);
        group.button_action(
            KEY_STUDIO_PLAY_BTN,
            play_btn,
            StudioTransportAction::TogglePlay,
        );

        let stop_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_STOP)
            .with_variant(ButtonVariant::Secondary)
            .with_shell_icon(FluentIcon::Stop)
            .compact()
            .with_accessible_name(COPY_ACC_STOP);
        group.button_action(KEY_STUDIO_STOP_BTN, stop_btn, StudioTransportAction::Stop);

        let rec_btn = ButtonDesc::toggle_button(COPY_BTN_RECORD, props.is_recording)
            .compact()
            .with_accessible_name(COPY_ACC_RECORD);
        group.button_action(
            KEY_STUDIO_RECORD_BTN,
            rec_btn,
            StudioTransportAction::ToggleRecord,
        );

        let loop_btn = ButtonDesc::toggle_button(COPY_BTN_LOOP, props.loop_enabled)
            .compact()
            .with_accessible_name(COPY_ACC_LOOP);
        group.button_action(
            KEY_STUDIO_LOOP_BTN,
            loop_btn,
            StudioTransportAction::ToggleLoop,
        );
    });
}

fn build_dual_lcd_section(
    readout: &crate::views::studio_transport::timecode::DualTimecodeReadout,
    props: &StudioTransportProps<'_>,
    is_playing: bool,
    dark: bool,
    layout: StudioTransportLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);

    bar.container(KEY_STUDIO_LCD_GROUP, group_desc, |group| {
        let lcd_cmds = build_dual_timecode_lcd_commands(
            readout,
            props.bpm_milli,
            is_playing,
            props.is_recording,
            dark,
            layout.lcd_width_px,
            layout.lcd_height_px,
        );
        group.canvas_draw_list(
            KEY_STUDIO_LCD_CANVAS,
            Some(Vec2::new(layout.lcd_width_px, layout.lcd_height_px)),
            lcd_cmds,
        );
        group.declare_semantic(KEY_STUDIO_LCD_CANVAS, Role::Status, COPY_ACC_LCD_PANEL);

        let toggle_label = if layout.narrow {
            COPY_BTN_TOGGLE_TIMEBASE_NARROW
        } else {
            COPY_BTN_TOGGLE_TIMEBASE
        };
        let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_TOGGLE_TIMEBASE);
        group.button_action(
            KEY_STUDIO_LCD_TOGGLE_BTN,
            toggle_btn,
            StudioTransportAction::ToggleTimebasePriority,
        );
    });
}

fn build_tempo_and_tap_section(
    state: &StudioTransportState,
    layout: StudioTransportLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);

    bar.container(KEY_STUDIO_TEMPO_GROUP, group_desc, |group| {
        let bpm_down = ButtonDesc::new(Rect::ZERO, COPY_BTN_BPM_DOWN)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_BPM_DOWN);
        group.button_action(
            KEY_STUDIO_BPM_DOWN_BTN,
            bpm_down,
            StudioTransportAction::AdjustBpmMilli(-5_000),
        );

        let bpm_up = ButtonDesc::new(Rect::ZERO, COPY_BTN_BPM_UP)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_BPM_UP);
        group.button_action(
            KEY_STUDIO_BPM_UP_BTN,
            bpm_up,
            StudioTransportAction::AdjustBpmMilli(5_000),
        );

        let tap_label = if layout.narrow {
            COPY_BTN_TAP_TEMPO_NARROW
        } else {
            COPY_BTN_TAP_TEMPO
        };
        let tap_pulsing = state.tap_tempo.pulse_strength() > 0.2;
        let tap_btn = ButtonDesc::new(Rect::ZERO, tap_label)
            .with_variant(if tap_pulsing {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            })
            .compact()
            .with_accessible_name(COPY_ACC_TAP_TEMPO);
        group.button_action(
            KEY_STUDIO_TAP_TEMPO_BTN,
            tap_btn,
            StudioTransportAction::TapTempo { now_ms: 0 },
        );

        if let Some(candidate) = state.tap_tempo.candidate_bpm_milli() {
            let preview =
                format_tap_candidate_badge(candidate, state.tap_tempo.tap_count(), layout.narrow);
            group.badge(
                ui_key!("studio_tap_candidate_badge"),
                BadgeDesc::label(preview),
            );

            let apply_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TAP_APPLY)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_ACC_TAP_APPLY);
            group.button_action(
                KEY_STUDIO_TAP_APPLY_BTN,
                apply_btn,
                StudioTransportAction::ApplyTapTempo,
            );

            if !layout.narrow {
                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TAP_RESET)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_ACC_TAP_RESET);
                group.button_action(
                    KEY_STUDIO_TAP_RESET_BTN,
                    reset_btn,
                    StudioTransportAction::ResetTapTempo,
                );
            }
        } else if state.tap_tempo.tap_count() == 1 && !layout.narrow {
            group.badge(
                ui_key!("studio_tap_waiting_badge"),
                BadgeDesc::label(COPY_TAP_WAITING),
            );
        }
    });
}
