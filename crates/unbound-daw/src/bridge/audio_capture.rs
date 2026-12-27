use std::collections::BTreeMap;
use std::sync::Arc;

#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalAudioInputBackend;
use unbound_daw_audio::{
    AudioCaptureConsumer, AudioCaptureStateMachine, AudioInputBackend, AudioInputConfig,
    AudioInputStream, DEFAULT_AUDIO_CAPTURE_RING_FRAMES, DEFAULT_VIRTUAL_AUDIO_INPUT_ID,
    EngineCommand, MidiPortBackend, VirtualLoopbackAudioInputBackend, create_audio_capture_ring,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_record::{
    AudioInputDeviceInfo, AudioRecordState, DEFAULT_AUDIO_CAPTURE_CHANNELS,
    DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ, MidiHotplugEvent,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_record::MidiRecordSessionState;
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick, TickDuration};
use unbound_daw_dsp::decode_audio_asset_wav_bytes;

use crate::bridge::ShellEngineBridge;
use crate::bridge::project_bundle::encode_pcm16_stereo_wav_bytes;
use crate::bridge::types::BridgeError;

pub(crate) struct AudioCaptureBridgeState {
    pub(crate) virtual_backend: VirtualLoopbackAudioInputBackend,
    pub(crate) state_machine: AudioCaptureStateMachine,
    pub(crate) active_stream: Option<Box<dyn AudioInputStream>>,
    pub(crate) consumer: Option<AudioCaptureConsumer>,
    pub(crate) captured_left: Vec<f32>,
    pub(crate) captured_right: Vec<f32>,
    pub(crate) devices: Vec<AudioInputDeviceInfo>,
    pub(crate) selected_device_id: Option<String>,
    pub(crate) record_start_tick: Tick,
    pub(crate) record_sample_rate_hz: u32,
}

impl AudioCaptureBridgeState {
    pub(crate) fn new() -> Self {
        let virtual_backend = VirtualLoopbackAudioInputBackend::new();
        let mut state = Self {
            virtual_backend,
            state_machine: AudioCaptureStateMachine::new(),
            active_stream: None,
            consumer: None,
            captured_left: Vec::new(),
            captured_right: Vec::new(),
            devices: Vec::new(),
            selected_device_id: None,
            record_start_tick: Tick::ZERO,
            record_sample_rate_hz: DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
        };
        state.refresh_devices();
        state
    }

    pub(crate) fn refresh_devices(&mut self) {
        let mut list = self
            .virtual_backend
            .list_input_devices()
            .unwrap_or_default();
        #[cfg(feature = "cpal-backend")]
        {
            let cpal_backend = CpalAudioInputBackend::new();
            if let Ok(hw) = cpal_backend.list_input_devices() {
                list.extend(hw);
            }
        }
        list.sort_by(|a, b| a.device_id.as_str().cmp(b.device_id.as_str()));
        let still_present = self
            .selected_device_id
            .as_deref()
            .is_some_and(|id| list.iter().any(|d| d.device_id.as_str() == id));
        if !still_present {
            self.selected_device_id = list
                .iter()
                .find(|d| d.is_default)
                .or_else(|| list.first())
                .map(|d| d.device_id.as_str().to_string());
        }
        self.devices = list;
    }

    pub(crate) fn drain_and_update(&mut self) -> bool {
        let Some(consumer) = self.consumer.as_mut() else {
            return false;
        };
        let drained = consumer.drain_stereo(&mut self.captured_left, &mut self.captured_right);
        let telemetry = consumer.telemetry();
        let stream_alive = self
            .active_stream
            .as_ref()
            .is_some_and(|stream| stream.is_active());
        if !stream_alive
            && matches!(
                self.state_machine.state(),
                AudioRecordState::Recording { .. }
            )
        {
            let _ = self.state_machine.mark_failed("音频输入设备连接已断开");
            if let Some(stream) = self.active_stream.take() {
                stream.stop();
            }
            self.consumer = None;
            return true;
        }
        if matches!(
            self.state_machine.state(),
            AudioRecordState::Recording { .. }
        ) {
            let _ = self.state_machine.update_recording_telemetry(telemetry);
        }
        drained > 0 || telemetry.stream_errors > 0
    }
}

impl ShellEngineBridge {
    pub(crate) fn audio_input_devices_impl(&self) -> Vec<AudioInputDeviceInfo> {
        self.audio_capture.devices.clone()
    }

    pub(crate) fn selected_audio_input_id_impl(&self) -> Option<String> {
        self.audio_capture.selected_device_id.clone()
    }

    pub(crate) fn audio_record_state_impl(&self) -> AudioRecordState {
        self.audio_capture.state_machine.state().clone()
    }

    pub(crate) fn cycle_audio_input_device_impl(
        &mut self,
    ) -> (Vec<AudioInputDeviceInfo>, Option<String>) {
        self.audio_capture.refresh_devices();
        let count = self.audio_capture.devices.len();
        if count > 0 {
            let current_idx = self
                .audio_capture
                .selected_device_id
                .as_deref()
                .and_then(|id| {
                    self.audio_capture
                        .devices
                        .iter()
                        .position(|d| d.device_id.as_str() == id)
                })
                .unwrap_or(0);
            let next_idx = (current_idx + 1) % count;
            self.audio_capture.selected_device_id = Some(
                self.audio_capture.devices[next_idx]
                    .device_id
                    .as_str()
                    .to_string(),
            );
        }
        (
            self.audio_capture.devices.clone(),
            self.audio_capture.selected_device_id.clone(),
        )
    }

    pub(crate) fn audio_record_arm_impl(
        &mut self,
        track_id: TrackId,
        monitor_input: bool,
    ) -> Result<AudioRecordState, BridgeError> {
        self.audio_capture.refresh_devices();
        let device_id_str = self
            .audio_capture
            .selected_device_id
            .clone()
            .unwrap_or_else(|| DEFAULT_VIRTUAL_AUDIO_INPUT_ID.to_string());
        let device_id = NonEmptyString::new(device_id_str)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        if !matches!(
            self.audio_capture.state_machine.state(),
            AudioRecordState::Idle
        ) {
            let _ = self.audio_capture.state_machine.reset_idle();
        }
        self.audio_capture
            .state_machine
            .arm(track_id, device_id, monitor_input)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        Ok(self.audio_capture.state_machine.state().clone())
    }

    pub(crate) fn audio_record_start_impl(
        &mut self,
        start_tick: u64,
    ) -> Result<AudioRecordState, BridgeError> {
        let device_id = match self.audio_capture.state_machine.state() {
            AudioRecordState::Armed { device_id, .. } => device_id.as_str().to_string(),
            _ => {
                return Err(BridgeError::InvalidParam(
                    "请先武装音轨后再开始音频录制".to_string(),
                ));
            }
        };

        let config = AudioInputConfig {
            device_id: device_id.clone(),
            sample_rate_hz: self.sample_rate.get(),
            channels: DEFAULT_AUDIO_CAPTURE_CHANNELS,
            ring_capacity_frames: DEFAULT_AUDIO_CAPTURE_RING_FRAMES,
        };
        let (tap, consumer) = create_audio_capture_ring(config.ring_capacity_frames);

        let stream_res = if device_id.starts_with("virtual:") {
            self.audio_capture
                .virtual_backend
                .open_input_stream(&config, tap)
        } else {
            #[cfg(feature = "cpal-backend")]
            {
                let mut hw = CpalAudioInputBackend::new();
                hw.open_input_stream(&config, tap)
            }
            #[cfg(not(feature = "cpal-backend"))]
            {
                Err(unbound_daw_audio::AudioError::InputDeviceNotFound(
                    device_id,
                ))
            }
        };

        let stream = match stream_res {
            Ok(s) => s,
            Err(err) => {
                let _ = self
                    .audio_capture
                    .state_machine
                    .mark_failed(err.to_string());
                return Err(BridgeError::Audio(err));
            }
        };

        self.audio_capture.captured_left.clear();
        self.audio_capture.captured_right.clear();
        self.audio_capture.record_start_tick = Tick::new(start_tick);
        self.audio_capture.record_sample_rate_hz = stream.sample_rate_hz();
        self.audio_capture.active_stream = Some(stream);
        self.audio_capture.consumer = Some(consumer);
        self.audio_capture
            .state_machine
            .start_recording(Tick::new(start_tick))
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        Ok(self.audio_capture.state_machine.state().clone())
    }

    pub(crate) fn audio_record_inject_sine_impl(
        &mut self,
        freq_hz: f32,
        frames: usize,
        amplitude: f32,
    ) -> Result<AudioRecordState, BridgeError> {
        let device_id = match self.audio_capture.state_machine.state() {
            AudioRecordState::Recording { device_id, .. } => device_id.as_str().to_string(),
            _ => {
                return Err(BridgeError::InvalidParam(
                    "当前未处于音频录制状态".to_string(),
                ));
            }
        };
        let handle = self
            .audio_capture
            .virtual_backend
            .inject_handle(&device_id)
            .ok_or_else(|| {
                BridgeError::InvalidParam("当前输入设备不支持虚拟回环注入".to_string())
            })?;
        let sr = self.audio_capture.record_sample_rate_hz;
        let start_frame = self.audio_capture.captured_left.len() as u64;
        let _ = handle.inject_sine_block(freq_hz, sr, frames, amplitude, start_frame);
        let _ = self.audio_capture.drain_and_update();
        Ok(self.audio_capture.state_machine.state().clone())
    }

    pub(crate) fn audio_record_stop_and_commit_impl(
        &mut self,
    ) -> Result<AudioRecordState, BridgeError> {
        let _ = self.audio_capture.drain_and_update();
        let (track_id, start_tick) = match self.audio_capture.state_machine.state() {
            AudioRecordState::Recording {
                track_id,
                start_tick,
                ..
            } => (*track_id, *start_tick),
            _ => {
                let _ = self.audio_capture.state_machine.reset_idle();
                return Ok(self.audio_capture.state_machine.state().clone());
            }
        };

        let telemetry = self
            .audio_capture
            .consumer
            .as_ref()
            .map(|c| c.telemetry())
            .unwrap_or(unbound_daw_audio::AudioCaptureTelemetry {
                captured_frames: self.audio_capture.captured_left.len() as u64,
                dropped_frames: 0,
                peak_l: 0.0,
                peak_r: 0.0,
                stream_errors: 0,
            });
        if let Some(stream) = self.audio_capture.active_stream.take() {
            stream.stop();
        }
        self.audio_capture.consumer = None;

        let captured_frames = self.audio_capture.captured_left.len() as u64;
        self.audio_capture
            .state_machine
            .begin_finalizing(captured_frames)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        if captured_frames > 0 {
            let asset_name = NonEmptyString::new("录制音频素材")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let clip_name = NonEmptyString::new("录制音频片段")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let _take = self
                .audio_capture
                .state_machine
                .build_take(
                    start_tick,
                    self.audio_capture.record_sample_rate_hz,
                    DEFAULT_AUDIO_CAPTURE_CHANNELS,
                    telemetry,
                    asset_name.clone(),
                    clip_name.clone(),
                )
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

            let wav_bytes = encode_pcm16_stereo_wav_bytes(
                self.audio_capture.record_sample_rate_hz,
                &self.audio_capture.captured_left,
                &self.audio_capture.captured_right,
            );
            let project = self.host.bus().snapshot();
            let mut allocator = project.id_allocator.clone();
            let asset_id = allocator
                .allocate_audio_asset()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let clip_id = allocator
                .allocate_audio_clip()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let tx_id = allocator
                .allocate_transaction()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

            let decoded = decode_audio_asset_wav_bytes(asset_id, &wav_bytes)
                .map_err(|err| BridgeError::InvalidParam(format!("解码录音素材失败：{err}")))?;
            let asset_sr = SampleRate::new(decoded.sample_rate_hz)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let duration_ticks = project
                .timebase
                .sample_to_tick(
                    SampleFrame::new(decoded.frame_count()),
                    asset_sr,
                    RoundingMode::Ceil,
                )
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .get()
                .max(1);

            let asset = AudioAssetRef {
                id: asset_id,
                name: asset_name,
                relative_path: format!("recorded-take-{}.wav", asset_id.get()),
                sample_rate_hz: decoded.sample_rate_hz,
                channels: decoded.original_channels,
                frame_count: decoded.frame_count(),
                content_fnv1a_64: decoded.content_fnv1a_64,
                extra_fields: BTreeMap::new(),
            };
            let clip = AudioClip {
                id: clip_id,
                asset_id,
                name: clip_name,
                start: start_tick,
                duration: TickDuration::new(duration_ticks)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                source_offset_frames: 0,
                gain_db: GainDb::new(0.0)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                fade_in_ticks: 0,
                fade_out_ticks: 0,
                fade_curve: AudioFadeCurve::Linear,
                muted: false,
                stretch_mode: Default::default(),
                stretch_ratio_milli: Default::default(),
                source_bpm_milli: None,
                extra_fields: BTreeMap::new(),
            };
            let tx = Transaction {
                id: tx_id,
                actor: Actor::Human,
                label: NonEmptyString::new("提交音频录制片段")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                commands: vec![
                    Command::RegisterAudioAsset { asset },
                    Command::AddAudioClip { track_id, clip },
                ],
            };
            self.waveform_peaks.insert(asset_id, decoded.peaks.clone());
            self.audio_assets.insert(Arc::new(decoded));
            self.audio_asset_raw_bytes.insert(asset_id, wav_bytes);
            let registry = self.host.registry().clone();
            let _ = self.host.bus_mut().dispatch(tx, &registry)?;
            self.allocator = allocator;
            self.last_actor = Some(Actor::Human);
            self.sync_after_mutation(true, true)?;
        }

        self.audio_capture.captured_left.clear();
        self.audio_capture.captured_right.clear();
        self.audio_capture
            .state_machine
            .reset_idle()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        Ok(self.audio_capture.state_machine.state().clone())
    }

    pub(crate) fn audio_record_reset_impl(&mut self) -> AudioRecordState {
        if let Some(stream) = self.audio_capture.active_stream.take() {
            stream.stop();
        }
        self.audio_capture.consumer = None;
        self.audio_capture.captured_left.clear();
        self.audio_capture.captured_right.clear();
        let _ = self.audio_capture.state_machine.reset_idle();
        self.audio_capture.state_machine.state().clone()
    }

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
