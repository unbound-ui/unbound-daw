use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use unbound_daw_core::audio_record::{
    AudioCaptureTake, AudioInputDeviceInfo, AudioRecordError, AudioRecordState,
    DEFAULT_AUDIO_CAPTURE_CHANNELS, DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString};
use unbound_daw_core::timebase::Tick;

use crate::audio_input::{
    AudioCaptureCounters, AudioCaptureTelemetry, AudioInputBackend, AudioInputBackendKind,
    AudioInputConfig, AudioInputStream, AudioRecorderTap, sanitize_peak,
};
use crate::backend::AudioError;

pub const DEFAULT_VIRTUAL_AUDIO_INPUT_ID: &str = "virtual:audio-in-0";
pub const DEFAULT_VIRTUAL_AUDIO_INPUT_NAME: &str = "Virtual Audio Loopback 1";

struct VirtualAudioSlot {
    info: AudioInputDeviceInfo,
    present: AtomicBool,
    active: AtomicBool,
    counters: Mutex<Option<Arc<AudioCaptureCounters>>>,
    tap: Mutex<Option<AudioRecorderTap>>,
}

#[derive(Clone)]
pub struct VirtualAudioInjectHandle {
    slot: Arc<VirtualAudioSlot>,
}

impl VirtualAudioInjectHandle {
    pub fn device_id(&self) -> &str {
        self.slot.info.device_id.as_str()
    }

    pub fn is_active(&self) -> bool {
        self.slot.present.load(Ordering::Acquire) && self.slot.active.load(Ordering::Acquire)
    }

    pub fn inject_interleaved_f32(&self, samples: &[f32], input_channels: u16) -> usize {
        if !self.is_active() {
            return 0;
        }
        let Ok(mut guard) = self.slot.tap.lock() else {
            return 0;
        };
        let Some(tap) = guard.as_mut() else {
            return 0;
        };
        tap.push_interleaved_f32(samples, input_channels)
    }

    pub fn inject_sine_block(
        &self,
        freq_hz: f32,
        sample_rate_hz: u32,
        frames: usize,
        amplitude: f32,
        start_frame: u64,
    ) -> usize {
        if !self.is_active() || sample_rate_hz == 0 || frames == 0 {
            return 0;
        }
        let amp = amplitude.clamp(0.0, 1.0);
        let sr = sample_rate_hz as f32;
        let mut interleaved = Vec::with_capacity(frames.saturating_mul(2));
        for i in 0..frames {
            let phase = ((start_frame + i as u64) as f32) * freq_hz / sr;
            let sample = (phase * TAU).sin() * amp;
            interleaved.push(sample);
            interleaved.push(sample);
        }
        self.inject_interleaved_f32(&interleaved, 2)
    }

    pub fn disconnect(&self) {
        self.slot.present.store(false, Ordering::Release);
        self.slot.active.store(false, Ordering::Release);
        if let Ok(mut guard) = self.slot.tap.lock() {
            *guard = None;
        }
    }
}

pub struct VirtualAudioInputStream {
    info: AudioInputDeviceInfo,
    sample_rate_hz: u32,
    channels: u16,
    counters: Arc<AudioCaptureCounters>,
    slot: Arc<VirtualAudioSlot>,
}

impl AudioInputStream for VirtualAudioInputStream {
    fn device_info(&self) -> &AudioInputDeviceInfo {
        &self.info
    }

    fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn is_active(&self) -> bool {
        self.slot.present.load(Ordering::Acquire) && self.slot.active.load(Ordering::Acquire)
    }

    fn captured_frames(&self) -> u64 {
        self.counters.captured_frames()
    }

    fn dropped_frames(&self) -> u64 {
        self.counters.dropped_frames()
    }

    fn stop(self: Box<Self>) {
        self.slot.active.store(false, Ordering::Release);
        if let Ok(mut guard) = self.slot.tap.lock() {
            *guard = None;
        }
        if let Ok(mut cguard) = self.slot.counters.lock() {
            *cguard = None;
        }
    }
}

impl Drop for VirtualAudioInputStream {
    fn drop(&mut self) {
        self.slot.active.store(false, Ordering::Release);
        if let Ok(mut guard) = self.slot.tap.lock() {
            *guard = None;
        }
        if let Ok(mut cguard) = self.slot.counters.lock() {
            *cguard = None;
        }
    }
}

