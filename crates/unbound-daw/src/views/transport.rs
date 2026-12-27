use unbound_app::Edges;
use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle,
    TitleBarDesc, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::midi_record::{MidiRecordMode, MidiRecordingSnapshot};
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::Rect;
use unbound_ui::theme::{ThemeKind, Token};

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, TransportState};
use crate::views::meters::WorkspaceTelemetry;
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    DawAction, KEY_BPM_DOWN_BTN, KEY_BPM_UP_BTN, KEY_EXPORT_BTN, KEY_LOOP_BTN, KEY_MIDI_PORT_BTN,
    KEY_PLAY_BTN, KEY_RECORD_BTN, KEY_RECORD_MODE_BTN, KEY_REDO_BTN, KEY_STOP_BTN,
    KEY_THEME_SEGMENTED, KEY_TRANSPORT_BAR, KEY_UNDO_BTN,
};

pub fn format_bpm_diff_badge(before_milli: u32, after_milli: u32) -> String {
    let format_one = |milli: u32| -> String {
        if milli.is_multiple_of(1_000) {
            format!("{}", milli / 1_000)
        } else {
            format!("{:.1}", f64::from(milli) / 1_000.0)
        }
    };
    format!(
        "{} → {} BPM",
        format_one(before_milli),
        format_one(after_milli)
    )
}

pub fn build_title_and_transport(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    build_title_and_transport_with_meta(state, 4, 4, None, view);
}

pub fn build_title_and_transport_with_meta(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    view: &mut ViewBuilder<'_>,
) {
    build_title_and_transport_with_diff(
        state,
        time_sig_numerator,
        time_sig_denominator,
        telemetry,
        None,
        view,
    );
}

pub fn build_title_and_transport_with_diff(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_title_and_transport_full(
        state,
        time_sig_numerator,
        time_sig_denominator,
        telemetry,
        diff_overlay,
        None,
        view,
    );
}

pub fn format_midi_record_mode_label(mode: MidiRecordMode) -> &'static str {
    match mode {
        MidiRecordMode::Overdub => "过录",
        MidiRecordMode::Replace => "覆盖",
    }
}

