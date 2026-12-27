use unbound_daw_audio::{
    DEFAULT_VIRTUAL_MIDI_PORT_ID, MidiPortBackend, MidiPortWatcher, VirtualLoopbackMidiBackend,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiQuantizeGrid, MidiRecordMode,
    MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
};
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{Tick, TickDuration, TickRange};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::BridgeError;

pub(crate) struct MidiRecordBridgeState {
    pub(crate) backend: VirtualLoopbackMidiBackend,
    pub(crate) watcher: MidiPortWatcher,
    pub(crate) selected_port_index: usize,
    pub(crate) snapshot: MidiRecordingSnapshot,
    pub(crate) pending_notes: Vec<RecordedMidiNote>,
    pub(crate) record_track_id: Option<TrackId>,
}

impl MidiRecordBridgeState {
    pub(crate) fn new() -> Self {
        let backend = VirtualLoopbackMidiBackend::new();
        let mut watcher = MidiPortWatcher::new();
        let _ = watcher.poll_diff(&backend);
        let available_ports = watcher.current_ports();
        let active_port = available_ports.first().cloned();
        let snapshot = MidiRecordingSnapshot {
            selected_device: MidiInputDeviceSelection::VirtualLoopback,
            active_port,
            available_ports,
            state: MidiRecordSessionState::Idle,
            mode: MidiRecordMode::Overdub,
            quantize: MidiQuantizeGrid::Sixteenth,
            count_in_bars: CountInBars::default(),
            count_in_remaining_beats: 0,
            count_in_total_beats: 4,
            input_pulse_counter: 0,
            active_note_count: 0,
            recorded_note_count: 0,
        };
        Self {
            backend,
            watcher,
            selected_port_index: 0,
            snapshot,
            pending_notes: Vec::new(),
            record_track_id: None,
        }
    }

    pub(crate) fn refresh_ports(&mut self) {
        let _ = self.watcher.poll_diff(&self.backend);
        let ports = self.watcher.current_ports();
        if self.selected_port_index >= ports.len() {
            self.selected_port_index = 0;
        }
        self.snapshot.active_port = ports.get(self.selected_port_index).cloned();
        self.snapshot.available_ports = ports;
    }
}

impl ShellEngineBridge {
    pub(crate) fn midi_recording_snapshot_impl(&self) -> MidiRecordingSnapshot {
        self.midi_record.snapshot.clone()
    }

    pub(crate) fn cycle_midi_input_port_impl(&mut self) -> MidiRecordingSnapshot {
        self.midi_record.refresh_ports();
        let count = self.midi_record.snapshot.available_ports.len();
        if count > 0 {
            self.midi_record.selected_port_index =
                (self.midi_record.selected_port_index + 1) % count;
            let active = self
                .midi_record
                .snapshot
                .available_ports
                .get(self.midi_record.selected_port_index)
                .cloned();
            self.midi_record.snapshot.selected_device = match &active {
                Some(port) if port.is_virtual => MidiInputDeviceSelection::VirtualLoopback,
                Some(port) => MidiInputDeviceSelection::SpecificPort {
                    port_id: port.port_id.clone(),
                },
                None => MidiInputDeviceSelection::None,
            };
            self.midi_record.snapshot.active_port = active;
        }
        self.midi_record.snapshot.clone()
    }

    pub(crate) fn set_midi_record_mode_impl(
        &mut self,
        mode: MidiRecordMode,
    ) -> MidiRecordingSnapshot {
        self.midi_record.snapshot.mode = mode;
        self.midi_record.snapshot.clone()
    }

    pub(crate) fn set_midi_record_quantize_impl(
        &mut self,
        grid: MidiQuantizeGrid,
    ) -> MidiRecordingSnapshot {
        self.midi_record.snapshot.quantize = grid;
        self.midi_record.snapshot.clone()
    }