pub struct VirtualLoopbackAudioInputBackend {
    devices: BTreeMap<String, Arc<VirtualAudioSlot>>,
}

impl Default for VirtualLoopbackAudioInputBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualLoopbackAudioInputBackend {
    pub fn new() -> Self {
        let mut backend = Self {
            devices: BTreeMap::new(),
        };
        let _ = backend.register_device(
            DEFAULT_VIRTUAL_AUDIO_INPUT_ID,
            DEFAULT_VIRTUAL_AUDIO_INPUT_NAME,
            DEFAULT_AUDIO_CAPTURE_CHANNELS,
            DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
            true,
        );
        backend
    }

    pub fn empty() -> Self {
        Self {
            devices: BTreeMap::new(),
        }
    }

    pub fn register_device(
        &mut self,
        device_id: &str,
        name: &str,
        channels: u16,
        default_sample_rate_hz: u32,
        is_default: bool,
    ) -> Result<VirtualAudioInjectHandle, AudioError> {
        let id = NonEmptyString::new(device_id)
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;
        let display = NonEmptyString::new(name)
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;
        let info = AudioInputDeviceInfo {
            device_id: id,
            name: display,
            channels,
            default_sample_rate_hz,
            is_default,
            is_virtual: true,
        };
        info.validate()
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;
        let slot = Arc::new(VirtualAudioSlot {
            info,
            present: AtomicBool::new(true),
            active: AtomicBool::new(false),
            counters: Mutex::new(None),
            tap: Mutex::new(None),
        });
        self.devices
            .insert(device_id.trim().to_owned(), Arc::clone(&slot));
        Ok(VirtualAudioInjectHandle { slot })
    }

    pub fn remove_device(&mut self, device_id: &str) -> bool {
        let Some(slot) = self.devices.remove(device_id) else {
            return false;
        };
        slot.present.store(false, Ordering::Release);
        slot.active.store(false, Ordering::Release);
        if let Ok(mut guard) = slot.tap.lock() {
            *guard = None;
        }
        true
    }

    pub fn inject_handle(&self, device_id: &str) -> Option<VirtualAudioInjectHandle> {
        self.devices
            .get(device_id)
            .map(|slot| VirtualAudioInjectHandle {
                slot: Arc::clone(slot),
            })
    }

    pub fn default_inject_handle(&self) -> Option<VirtualAudioInjectHandle> {
        self.inject_handle(DEFAULT_VIRTUAL_AUDIO_INPUT_ID)
    }
}

impl AudioInputBackend for VirtualLoopbackAudioInputBackend {
    fn backend_kind(&self) -> AudioInputBackendKind {
        AudioInputBackendKind::VirtualLoopback
    }

    fn list_input_devices(&self) -> Result<Vec<AudioInputDeviceInfo>, AudioError> {
        let mut out: Vec<AudioInputDeviceInfo> = self
            .devices
            .values()
            .filter(|slot| slot.present.load(Ordering::Acquire))
            .map(|slot| slot.info.clone())
            .collect();
        out.sort_by(|a, b| a.device_id.as_str().cmp(b.device_id.as_str()));
        Ok(out)
    }

    fn open_input_stream(
        &mut self,
        config: &AudioInputConfig,
        tap: AudioRecorderTap,
    ) -> Result<Box<dyn AudioInputStream>, AudioError> {
        config.validate()?;
        let slot = self
            .devices
            .get(&config.device_id)
            .filter(|s| s.present.load(Ordering::Acquire))
            .ok_or_else(|| AudioError::InputDeviceNotFound(config.device_id.clone()))?;
        let mut tap_guard = slot
            .tap
            .lock()
            .map_err(|_| AudioError::StreamBuildFailed("virtual input lock poisoned".to_owned()))?;
        if tap_guard.is_some() {
            return Err(AudioError::InputDeviceAlreadyOpen(config.device_id.clone()));
        }
        let counters = Arc::clone(tap.counters());
        *tap_guard = Some(tap);
        if let Ok(mut cguard) = slot.counters.lock() {
            *cguard = Some(Arc::clone(&counters));
        }
        slot.active.store(true, Ordering::Release);
        Ok(Box::new(VirtualAudioInputStream {
            info: slot.info.clone(),
            sample_rate_hz: config.sample_rate_hz,
            channels: config.channels,
            counters,
            slot: Arc::clone(slot),
        }))
    }
}

