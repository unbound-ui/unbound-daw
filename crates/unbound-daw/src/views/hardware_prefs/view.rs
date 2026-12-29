use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_audio::hardware_prefs::{
    AudioBackendDriverKind, HardwareBufferFrames, HardwareSampleRate, OverloadRiskLevel,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hardware_prefs::a11y::build_hardware_prefs_a11y_bar;
use crate::views::hardware_prefs::copy::{
    COPY_HW_A11Y_LATENCY_CANVAS, COPY_HW_A11Y_ROOT, COPY_HW_A11Y_TONE_METER, COPY_HW_BADGE_ACTIVE,
    COPY_HW_BADGE_DEFAULT, COPY_HW_BADGE_HARDWARE, COPY_HW_BADGE_SWITCH, COPY_HW_BADGE_VIRTUAL,
    COPY_HW_BTN_REFRESH, COPY_HW_BTN_RESET, COPY_HW_BTN_SAVE, COPY_HW_BTN_TRIGGER_TONE,
    COPY_HW_INPUT_DISABLED, COPY_HW_LABEL_BUFFER_SIZE, COPY_HW_LABEL_INPUT, COPY_HW_LABEL_OUTPUT,
    COPY_HW_LABEL_SAMPLE_RATE, COPY_HW_LATENCY_BAR_LABEL, COPY_HW_MIDI_ACTIVE,
    COPY_HW_MIDI_DISABLED, COPY_HW_MIDI_EMPTY, COPY_HW_MIDI_ENABLED, COPY_HW_MIDI_IDLE,
    COPY_HW_RECOVERY_NOTICE, COPY_HW_ROLLBACK_PREFIX, COPY_HW_SECTION_AUDIO, COPY_HW_SECTION_CLOCK,
    COPY_HW_SECTION_MIDI, COPY_HW_SECTION_TONE, COPY_HW_SUBTITLE, COPY_HW_THEME_DARK,
    COPY_HW_THEME_LIGHT, COPY_HW_TITLE, COPY_HW_TONE_DESC, COPY_HW_TONE_IDLE,
    COPY_HW_TONE_METER_LABEL, format_latency_summary, format_midi_message_count,
    format_tone_measurement_summary, overload_risk_label,
};
use crate::views::hardware_prefs::state::HardwarePrefsViewState;
use crate::views::hardware_prefs::types::{
    HardwarePrefsViewAction, HardwarePrefsViewportMetrics, KEY_HW_PREFS_AUDIO_CARD,
    KEY_HW_PREFS_BUFFER_BTN_BASE, KEY_HW_PREFS_HEADER, KEY_HW_PREFS_INPUT_NONE_BTN,
    KEY_HW_PREFS_INPUT_ROW_BASE, KEY_HW_PREFS_LATENCY_CANVAS, KEY_HW_PREFS_MIDI_CARD,
    KEY_HW_PREFS_MIDI_TOGGLE_BASE, KEY_HW_PREFS_OUTPUT_ROW_BASE, KEY_HW_PREFS_RATE_BTN_BASE,
    KEY_HW_PREFS_REFRESH_BTN, KEY_HW_PREFS_RESET_BTN, KEY_HW_PREFS_ROLLBACK_BANNER,
    KEY_HW_PREFS_ROOT, KEY_HW_PREFS_SAVE_BTN, KEY_HW_PREFS_SCROLL, KEY_HW_PREFS_STATUS_LINE,
    KEY_HW_PREFS_TONE_CARD, KEY_HW_PREFS_TONE_METER_CANVAS, KEY_HW_PREFS_TONE_TRIGGER_BTN,
    hw_prefs_key, indexed_hw_prefs_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_latency_bar_commands(
    state: &HardwarePrefsViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let fill_color = match state.snapshot.latency.overload_risk {
        OverloadRiskLevel::Low => {
            if dark {
                Draw2dColor::Rgba([62, 198, 134, 255])
            } else {
                Draw2dColor::Rgba([28, 148, 92, 255])
            }
        }
        OverloadRiskLevel::Elevated => {
            if dark {
                Draw2dColor::Rgba([236, 178, 56, 255])
            } else {
                Draw2dColor::Rgba([204, 132, 18, 255])
            }
        }
        OverloadRiskLevel::High => {
            if dark {
                Draw2dColor::Rgba([236, 82, 82, 255])
            } else {
                Draw2dColor::Rgba([202, 42, 42, 255])
            }
        }
    };
    let mark = if dark {
        Draw2dColor::Rgba([244, 196, 84, 210])
    } else {
        Draw2dColor::Rgba([196, 128, 20, 210])
    };

    let ratio = (state.snapshot.latency.round_trip_ms / 40.0).clamp(0.05, 1.0) as f32;
    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let fill_w = inner_w * ratio;

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, inner_h),
            fill: fill_color,
            stroke: fill_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    let mark_x = canvas_w * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mark_x, 1.0),
        end: Vec2::new(mark_x, (canvas_h - 1.0).max(1.0)),
        color: mark,
        width: 1.5,
        opacity: 0.85,
    });
    cmds
}