pub fn format_midi_port_label(recording: &MidiRecordingSnapshot) -> String {
    if let Some(port) = &recording.active_port {
        port.name.as_str().to_string()
    } else if recording.available_ports.is_empty() {
        "未连键盘".to_string()
    } else {
        "自动输入".to_string()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_title_and_transport_full(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let header_wrap = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(0.0, 4.0, 0.0, 2.0))
        .gap(4.0);
    view.container(ui_key!("daw_title_safe_wrap"), header_wrap, |wrap| {
        wrap.title_bar_with(TitleBarDesc::new("Unbound DAW"));

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        wrap.container(KEY_TRANSPORT_BAR, bar_desc, |bar| {
            let is_playing = state.snapshot.transport == TransportState::Playing;
            let is_offline = state.snapshot.status == EngineStatus::Offline;

            let play_label = if is_playing { "暂停" } else { "播放" };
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
            bar.button_action(KEY_PLAY_BTN, play_btn, DawAction::TogglePlay);

            let stop_btn = ButtonDesc::new(Rect::ZERO, "停止")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Stop)
                .compact()
                .with_accessible_name("停止");
            bar.button_action(KEY_STOP_BTN, stop_btn, DawAction::Stop);

            let loop_btn = ButtonDesc::toggle_button("循环", state.snapshot.loop_enabled)
                .compact()
                .with_accessible_name("循环播放");
            bar.button_action(KEY_LOOP_BTN, loop_btn, DawAction::ToggleLoop);

            if let Some(rec) = midi_recording {
                let is_rec_active = rec.is_recording() || rec.is_counting_in();
                let rec_label = if is_rec_active { "停录" } else { "录谱" };
                let rec_btn = ButtonDesc::toggle_button(rec_label, is_rec_active)
                    .compact()
                    .with_accessible_name("MIDI 录制开关");
                bar.button_action(KEY_RECORD_BTN, rec_btn, WorkspaceAction::ToggleMidiRecord);

                let next_mode = match rec.mode {
                    MidiRecordMode::Overdub => MidiRecordMode::Replace,
                    MidiRecordMode::Replace => MidiRecordMode::Overdub,
                };
                let mode_btn = ButtonDesc::new(Rect::ZERO, format_midi_record_mode_label(rec.mode))
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("切换过录或覆盖录制模式");
                bar.button_action(
                    KEY_RECORD_MODE_BTN,
                    mode_btn,
                    WorkspaceAction::SetMidiRecordMode(next_mode),
                );

                let port_btn = ButtonDesc::new(Rect::ZERO, format_midi_port_label(rec))
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("切换 MIDI 输入端口");
                bar.button_action(
                    KEY_MIDI_PORT_BTN,
                    port_btn,
                    WorkspaceAction::CycleMidiInputPort,
                );

                if rec.is_counting_in() {
                    let current = rec
                        .count_in_total_beats
                        .saturating_sub(rec.count_in_remaining_beats)
                        .saturating_add(1)
                        .min(rec.count_in_total_beats.max(1));
                    let count_text =
                        format!("预备拍 {}/{}", current, rec.count_in_total_beats.max(1));
                    bar.badge(
                        ui_key!("daw_midi_count_in_badge"),
                        BadgeDesc::label(count_text),
                    );
                }

                if rec.active_note_count > 0 || rec.input_pulse_counter > 0 {
                    let pulse_text = if rec.active_note_count > 0 {
                        format!("输入中 · {}", rec.active_note_count)
                    } else {
                        "输入脉冲".to_string()
                    };
                    bar.badge(
                        ui_key!("daw_midi_pulse_badge"),
                        BadgeDesc::label(pulse_text),
                    );
                }
            }

            let bpm_down = ButtonDesc::new(Rect::ZERO, "-5")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("降低速度");
            bar.button_action(
                KEY_BPM_DOWN_BTN,
                bpm_down,
                DawAction::AdjustBpmMilli(-5_000),
            );

            let bpm_text = format!("{:.1} BPM", state.snapshot.bpm());
            bar.badge(ui_key!("daw_bpm_readout"), BadgeDesc::label(bpm_text));

            if let Some((before_milli, after_milli)) = diff_overlay.and_then(|d| d.bpm_change) {
                let diff_badge = format_bpm_diff_badge(before_milli, after_milli);
                bar.badge(ui_key!("daw_bpm_diff_badge"), BadgeDesc::label(diff_badge));
            }

            let bpm_up = ButtonDesc::new(Rect::ZERO, "+5")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("提高速度");
            bar.button_action(KEY_BPM_UP_BTN, bpm_up, DawAction::AdjustBpmMilli(5_000));

            let sig_text = format!("{time_sig_numerator}/{time_sig_denominator}");
            bar.badge(ui_key!("daw_time_sig_badge"), BadgeDesc::label(sig_text));

            let pos_text = state.snapshot.formatted_position();
            bar.text(
                ui_key!("daw_position_readout"),
                pos_text,
                TextStyle::sized(14.0),
            );

            if let Some(meta) = telemetry {
                bar.badge(
                    ui_key!("daw_transport_cpu_badge"),
                    BadgeDesc::label(meta.formatted_cpu_xrun()),
                );
            }

            let undo_btn = ButtonDesc::new(Rect::ZERO, "撤销")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Undo)
                .compact()
                .with_accessible_name("撤销");
            bar.button_action(KEY_UNDO_BTN, undo_btn, DawAction::Undo);

            let redo_btn = ButtonDesc::new(Rect::ZERO, "重做")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Redo)
                .compact()
                .with_accessible_name("重做");
            bar.button_action(KEY_REDO_BTN, redo_btn, DawAction::Redo);

            let export_label = if is_offline {
                "离线导出"
            } else {
                "导出 WAV"
            };
            let export_btn = ButtonDesc::new(Rect::ZERO, export_label)
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Save)
                .compact()
                .with_accessible_name("导出 WAV");
            bar.button_action(KEY_EXPORT_BTN, export_btn, DawAction::ExportWav);

            let selected_theme = usize::from(state.theme == ThemeKind::Light);
            let theme_seg =
                SegmentedDesc::new(Rect::ZERO, &["深色", "浅色"]).with_selected(selected_theme);
            bar.segmented_action(KEY_THEME_SEGMENTED, theme_seg, DawAction::SetThemeIndex);
            bar.declare_semantic(KEY_THEME_SEGMENTED, Role::RadioGroup, "界面主题");
        });
    });
}