#[derive(Debug, Default)]
pub struct AudioCaptureStateMachine {
    state: AudioRecordState,
}

impl AudioCaptureStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state(&self) -> &AudioRecordState {
        &self.state
    }

    pub fn arm(
        &mut self,
        track_id: TrackId,
        device_id: NonEmptyString,
        monitor_input: bool,
    ) -> Result<(), AudioRecordError> {
        let next = AudioRecordState::Armed {
            track_id,
            device_id,
            monitor_input,
        };
        self.transition(next)
    }

    pub fn start_recording(&mut self, start_tick: Tick) -> Result<(), AudioRecordError> {
        let (track_id, device_id) = match &self.state {
            AudioRecordState::Armed {
                track_id,
                device_id,
                ..
            } => (*track_id, device_id.clone()),
            _ => {
                return Err(AudioRecordError::InvalidStateTransition {
                    from: self.state.state_name().to_owned(),
                    to: "recording".to_owned(),
                });
            }
        };
        let next = AudioRecordState::Recording {
            track_id,
            device_id,
            start_tick,
            captured_frames: 0,
            dropped_frames: 0,
            peak_l: FiniteF64::new(0.0)?,
            peak_r: FiniteF64::new(0.0)?,
        };
        self.transition(next)
    }

    pub fn update_recording_telemetry(
        &mut self,
        telemetry: AudioCaptureTelemetry,
    ) -> Result<(), AudioRecordError> {
        let (track_id, device_id, start_tick) = match &self.state {
            AudioRecordState::Recording {
                track_id,
                device_id,
                start_tick,
                ..
            } => (*track_id, device_id.clone(), *start_tick),
            _ => {
                return Err(AudioRecordError::InvalidStateTransition {
                    from: self.state.state_name().to_owned(),
                    to: "recording".to_owned(),
                });
            }
        };
        let next = AudioRecordState::Recording {
            track_id,
            device_id,
            start_tick,
            captured_frames: telemetry.captured_frames,
            dropped_frames: telemetry.dropped_frames,
            peak_l: FiniteF64::new(f64::from(sanitize_peak(telemetry.peak_l)))?,
            peak_r: FiniteF64::new(f64::from(sanitize_peak(telemetry.peak_r)))?,
        };
        self.transition(next)
    }

    pub fn begin_finalizing(&mut self, captured_frames: u64) -> Result<(), AudioRecordError> {
        let track_id = match &self.state {
            AudioRecordState::Recording { track_id, .. } => *track_id,
            _ => {
                return Err(AudioRecordError::InvalidStateTransition {
                    from: self.state.state_name().to_owned(),
                    to: "finalizing".to_owned(),
                });
            }
        };
        self.transition(AudioRecordState::Finalizing {
            track_id,
            captured_frames,
        })
    }

    pub fn build_take(
        &self,
        start_tick: Tick,
        sample_rate_hz: u32,
        channels: u16,
        telemetry: AudioCaptureTelemetry,
        asset_name: NonEmptyString,
        suggested_clip_name: NonEmptyString,
    ) -> Result<AudioCaptureTake, AudioRecordError> {
        let track_id =
            self.state
                .active_track_id()
                .ok_or(AudioRecordError::InvalidStateTransition {
                    from: self.state.state_name().to_owned(),
                    to: "finalizing".to_owned(),
                })?;
        let peak_linear = FiniteF64::new(f64::from(
            sanitize_peak(telemetry.peak_l).max(sanitize_peak(telemetry.peak_r)),
        ))?;
        let take = AudioCaptureTake {
            track_id,
            start_tick,
            sample_rate_hz,
            channels,
            frame_count: telemetry.captured_frames,
            dropped_frames: telemetry.dropped_frames,
            peak_linear,
            asset_name,
            suggested_clip_name,
        };
        take.validate()?;
        Ok(take)
    }

    pub fn mark_failed(&mut self, reason: impl Into<String>) -> Result<(), AudioRecordError> {
        self.transition(AudioRecordState::Failed {
            reason: reason.into(),
        })
    }

    pub fn reset_idle(&mut self) -> Result<(), AudioRecordError> {
        self.transition(AudioRecordState::Idle)
    }

    fn transition(&mut self, next: AudioRecordState) -> Result<(), AudioRecordError> {
        self.state.validate_transition(&next)?;
        self.state = next;
        Ok(())
    }
}