pub fn build_tone_meter_commands(
    state: &HardwarePrefsViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let bar_color = if dark {
        Draw2dColor::Rgba([76, 178, 246, 255])
    } else {
        Draw2dColor::Rgba([30, 120, 208, 255])
    };

    let peak_linear = state
        .snapshot
        .last_measurement
        .map_or(state.snapshot.test_tone_last_peak_linear, |m| m.peak_linear)
        .clamp(0.0, 1.0);
    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let fill_w = inner_w * peak_linear;

    let mut cmds = Vec::with_capacity(3);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, inner_h),
            fill: bar_color,
            stroke: bar_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds
}

fn build_audio_devices_card(
    state: &HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_HW_PREFS_AUDIO_CARD, card_desc, |card| {
        card.text(
            hw_prefs_key("daw_hw_prefs_audio_section_title"),
            COPY_HW_SECTION_AUDIO,
            TextStyle::sized(if metrics.narrow { 13.0 } else { 14.0 }),
        );

        card.text(
            hw_prefs_key("daw_hw_prefs_output_label"),
            COPY_HW_LABEL_OUTPUT,
            TextStyle::sized(11.0),
        );
        for (idx, dev) in state.snapshot.inventory.outputs.iter().take(6).enumerate() {
            let active = state.snapshot.config.audio.output_device_id == dev.device_id;
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(if active {
                    Token::ACCENT_SOFT.raw()
                } else {
                    Token::SURFACE_SUNKEN.raw()
                })
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(8.0);
            card.container(
                indexed_hw_prefs_key(KEY_HW_PREFS_OUTPUT_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_out_name"), idx),
                        dev.name.clone(),
                        TextStyle::sized(12.0),
                    );
                    row.badge(
                        indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_out_kind"), idx),
                        BadgeDesc::label(match dev.backend_kind {
                            AudioBackendDriverKind::CpalHardware => COPY_HW_BADGE_HARDWARE,
                            AudioBackendDriverKind::VirtualLoopback => COPY_HW_BADGE_VIRTUAL,
                        }),
                    );
                    if dev.is_default {
                        row.badge(
                            indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_out_def"), idx),
                            BadgeDesc::label(COPY_HW_BADGE_DEFAULT),
                        );
                    }
                    let btn_label = if active {
                        COPY_HW_BADGE_ACTIVE
                    } else {
                        COPY_HW_BADGE_SWITCH
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, btn_label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("选择输出设备 {}", dev.name));
                    row.button_action(
                        indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_out_btn"), idx),
                        btn,
                        HardwarePrefsViewAction::SelectOutputDevice(dev.device_id.clone()),
                    );
                },
            );
        }

        card.text(
            hw_prefs_key("daw_hw_prefs_input_label"),
            COPY_HW_LABEL_INPUT,
            TextStyle::sized(11.0),
        );
        let input_none_active = state.snapshot.config.audio.input_device_id.is_none();
        let none_btn = ButtonDesc::new(Rect::ZERO, COPY_HW_INPUT_DISABLED)
            .with_variant(if input_none_active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_HW_INPUT_DISABLED);
        card.button_action(
            KEY_HW_PREFS_INPUT_NONE_BTN,
            none_btn,
            HardwarePrefsViewAction::SelectInputDevice(None),
        );

        for (idx, dev) in state.snapshot.inventory.inputs.iter().take(6).enumerate() {
            let active = state.snapshot.config.audio.input_device_id.as_deref()
                == Some(dev.device_id.as_str());
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(if active {
                    Token::ACCENT_SOFT.raw()
                } else {
                    Token::SURFACE_SUNKEN.raw()
                })
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(8.0);
            card.container(
                indexed_hw_prefs_key(KEY_HW_PREFS_INPUT_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_in_name"), idx),
                        dev.name.clone(),
                        TextStyle::sized(12.0),
                    );
                    let btn_label = if active {
                        COPY_HW_BADGE_ACTIVE
                    } else {
                        COPY_HW_BADGE_SWITCH
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, btn_label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("选择输入设备 {}", dev.name));
                    row.button_action(
                        indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_in_btn"), idx),
                        btn,
                        HardwarePrefsViewAction::SelectInputDevice(Some(dev.device_id.clone())),
                    );
                },
            );
        }

        card.text(
            hw_prefs_key("daw_hw_prefs_clock_title"),
            COPY_HW_SECTION_CLOCK,
            TextStyle::sized(if metrics.narrow { 12.0 } else { 13.0 }),
        );
        let rate_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(
            hw_prefs_key("daw_hw_prefs_rate_row"),
            rate_row_desc,
            |row| {
                row.text(
                    hw_prefs_key("daw_hw_prefs_rate_label"),
                    COPY_HW_LABEL_SAMPLE_RATE,
                    TextStyle::sized(11.0),
                );
                for (idx, rate) in HardwareSampleRate::ALL.iter().enumerate() {
                    let selected = state.snapshot.config.audio.sample_rate == *rate;
                    let btn = ButtonDesc::new(Rect::ZERO, rate.display_label())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("设置采样率 {}", rate.display_label()));
                    row.button_action(
                        indexed_hw_prefs_key(KEY_HW_PREFS_RATE_BTN_BASE, idx),
                        btn,
                        HardwarePrefsViewAction::SelectSampleRate(*rate),
                    );
                }
            },
        );

        let buf_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        card.container(
            hw_prefs_key("daw_hw_prefs_buffer_row"),
            buf_row_desc,
            |row| {
                row.text(
                    hw_prefs_key("daw_hw_prefs_buffer_label"),
                    COPY_HW_LABEL_BUFFER_SIZE,
                    TextStyle::sized(11.0),
                );
                for (idx, frames) in HardwareBufferFrames::ALL.iter().enumerate() {
                    let selected = state.snapshot.config.audio.buffer_frames == *frames;
                    let btn = ButtonDesc::new(Rect::ZERO, frames.display_label())
                        .with_variant(if selected {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("设置缓冲大小 {}", frames.display_label()));
                    row.button_action(
                        indexed_hw_prefs_key(KEY_HW_PREFS_BUFFER_BTN_BASE, idx),
                        btn,
                        HardwarePrefsViewAction::SelectBufferFrames(*frames),
                    );
                }
            },
        );

        let latency = &state.snapshot.latency;
        let lat_info_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            hw_prefs_key("daw_hw_prefs_latency_info_row"),
            lat_info_desc,
            |row| {
                row.text(
                    hw_prefs_key("daw_hw_prefs_latency_summary"),
                    format_latency_summary(
                        latency.input_ms,
                        latency.output_ms,
                        latency.round_trip_ms,
                    ),
                    TextStyle::sized(11.0),
                );
                row.badge(
                    hw_prefs_key("daw_hw_prefs_risk_badge"),
                    BadgeDesc::label(overload_risk_label(latency.overload_risk)),
                );
            },
        );
        card.text(
            hw_prefs_key("daw_hw_prefs_overload_hint"),
            latency.overload_hint,
            TextStyle::sized(10.0),
        );
        card.text(
            hw_prefs_key("daw_hw_prefs_latency_bar_label"),
            COPY_HW_LATENCY_BAR_LABEL,
            TextStyle::sized(10.0),
        );
        let lat_cmds = build_latency_bar_commands(
            state,
            metrics.latency_bar_size.x,
            metrics.latency_bar_size.y,
        );
        card.canvas_draw_list(
            KEY_HW_PREFS_LATENCY_CANVAS,
            Some(metrics.latency_bar_size),
            lat_cmds,
        );
        card.declare_semantic(
            KEY_HW_PREFS_LATENCY_CANVAS,
            Role::Canvas,
            COPY_HW_A11Y_LATENCY_CANVAS,
        );
    });
}