    pub(crate) fn toggle_midi_record_impl(
        &mut self,
        track_id: TrackId,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        self.midi_record.refresh_ports();
        if self.midi_record.snapshot.is_recording() {
            let target_track = self.midi_record.record_track_id.unwrap_or(track_id);
            let start_tick = match self.midi_record.snapshot.state {
                MidiRecordSessionState::Recording { start_tick, .. } => start_tick,
                _ => Tick::ZERO,
            };
            let notes = std::mem::take(&mut self.midi_record.pending_notes);
            self.midi_record.snapshot.state = MidiRecordSessionState::Idle;
            self.midi_record.snapshot.active_note_count = 0;
            self.midi_record.record_track_id = None;

            if !notes.is_empty() {
                let mut end_tick = start_tick.get().saturating_add(480);
                for note in &notes {
                    end_tick = end_tick.max(note.abs_start_tick.get() + note.duration.get());
                }
                let take_range = TickRange::new(start_tick, Tick::new(end_tick))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let mut allocator = self.host.bus().snapshot().id_allocator.clone();
                let new_clip_id = allocator
                    .allocate_clip()
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let mut allocated_note_ids = Vec::with_capacity(notes.len());
                for _ in 0..notes.len() {
                    allocated_note_ids.push(
                        allocator
                            .allocate_note()
                            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    );
                }
                let tx_id = allocator
                    .allocate_transaction()
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let clip_name = NonEmptyString::new("录制乐谱片段")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let label = NonEmptyString::new("提交实时录谱片段")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let tx = Transaction {
                    id: tx_id,
                    actor: Actor::Human,
                    label,
                    commands: vec![Command::CommitRecordedMidiTake {
                        track_id: target_track,
                        mode: self.midi_record.snapshot.mode,
                        quantize: self.midi_record.snapshot.quantize,
                        take_range,
                        notes,
                        new_clip_id,
                        clip_name,
                        allocated_note_ids,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.allocator = allocator;
                self.last_actor = Some(Actor::Human);
                self.sync_after_mutation(true, true)?;
            }
            return Ok(self.midi_record.snapshot.clone());
        }

        let start_tick = Tick::new(self.build_snapshot().playhead_tick);
        self.midi_record.pending_notes.clear();
        self.midi_record.record_track_id = Some(track_id);
        self.midi_record.snapshot.recorded_note_count = 0;
        self.midi_record.snapshot.active_note_count = 0;
        self.midi_record.snapshot.state = MidiRecordSessionState::Recording {
            start_tick,
            active_note_count: 0,
            recorded_note_count: 0,
        };
        let _ = self.midi_record.backend.list_input_ports();
        Ok(self.midi_record.snapshot.clone())
    }

    pub(crate) fn inject_midi_loopback_note_impl(
        &mut self,
        track_id: TrackId,
        pitch: u8,
        velocity: u8,
        start_tick: u64,
        duration_ticks: u64,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        let clamped_pitch = pitch.min(127);
        let clamped_vel = velocity.clamp(1, 127);
        if let Some(handle) = self
            .midi_record
            .backend
            .inject_handle(DEFAULT_VIRTUAL_MIDI_PORT_ID)
        {
            let _ = handle.inject_short_bytes([0x90, clamped_pitch, clamped_vel], 0);
            let _ = handle.inject_short_bytes([0x80, clamped_pitch, 0], 0);
        }
        let _ = self.push_midi_input_bytes_impl([0x90, clamped_pitch, clamped_vel])?;
        let _ = self.push_midi_input_bytes_impl([0x80, clamped_pitch, 0])?;

        self.midi_record.snapshot.input_pulse_counter = self
            .midi_record
            .snapshot
            .input_pulse_counter
            .saturating_add(1);

        if self.midi_record.snapshot.is_recording() {
            self.midi_record.record_track_id.get_or_insert(track_id);
            let pitch_v = MidiPitch::new(clamped_pitch)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let vel_v = MidiVelocity::new(clamped_vel)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let dur_v = TickDuration::new(duration_ticks.max(1))
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            self.midi_record.pending_notes.push(RecordedMidiNote {
                abs_start_tick: Tick::new(start_tick),
                duration: dur_v,
                pitch: pitch_v,
                velocity: vel_v,
            });
            let count = self.midi_record.pending_notes.len();
            self.midi_record.snapshot.recorded_note_count = count;
            if let MidiRecordSessionState::Recording {
                recorded_note_count,
                ..
            } = &mut self.midi_record.snapshot.state
            {
                *recorded_note_count = count;
            }
        }
        Ok(self.midi_record.snapshot.clone())
    }
}
