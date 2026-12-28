#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalAudioInputBackend;
use unbound_daw_audio::{
    AudioCaptureConsumer, AudioCaptureStateMachine, AudioInputBackend, AudioInputStream,
    VirtualLoopbackAudioInputBackend,
};
use unbound_daw_core::audio_record::{
    AudioInputDeviceInfo, AudioRecordState, DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
};
use unbound_daw_core::timebase::Tick;

use crate::bridge::ShellEngineBridge;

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
}