fn build_midi_card(
    state: &HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_HW_PREFS_MIDI_CARD, card_desc, |card| {
        card.text(
            hw_prefs_key("daw_hw_prefs_midi_title"),
            COPY_HW_SECTION_MIDI,
            TextStyle::sized(if metrics.narrow { 13.0 } else { 14.0 }),
        );
        if state.snapshot.midi_ports.is_empty() {
            card.text(
                hw_prefs_key("daw_hw_prefs_midi_empty"),
                COPY_HW_MIDI_EMPTY,
                TextStyle::sized(11.0),
            );
        } else {
            for (idx, port) in state.snapshot.midi_ports.iter().take(8).enumerate() {
                let row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .fill(if port.enabled {
                        Token::ACCENT_SOFT.raw()
                    } else {
                        Token::SURFACE_SUNKEN.raw()
                    })
                    .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                    .gap(8.0);
                card.container(
                    indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_midi_row"), idx),
                    row_desc,
                    |row| {
                        row.text(
                            indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_midi_name"), idx),
                            port.name.clone(),
                            TextStyle::sized(12.0),
                        );
                        row.badge(
                            indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_midi_act"), idx),
                            BadgeDesc::label(if port.active_recently {
                                COPY_HW_MIDI_ACTIVE
                            } else {
                                COPY_HW_MIDI_IDLE
                            }),
                        );
                        row.text(
                            indexed_hw_prefs_key(hw_prefs_key("daw_hw_prefs_midi_cnt"), idx),
                            format_midi_message_count(port.message_count),
                            TextStyle::sized(10.0),
                        );
                        let toggle_label = if port.enabled {
                            COPY_HW_MIDI_ENABLED
                        } else {
                            COPY_HW_MIDI_DISABLED
                        };
                        let btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                            .with_variant(if port.enabled {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!("切换 MIDI 端口 {}", port.name));
                        row.button_action(
                            indexed_hw_prefs_key(KEY_HW_PREFS_MIDI_TOGGLE_BASE, idx),
                            btn,
                            HardwarePrefsViewAction::ToggleMidiPort(port.port_id.clone()),
                        );
                    },
                );
            }
        }
    });
}

