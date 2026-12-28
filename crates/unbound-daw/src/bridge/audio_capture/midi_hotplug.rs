use unbound_daw_audio::{EngineCommand, MidiPortBackend};
use unbound_daw_core::audio_record::MidiHotplugEvent;
use unbound_daw_core::midi_record::MidiRecordSessionState;

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::BridgeError;

impl ShellEngineBridge {
    pub(crate) fn poll_midi_hotplug_events_impl(&mut self) -> Vec<MidiHotplugEvent> {
        let active_id = self
            .midi_record
            .snapshot
            .active_port
            .as_ref()
            .map(|p| p.port_id.as_str().to_string());
        let events = self
            .midi_record
            .watcher
            .poll_hotplug_events(&self.midi_record.backend, active_id.as_deref())
            .unwrap_or_default();
        if events.is_empty() {
            return events;
        }

        let ports = self.midi_record.watcher.current_ports();
        if self.midi_record.selected_port_index >= ports.len() {
            self.midi_record.selected_port_index = 0;
        }
        self.midi_record.snapshot.available_ports = ports.clone();
        self.midi_record.snapshot.active_port =
            ports.get(self.midi_record.selected_port_index).cloned();

        let active_disconnected = events.iter().any(|ev| {
            matches!(
                ev,
                MidiHotplugEvent::Disconnected {
                    was_active: true,
                    ..
                }
            )
        });
        if active_disconnected {
            self.midi_record.snapshot.state = MidiRecordSessionState::Idle;
            self.midi_record.snapshot.active_note_count = 0;
            self.midi_record.pending_notes.clear();
            self.midi_record.record_track_id = None;
            let _ = self.controller.send_command(EngineCommand::Pause);
        }
        events
    }

    pub(crate) fn simulate_midi_hotplug_impl(
        &mut self,
        action: &str,
        port_id: &str,
        name: &str,
    ) -> Result<Vec<MidiHotplugEvent>, BridgeError> {
        match action.trim().to_ascii_lowercase().as_str() {
            "connect" | "add" | "plug" => {
                let _ = self
                    .midi_record
                    .backend
                    .register_port(port_id, name)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            }
            "disconnect" | "remove" | "unplug" => {
                let _ = self.midi_record.backend.remove_port(port_id);
            }
            other => {
                return Err(BridgeError::InvalidParam(format!(
                    "不支持的 MIDI 热插拔动作：{other}"
                )));
            }
        }
        let _ = self.midi_record.backend.list_input_ports();
        Ok(self.poll_midi_hotplug_events_impl())
    }
}
