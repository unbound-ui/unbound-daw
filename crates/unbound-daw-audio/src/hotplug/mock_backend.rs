use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use unbound_daw_core::timebase::SampleRate;

use crate::backend::AudioError;
use crate::bridge::AudioRenderProcessor;
use crate::hotplug::error::{StreamErrorSignal, StreamFaultClass};
use crate::hotplug::processor_slot::{ProcessorReturnSlot, ReclaimableProcessor};
use crate::hotplug::supervisor::{
    HotplugOutputDeviceDescriptor, HotplugOutputHost, ManagedOutputStream, OpenStreamFailure,
    OutputStreamRequest,
};
use crate::ring_adapter::VariableBlockAdapter;

struct MockActiveStreamState {
    reclaimable: Option<ReclaimableProcessor>,
    adapter: VariableBlockAdapter,
    channels: u16,
    signal: Arc<StreamErrorSignal>,
}

#[derive(Clone)]
pub struct MockStreamController {
    state: Arc<Mutex<MockActiveStreamState>>,
    signal: Arc<StreamErrorSignal>,
}

impl MockStreamController {
    pub fn drive_callback(
        &self,
        frames: usize,
        out_interleaved: &mut [f32],
    ) -> Result<usize, AudioError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| AudioError::StreamBuildFailed("mock stream lock poisoned".to_owned()))?;
        let channels = usize::from(guard.channels);
        if channels == 0 {
            return Ok(0);
        }
        let needed = frames.saturating_mul(channels);
        if out_interleaved.len() < needed {
            return Err(AudioError::UnsupportedStreamConfig(
                "output slice smaller than frames * channels".to_owned(),
            ));
        }
        let slice = &mut out_interleaved[..needed];
        let xruns = guard.signal.take_pending_xruns();
        let MockActiveStreamState {
            reclaimable,
            adapter,
            signal,
            ..
        } = &mut *guard;
        let Some(rec) = reclaimable.as_mut() else {
            return Err(AudioError::BackendNotRunning);
        };
        let Some(processor) = rec.processor_mut() else {
            return Err(AudioError::BackendNotRunning);
        };
        if xruns > 0 {
            processor.record_xruns(xruns);
        }
        adapter.fill_interleaved_timed(processor, slice, channels);
        signal.record_callback_heartbeat();
        Ok(frames)
    }

    pub fn inject_fault(&self, fault: StreamFaultClass) {
        self.signal.record_fault(fault);
    }

    pub fn signal(&self) -> Arc<StreamErrorSignal> {
        Arc::clone(&self.signal)
    }
}

pub struct MockManagedOutputStream {
    device_id: String,
    device_name: String,
    sample_rate: SampleRate,
    channels: u16,
    buffer_frames: u32,
    signal: Arc<StreamErrorSignal>,
    state: Arc<Mutex<MockActiveStreamState>>,
    return_slot: ProcessorReturnSlot,
}

impl ManagedOutputStream for MockManagedOutputStream {
    fn device_id(&self) -> &str {
        &self.device_id
    }

    fn device_name(&self) -> &str {
        &self.device_name
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    fn error_signal(&self) -> Arc<StreamErrorSignal> {
        Arc::clone(&self.signal)
    }

    fn stop_and_reclaim(mut self: Box<Self>) -> Result<AudioRenderProcessor, AudioError> {
        if let Ok(mut guard) = self.state.lock() {
            guard.reclaimable = None;
        }
        self.return_slot.take().ok_or(AudioError::BackendNotRunning)
    }
}

impl Drop for MockManagedOutputStream {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.reclaimable = None;
        }
    }
}

pub struct MockHotplugBackend {
    devices: BTreeMap<String, HotplugOutputDeviceDescriptor>,
    buffer_frames: u32,
    fail_next_opens: u32,
    last_stream_controller: Option<MockStreamController>,
    open_count: u64,
}

impl Default for MockHotplugBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl MockHotplugBackend {
    pub fn new() -> Self {
        Self {
            devices: BTreeMap::new(),
            buffer_frames: 256,
            fail_next_opens: 0,
            last_stream_controller: None,
            open_count: 0,
        }
    }

    pub fn with_buffer_frames(mut self, buffer_frames: u32) -> Self {
        self.buffer_frames = buffer_frames.max(64);
        self
    }

    pub fn register_device(&mut self, descriptor: HotplugOutputDeviceDescriptor) {
        self.devices
            .insert(descriptor.device_id.clone(), descriptor);
    }

    pub fn unplug_device(&mut self, device_id: &str) -> bool {
        let removed = self.devices.remove(device_id).is_some();
        if removed && let Some(ctrl) = self.last_stream_controller.as_ref() {
            ctrl.inject_fault(StreamFaultClass::DeviceDisconnected);
        }
        removed
    }

    pub fn set_fail_next_opens(&mut self, count: u32) {
        self.fail_next_opens = count;
    }

    pub fn active_stream_controller(&self) -> Option<MockStreamController> {
        self.last_stream_controller.clone()
    }

    pub fn open_count(&self) -> u64 {
        self.open_count
    }
}

impl HotplugOutputHost for MockHotplugBackend {
    fn list_output_devices(&self) -> Result<Vec<HotplugOutputDeviceDescriptor>, AudioError> {
        Ok(self.devices.values().cloned().collect())
    }

    fn open_output_stream(
        &mut self,
        request: &OutputStreamRequest,
        processor: AudioRenderProcessor,
    ) -> Result<Box<dyn ManagedOutputStream>, Box<OpenStreamFailure>> {
        if self.fail_next_opens > 0 {
            self.fail_next_opens -= 1;
            return Err(OpenStreamFailure::boxed(
                AudioError::StreamBuildFailed("injected mock open failure".to_owned()),
                processor,
            ));
        }

        let Some(desc) = self.devices.get(&request.device_id) else {
            return Err(OpenStreamFailure::boxed(
                AudioError::NoOutputDevice,
                processor,
            ));
        };

        let Some(negotiated_sr) = desc.negotiate_sample_rate(
            request.preferred_sample_rate,
            request.require_exact_sample_rate,
        ) else {
            return Err(OpenStreamFailure::boxed(
                AudioError::UnsupportedStreamConfig(format!(
                    "mock device '{}' does not support {} Hz",
                    desc.display_name,
                    request.preferred_sample_rate.get()
                )),
                processor,
            ));
        };

        let (return_slot, return_handle) = ProcessorReturnSlot::pair();
        let reclaimable = ReclaimableProcessor::new(processor, return_handle);
        let signal = Arc::new(StreamErrorSignal::new());
        let state = Arc::new(Mutex::new(MockActiveStreamState {
            reclaimable: Some(reclaimable),
            adapter: VariableBlockAdapter::new(),
            channels: desc.channels,
            signal: Arc::clone(&signal),
        }));

        let controller = MockStreamController {
            state: Arc::clone(&state),
            signal: Arc::clone(&signal),
        };
        self.last_stream_controller = Some(controller);
        self.open_count = self.open_count.saturating_add(1);

        Ok(Box::new(MockManagedOutputStream {
            device_id: desc.device_id.clone(),
            device_name: desc.display_name.clone(),
            sample_rate: negotiated_sr,
            channels: desc.channels,
            buffer_frames: self.buffer_frames,
            signal,
            state,
            return_slot,
        }))
    }
}