fn build_calibration_tone_card(
    state: &HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let card_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_HW_PREFS_TONE_CARD, card_desc, |card| {
        let header_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        card.container(
            hw_prefs_key("daw_hw_prefs_tone_header"),
            header_row,
            |row| {
                row.text(
                    hw_prefs_key("daw_hw_prefs_tone_title"),
                    COPY_HW_SECTION_TONE,
                    TextStyle::sized(if metrics.narrow { 13.0 } else { 14.0 }),
                );
                let tone_btn = ButtonDesc::new(Rect::ZERO, COPY_HW_BTN_TRIGGER_TONE)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_HW_BTN_TRIGGER_TONE);
                row.button_action(
                    KEY_HW_PREFS_TONE_TRIGGER_BTN,
                    tone_btn,
                    HardwarePrefsViewAction::TriggerCalibrationTone,
                );
                row.declare_semantic(
                    KEY_HW_PREFS_TONE_TRIGGER_BTN,
                    Role::Button,
                    COPY_HW_BTN_TRIGGER_TONE,
                );
            },
        );
        card.text(
            hw_prefs_key("daw_hw_prefs_tone_desc"),
            COPY_HW_TONE_DESC,
            TextStyle::sized(11.0),
        );
        let readout = match state.snapshot.last_measurement {
            Some(m) => {
                format_tone_measurement_summary(m.estimated_freq_hz, m.peak_dbfs, m.non_silent)
            }
            None => COPY_HW_TONE_IDLE.to_owned(),
        };
        card.text(
            hw_prefs_key("daw_hw_prefs_tone_readout"),
            readout,
            TextStyle::sized(11.0),
        );
        card.text(
            hw_prefs_key("daw_hw_prefs_tone_meter_label"),
            COPY_HW_TONE_METER_LABEL,
            TextStyle::sized(10.0),
        );
        let meter_cmds =
            build_tone_meter_commands(state, metrics.tone_meter_size.x, metrics.tone_meter_size.y);
        card.canvas_draw_list(
            KEY_HW_PREFS_TONE_METER_CANVAS,
            Some(metrics.tone_meter_size),
            meter_cmds,
        );
        card.declare_semantic(
            KEY_HW_PREFS_TONE_METER_CANVAS,
            Role::Canvas,
            COPY_HW_A11Y_TONE_METER,
        );
    });
}

