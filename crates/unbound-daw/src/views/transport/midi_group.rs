use unbound_app::Edges;
use unbound_app::ViewBuilder;
use unbound_app::prelude::{BadgeDesc, ButtonDesc, ButtonVariant, RawNodeDesc, ui_key};
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState};
use unbound_daw_core::midi_record::{MidiRecordMode, MidiRecordingSnapshot};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;

use crate::views::project_ux::{
    MidiHotplugNotice, format_audio_input_device_label, format_audio_record_status_badge,
};
use crate::views::transport::TransportBarLayoutSpec;
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    KEY_AUDIO_INPUT_BTN, KEY_MIDI_PORT_BTN, KEY_RECORD_BTN, KEY_RECORD_MODE_BTN,
    KEY_TRANSPORT_MIDI_GROUP,
};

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

pub fn elide_transport_port_label(raw: &str, max_chars: usize) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return raw.to_string();
    }
    let available = max_chars.saturating_sub(3);
    let tail = if available <= 2 {
        1
    } else {
        (available / 3).max(2)
    };
    let head = available.saturating_sub(tail).max(1);
    let head_str: String = chars.iter().take(head).collect();
    let tail_str: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail))
        .collect();
    format!("{head_str}...{tail_str}")
}

pub fn format_midi_count_in_badge(remaining_beats: u8, total_beats: u8, narrow: bool) -> String {
    let total = total_beats.max(1);
    let current = total
        .saturating_sub(remaining_beats)
        .saturating_add(1)
        .min(total);
    if narrow {
        format!("拍 {current}/{total}")
    } else {
        format!("预备拍 {current}/{total}")
    }
}

pub fn format_midi_pulse_badge(
    active_note_count: usize,
    input_pulse_counter: u64,
    narrow: bool,
) -> Option<String> {
    if active_note_count == 0 && input_pulse_counter == 0 {
        return None;
    }
    if active_note_count > 0 {
        if narrow {
            Some(format!("输入·{active_note_count}"))
        } else {
            Some(format!("输入中 · {active_note_count}"))
        }
    } else if narrow {
        Some("脉冲".to_string())
    } else {
        Some("输入脉冲".to_string())
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_midi_and_record_group(
    midi_recording: Option<&MidiRecordingSnapshot>,
    audio_record_state: Option<&AudioRecordState>,
    audio_input_devices: &[AudioInputDeviceInfo],
    selected_audio_input_id: Option<&str>,
    midi_hotplug: Option<&MidiHotplugNotice>,
    layout: TransportBarLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let has_audio_inputs = !audio_input_devices.is_empty()
        || audio_record_state.is_some_and(|s| !matches!(s, AudioRecordState::Idle));
    if midi_recording.is_none() && !has_audio_inputs && midi_hotplug.is_none() {
        return;
    }

    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.midi_group_gap_px);
    bar.container(KEY_TRANSPORT_MIDI_GROUP, group_desc, |group| {
        if let Some(rec) = midi_recording {
            let is_rec_active = rec.is_recording() || rec.is_counting_in();
            let rec_label = if is_rec_active { "停录" } else { "录谱" };
            let rec_btn = ButtonDesc::toggle_button(rec_label, is_rec_active)
                .compact()
                .with_accessible_name("MIDI 录制开关");
            group.button_action(KEY_RECORD_BTN, rec_btn, WorkspaceAction::ToggleMidiRecord);

            let next_mode = match rec.mode {
                MidiRecordMode::Overdub => MidiRecordMode::Replace,
                MidiRecordMode::Replace => MidiRecordMode::Overdub,
            };
            let mode_btn = ButtonDesc::new(Rect::ZERO, format_midi_record_mode_label(rec.mode))
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("切换过录或覆盖录制模式");
            group.button_action(
                KEY_RECORD_MODE_BTN,
                mode_btn,
                WorkspaceAction::SetMidiRecordMode(next_mode),
            );

            let raw_port = format_midi_port_label(rec);
            let port_display = elide_transport_port_label(&raw_port, layout.port_label_max_chars);
            let port_btn = ButtonDesc::new(Rect::ZERO, port_display)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(format!("切换 MIDI 输入端口：{raw_port}"));
            group.button_action(
                KEY_MIDI_PORT_BTN,
                port_btn,
                WorkspaceAction::CycleMidiInputPort,
            );

            if rec.is_counting_in() {
                let count_text = format_midi_count_in_badge(
                    rec.count_in_remaining_beats,
                    rec.count_in_total_beats,
                    layout.narrow,
                );
                group.badge(
                    ui_key!("daw_midi_count_in_badge"),
                    BadgeDesc::label(count_text),
                );
            }

            if let Some(pulse_text) = format_midi_pulse_badge(
                rec.active_note_count,
                rec.input_pulse_counter,
                layout.narrow,
            ) {
                group.badge(
                    ui_key!("daw_midi_pulse_badge"),
                    BadgeDesc::label(pulse_text),
                );
            }
        }

        if has_audio_inputs {
            let raw_audio =
                format_audio_input_device_label(audio_input_devices, selected_audio_input_id);
            let audio_display = elide_transport_port_label(&raw_audio, layout.port_label_max_chars);
            let audio_btn = ButtonDesc::new(Rect::ZERO, audio_display)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(format!("切换音频输入设备：{raw_audio}"));
            group.button_action(
                KEY_AUDIO_INPUT_BTN,
                audio_btn,
                WorkspaceAction::CycleAudioInputDevice,
            );
        }

        if let Some(rec_state) = audio_record_state
            && let Some(badge_text) = format_audio_record_status_badge(rec_state, layout.narrow)
        {
            group.badge(
                ui_key!("daw_audio_record_status_badge"),
                BadgeDesc::label(badge_text),
            );
        }

        if let Some(hotplug) = midi_hotplug {
            let label = elide_transport_port_label(
                &hotplug.compact_label,
                layout.port_label_max_chars.saturating_add(4),
            );
            group.badge(ui_key!("daw_midi_hotplug_badge"), BadgeDesc::label(label));
        }
    });
}