pub fn build_hardware_prefs_view(
    state: &HardwarePrefsViewState,
    metrics: HardwarePrefsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_logical))
        .height(Dim::px(metrics.height_logical))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 14.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 14.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 6.0 } else { 10.0 });

    view.container(KEY_HW_PREFS_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(if metrics.narrow { 6.0 } else { 10.0 });
        root.container(KEY_HW_PREFS_HEADER, header_desc, |header| {
            header.text(
                hw_prefs_key("daw_hw_prefs_title_text"),
                COPY_HW_TITLE,
                TextStyle::sized(if metrics.narrow { 14.0 } else { 16.0 }),
            );
            header.badge(
                hw_prefs_key("daw_hw_prefs_theme_badge"),
                BadgeDesc::label(if is_dark_theme(state.theme) {
                    COPY_HW_THEME_DARK
                } else {
                    COPY_HW_THEME_LIGHT
                }),
            );
            let refresh_btn = ButtonDesc::new(Rect::ZERO, COPY_HW_BTN_REFRESH)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_HW_BTN_REFRESH);
            header.button_action(
                KEY_HW_PREFS_REFRESH_BTN,
                refresh_btn,
                HardwarePrefsViewAction::RefreshDevices,
            );
            let save_btn = ButtonDesc::new(Rect::ZERO, COPY_HW_BTN_SAVE)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_HW_BTN_SAVE);
            header.button_action(
                KEY_HW_PREFS_SAVE_BTN,
                save_btn,
                HardwarePrefsViewAction::SavePreferences,
            );
            let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_HW_BTN_RESET)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_HW_BTN_RESET);
            header.button_action(
                KEY_HW_PREFS_RESET_BTN,
                reset_btn,
                HardwarePrefsViewAction::ResetPreferences,
            );
        });

        root.text(
            hw_prefs_key("daw_hw_prefs_subtitle_text"),
            COPY_HW_SUBTITLE,
            TextStyle::sized(11.0),
        );

        if state.snapshot.last_rollback.is_some() || state.snapshot.startup_recovery.is_some() {
            let banner_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::ACCENT_SOFT.raw())
                .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
                .gap(8.0);
            root.container(KEY_HW_PREFS_ROLLBACK_BANNER, banner_desc, |banner| {
                let text = if state.snapshot.last_rollback.is_some() {
                    COPY_HW_ROLLBACK_PREFIX
                } else {
                    COPY_HW_RECOVERY_NOTICE
                };
                banner.text(
                    hw_prefs_key("daw_hw_prefs_banner_text"),
                    text,
                    TextStyle::sized(11.0),
                );
            });
        }

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .column()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(if metrics.narrow { 6.0 } else { 10.0 }),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_HW_PREFS_SCROLL, scroll_cfg, |sv| {
            build_audio_devices_card(state, metrics, sv);
            build_midi_card(state, metrics, sv);
            build_calibration_tone_card(state, metrics, sv);
            build_hardware_prefs_a11y_bar(&state.focus_ring, metrics.narrow, sv);
        });

        root.text(
            KEY_HW_PREFS_STATUS_LINE,
            state.status_message.clone(),
            TextStyle::sized(11.0),
        );
    });
    view.declare_semantic(KEY_HW_PREFS_ROOT, Role::Group, COPY_HW_A11Y_ROOT);
}
