use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::backend::AudioError;
use crate::bridge::{AudioEngineController, AudioRenderProcessor};
use crate::command::EngineCommand;
use crate::hotplug::error::{StreamErrorSignal, StreamFaultClass};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackClockMode {
    ManualStep,
    WallClock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub min_timeout_ms: u64,
    pub stall_buffer_multiplier: u32,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            min_timeout_ms: 500,
            stall_buffer_multiplier: 8,
        }
    }
}

impl WatchdogConfig {
    pub fn effective_timeout_ms(&self, sample_rate: SampleRate, buffer_frames: u32) -> u64 {
        let frames = u64::from(buffer_frames.max(BLOCK_FRAMES as u32));
        let sr = u64::from(sample_rate.get().max(1));
        let period_ms_ceil = frames.saturating_mul(1_000).div_ceil(sr);
        let scaled = period_ms_ceil.saturating_mul(u64::from(self.stall_buffer_multiplier.max(1)));
        self.min_timeout_ms.max(scaled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffPolicy {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub multiplier: u32,
    pub max_attempts: Option<u32>,
}

impl Default for BackoffPolicy {
    fn default() -> Self {
        Self {
            initial_delay_ms: 100,
            max_delay_ms: 2_000,
            multiplier: 2,
            max_attempts: None,
        }
    }
}

impl BackoffPolicy {
    pub const fn immediate_for_test() -> Self {
        Self {
            initial_delay_ms: 0,
            max_delay_ms: 0,
            multiplier: 1,
            max_attempts: None,
        }
    }

    pub fn delay_for_attempt(&self, attempt: u32) -> u64 {
        if self.initial_delay_ms == 0 || self.max_delay_ms == 0 {
            return 0;
        }
        let mult = u64::from(self.multiplier.max(1));
        let mut delay = self.initial_delay_ms;
        for _ in 0..attempt {
            delay = delay.saturating_mul(mult).min(self.max_delay_ms);
            if delay >= self.max_delay_ms {
                break;
            }
        }
        delay.min(self.max_delay_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugOutputDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub channels: u16,
    pub supported_sample_rates: Vec<u32>,
    pub default_sample_rate_hz: u32,
    pub is_default: bool,
}

impl HotplugOutputDeviceDescriptor {
    pub fn negotiate_sample_rate(
        &self,
        preferred: SampleRate,
        require_exact: bool,
    ) -> Option<SampleRate> {
        let target = preferred.get();
        if self.supported_sample_rates.contains(&target) {
            return Some(preferred);
        }
        if require_exact {
            return None;
        }
        let mut best: Option<(u32, SampleRate)> = None;
        for &hz in &self.supported_sample_rates {
            let Ok(sr) = SampleRate::new(hz) else {
                continue;
            };
            let dist = hz.abs_diff(target);
            if best.is_none_or(|(best_dist, _)| dist < best_dist) {
                best = Some((dist, sr));
            }
        }
        if let Some((_, sr)) = best {
            return Some(sr);
        }
        SampleRate::new(self.default_sample_rate_hz).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputStreamRequest {
    pub device_id: String,
    pub preferred_sample_rate: SampleRate,
    pub require_exact_sample_rate: bool,
}

pub struct OpenStreamFailure {
    pub error: AudioError,
    pub processor: AudioRenderProcessor,
}

impl OpenStreamFailure {
    pub fn boxed(error: AudioError, processor: AudioRenderProcessor) -> Box<Self> {
        Box::new(Self { error, processor })
    }
}

pub trait ManagedOutputStream: Send {
    fn device_id(&self) -> &str;
    fn device_name(&self) -> &str;
    fn sample_rate(&self) -> SampleRate;
    fn channels(&self) -> u16;
    fn buffer_frames(&self) -> u32;
    fn error_signal(&self) -> Arc<StreamErrorSignal>;
    fn stop_and_reclaim(self: Box<Self>) -> Result<AudioRenderProcessor, AudioError>;
}

pub trait HotplugOutputHost {
    fn list_output_devices(&self) -> Result<Vec<HotplugOutputDeviceDescriptor>, AudioError>;
    fn open_output_stream(
        &mut self,
        request: &OutputStreamRequest,
        processor: AudioRenderProcessor,
    ) -> Result<Box<dyn ManagedOutputStream>, Box<OpenStreamFailure>>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    StreamFault(StreamFaultClass),
    WatchdogStalled,
    InitialOpenFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SupervisorState {
    Idle,
    RunningHardware {
        device_id: String,
        device_name: String,
        sample_rate: SampleRate,
        channels: u16,
    },
    FallbackNullClock {
        reason: FallbackReason,
        since_ms: u64,
        last_device_id: Option<String>,
    },
    Reconnecting {
        attempt: u32,
        next_retry_ms: u64,
        last_error: Option<String>,
    },
    Rebinding {
        target_device_id: String,
        negotiated_sample_rate: SampleRate,
        channels: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    DeviceConnected {
        device_id: String,
        device_name: String,
        sample_rate: SampleRate,
        channels: u16,
    },
    DeviceDisconnected {
        device_id: Option<String>,
        reason: FallbackReason,
    },
    DeviceRerouted {
        device_id: String,
    },
    FallbackToNullClock {
        reason: FallbackReason,
    },
    AllNotesOffTriggered,
    ReconnectAttemptFailed {
        attempt: u32,
        error: String,
    },
    SampleRateChanged {
        old: SampleRate,
        new: SampleRate,
    },
    DeviceReconnected {
        device_id: String,
        device_name: String,
        sample_rate: SampleRate,
        channels: u16,
    },
}

struct NullClockFallbackRunner {
    mode: FallbackClockMode,
    processor: Option<AudioRenderProcessor>,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<AudioRenderProcessor>>,
}

impl NullClockFallbackRunner {
    fn start(mode: FallbackClockMode, processor: AudioRenderProcessor) -> Self {
        let sample_rate = processor.sample_rate();
        let stop_flag = Arc::new(AtomicBool::new(false));
        match mode {
            FallbackClockMode::ManualStep => Self {
                mode,
                processor: Some(processor),
                stop_flag,
                worker: None,
            },
            FallbackClockMode::WallClock => {
                let flag = Arc::clone(&stop_flag);
                let block_duration =
                    Duration::from_secs_f64((BLOCK_FRAMES as f64) / f64::from(sample_rate.get()));
                let mut proc_owned = processor;
                let worker = thread::spawn(move || {
                    let mut block = BlockOutput::zeroed();
                    let mut next_tick = Instant::now();
                    while !flag.load(Ordering::Acquire) {
                        proc_owned.process_block(&mut block);
                        next_tick += block_duration;
                        let now = Instant::now();
                        if next_tick > now {
                            thread::sleep(next_tick - now);
                        } else {
                            next_tick = now;
                        }
                    }
                    proc_owned
                });
                Self {
                    mode,
                    processor: None,
                    stop_flag,
                    worker: Some(worker),
                }
            }
        }
    }

    fn step_block(&mut self, out: &mut BlockOutput) -> Result<(), AudioError> {
        if self.mode != FallbackClockMode::ManualStep {
            return Err(AudioError::ManualStepUnsupported);
        }
        let processor = self
            .processor
            .as_mut()
            .ok_or(AudioError::BackendNotRunning)?;
        processor.process_block(out);
        Ok(())
    }

    fn stop_and_reclaim(mut self) -> Result<AudioRenderProcessor, AudioError> {
        match self.mode {
            FallbackClockMode::ManualStep => {
                self.processor.take().ok_or(AudioError::BackendNotRunning)
            }
            FallbackClockMode::WallClock => {
                self.stop_flag.store(true, Ordering::Release);
                if let Some(handle) = self.worker.take() {
                    handle.join().map_err(|_| {
                        AudioError::StreamBuildFailed("null clock worker panicked".to_owned())
                    })
                } else {
                    self.processor.take().ok_or(AudioError::BackendNotRunning)
                }
            }
        }
    }
}

impl Drop for NullClockFallbackRunner {
    fn drop(&mut self) {
        if self.mode == FallbackClockMode::WallClock {
            self.stop_flag.store(true, Ordering::Release);
            if let Some(handle) = self.worker.take()
                && let Ok(processor) = handle.join()
            {
                self.processor = Some(processor);
            }
        }
    }
}

struct OpenedOutputStream {
    stream: Box<dyn ManagedOutputStream>,
    old_sample_rate: SampleRate,
    new_sample_rate: SampleRate,
}

pub struct AudioDeviceSupervisor<H: HotplugOutputHost> {
    host: H,
    watchdog: WatchdogConfig,
    backoff: BackoffPolicy,
    fallback_mode: FallbackClockMode,
    allow_adaptive_sample_rate: bool,
    preferred_device_id: Option<String>,
    active_sample_rate: SampleRate,
    state: SupervisorState,
    hardware_stream: Option<Box<dyn ManagedOutputStream>>,
    fallback_runner: Option<NullClockFallbackRunner>,
    last_heartbeat_count: u64,
    last_heartbeat_ms: u64,
    reconnect_attempt: u32,
    next_retry_ms: u64,
    all_notes_off_count: u64,
}

impl<H: HotplugOutputHost> AudioDeviceSupervisor<H> {
    pub fn new(
        host: H,
        initial_sample_rate: SampleRate,
        watchdog: WatchdogConfig,
        backoff: BackoffPolicy,
        fallback_mode: FallbackClockMode,
    ) -> Self {
        Self {
            host,
            watchdog,
            backoff,
            fallback_mode,
            allow_adaptive_sample_rate: true,
            preferred_device_id: None,
            active_sample_rate: initial_sample_rate,
            state: SupervisorState::Idle,
            hardware_stream: None,
            fallback_runner: None,
            last_heartbeat_count: 0,
            last_heartbeat_ms: 0,
            reconnect_attempt: 0,
            next_retry_ms: 0,
            all_notes_off_count: 0,
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn state(&self) -> &SupervisorState {
        &self.state
    }

    pub fn active_sample_rate(&self) -> SampleRate {
        self.active_sample_rate
    }

    pub fn all_notes_off_count(&self) -> u64 {
        self.all_notes_off_count
    }

    pub fn set_allow_adaptive_sample_rate(&mut self, allow: bool) {
        self.allow_adaptive_sample_rate = allow;
    }

    pub fn set_preferred_device_id(&mut self, device_id: Option<String>) {
        self.preferred_device_id = device_id;
    }

    pub fn is_fallback_active(&self) -> bool {
        self.fallback_runner.is_some()
    }

    pub fn start(
        &mut self,
        preferred_device_id: Option<String>,
        processor: AudioRenderProcessor,
        now_ms: u64,
        controller: Option<&mut AudioEngineController>,
    ) -> Vec<HotplugEvent> {
        self.preferred_device_id = preferred_device_id;
        self.active_sample_rate = processor.sample_rate();
        let mut events = Vec::new();

        match self.try_open_best_device(processor, false) {
            Ok(opened) => {
                let signal = opened.stream.error_signal();
                self.last_heartbeat_count = signal.callback_heartbeats();
                self.last_heartbeat_ms = now_ms;
                self.reconnect_attempt = 0;
                self.next_retry_ms = now_ms;
                self.active_sample_rate = opened.new_sample_rate;
                let device_id = opened.stream.device_id().to_owned();
                let device_name = opened.stream.device_name().to_owned();
                let channels = opened.stream.channels();
                self.state = SupervisorState::RunningHardware {
                    device_id: device_id.clone(),
                    device_name: device_name.clone(),
                    sample_rate: opened.new_sample_rate,
                    channels,
                };
                self.hardware_stream = Some(opened.stream);
                if opened.old_sample_rate != opened.new_sample_rate {
                    events.push(HotplugEvent::SampleRateChanged {
                        old: opened.old_sample_rate,
                        new: opened.new_sample_rate,
                    });
                }
                events.push(HotplugEvent::DeviceConnected {
                    device_id,
                    device_name,
                    sample_rate: opened.new_sample_rate,
                    channels,
                });
            }
            Err(failure) => {
                self.enter_fallback(
                    failure.processor,
                    FallbackReason::InitialOpenFailed,
                    None,
                    now_ms,
                    controller,
                    &mut events,
                );
            }
        }
        events
    }

    pub fn poll(
        &mut self,
        now_ms: u64,
        controller: Option<&mut AudioEngineController>,
    ) -> Vec<HotplugEvent> {
        let mut events = Vec::new();

        if let Some(stream) = self.hardware_stream.as_ref() {
            let signal = stream.error_signal();
            let device_id = stream.device_id().to_owned();
            if signal.take_rerouted() {
                events.push(HotplugEvent::DeviceRerouted {
                    device_id: device_id.clone(),
                });
            }

            let fault = signal.take_fault();
            let fatal_fault = fault.filter(|f| f.requires_recovery());
            let disconnected = signal.is_disconnected();
            if fatal_fault.is_some() || disconnected {
                let reason = FallbackReason::StreamFault(
                    fatal_fault.unwrap_or(StreamFaultClass::DeviceDisconnected),
                );
                self.transition_hardware_to_fallback(
                    reason,
                    Some(device_id),
                    now_ms,
                    controller,
                    &mut events,
                );
                return events;
            }

            let heartbeats = signal.callback_heartbeats();
            if heartbeats > self.last_heartbeat_count {
                self.last_heartbeat_count = heartbeats;
                self.last_heartbeat_ms = now_ms;
            } else {
                let timeout_ms = self
                    .watchdog
                    .effective_timeout_ms(stream.sample_rate(), stream.buffer_frames());
                if now_ms.saturating_sub(self.last_heartbeat_ms) >= timeout_ms {
                    self.transition_hardware_to_fallback(
                        FallbackReason::WatchdogStalled,
                        Some(device_id),
                        now_ms,
                        controller,
                        &mut events,
                    );
                    return events;
                }
            }
            return events;
        }

        if self.fallback_runner.is_some() {
            if let Some(max_attempts) = self.backoff.max_attempts
                && self.reconnect_attempt >= max_attempts
            {
                return events;
            }
            if now_ms < self.next_retry_ms {
                return events;
            }

            self.state = SupervisorState::Reconnecting {
                attempt: self.reconnect_attempt,
                next_retry_ms: self.next_retry_ms,
                last_error: None,
            };

            let Some(runner) = self.fallback_runner.take() else {
                return events;
            };
            let Ok(processor) = runner.stop_and_reclaim() else {
                return events;
            };

            match self.try_open_best_device(processor, true) {
                Ok(opened) => {
                    let signal = opened.stream.error_signal();
                    self.last_heartbeat_count = signal.callback_heartbeats();
                    self.last_heartbeat_ms = now_ms;
                    self.reconnect_attempt = 0;
                    self.next_retry_ms = now_ms;
                    self.active_sample_rate = opened.new_sample_rate;
                    let device_id = opened.stream.device_id().to_owned();
                    let device_name = opened.stream.device_name().to_owned();
                    let channels = opened.stream.channels();
                    self.state = SupervisorState::RunningHardware {
                        device_id: device_id.clone(),
                        device_name: device_name.clone(),
                        sample_rate: opened.new_sample_rate,
                        channels,
                    };
                    self.hardware_stream = Some(opened.stream);
                    if opened.old_sample_rate != opened.new_sample_rate {
                        events.push(HotplugEvent::SampleRateChanged {
                            old: opened.old_sample_rate,
                            new: opened.new_sample_rate,
                        });
                    }
                    events.push(HotplugEvent::DeviceReconnected {
                        device_id,
                        device_name,
                        sample_rate: opened.new_sample_rate,
                        channels,
                    });
                }
                Err(failure) => {
                    self.fallback_runner = Some(NullClockFallbackRunner::start(
                        self.fallback_mode,
                        failure.processor,
                    ));
                    let attempt = self.reconnect_attempt;
                    let delay = self.backoff.delay_for_attempt(attempt);
                    self.reconnect_attempt = self.reconnect_attempt.saturating_add(1);
                    self.next_retry_ms = now_ms.saturating_add(delay);
                    let err_msg = failure.error.to_string();
                    self.state = SupervisorState::Reconnecting {
                        attempt: self.reconnect_attempt,
                        next_retry_ms: self.next_retry_ms,
                        last_error: Some(err_msg.clone()),
                    };
                    events.push(HotplugEvent::ReconnectAttemptFailed {
                        attempt,
                        error: err_msg,
                    });
                }
            }
        }

        events
    }

    pub fn step_fallback_block(&mut self, out: &mut BlockOutput) -> Result<bool, AudioError> {
        let Some(runner) = self.fallback_runner.as_mut() else {
            return Ok(false);
        };
        runner.step_block(out)?;
        Ok(true)
    }

    pub fn stop_and_reclaim(&mut self) -> Result<AudioRenderProcessor, AudioError> {
        self.state = SupervisorState::Idle;
        if let Some(stream) = self.hardware_stream.take() {
            return stream.stop_and_reclaim();
        }
        if let Some(runner) = self.fallback_runner.take() {
            return runner.stop_and_reclaim();
        }
        Err(AudioError::BackendNotRunning)
    }

    fn transition_hardware_to_fallback(
        &mut self,
        reason: FallbackReason,
        last_device_id: Option<String>,
        now_ms: u64,
        controller: Option<&mut AudioEngineController>,
        events: &mut Vec<HotplugEvent>,
    ) {
        events.push(HotplugEvent::DeviceDisconnected {
            device_id: last_device_id.clone(),
            reason,
        });
        if let Some(stream) = self.hardware_stream.take()
            && let Ok(processor) = stream.stop_and_reclaim()
        {
            self.enter_fallback(
                processor,
                reason,
                last_device_id,
                now_ms,
                controller,
                events,
            );
        }
    }

    fn enter_fallback(
        &mut self,
        processor: AudioRenderProcessor,
        reason: FallbackReason,
        last_device_id: Option<String>,
        now_ms: u64,
        controller: Option<&mut AudioEngineController>,
        events: &mut Vec<HotplugEvent>,
    ) {
        if let Some(ctrl) = controller {
            let _ = ctrl.send_command(EngineCommand::AllNotesOff);
        }
        self.all_notes_off_count = self.all_notes_off_count.saturating_add(1);
        events.push(HotplugEvent::AllNotesOffTriggered);

        self.fallback_runner = Some(NullClockFallbackRunner::start(
            self.fallback_mode,
            processor,
        ));
        self.reconnect_attempt = 0;
        let delay = self.backoff.delay_for_attempt(0);
        self.next_retry_ms = now_ms.saturating_add(delay);
        self.state = SupervisorState::FallbackNullClock {
            reason,
            since_ms: now_ms,
            last_device_id,
        };
        events.push(HotplugEvent::FallbackToNullClock { reason });
    }

    fn try_open_best_device(
        &mut self,
        processor: AudioRenderProcessor,
        is_rebind: bool,
    ) -> Result<OpenedOutputStream, Box<OpenStreamFailure>> {
        let devices = match self.host.list_output_devices() {
            Ok(list) => list,
            Err(err) => return Err(OpenStreamFailure::boxed(err, processor)),
        };
        let target = select_candidate_device(&devices, self.preferred_device_id.as_deref());
        let Some(desc) = target else {
            return Err(OpenStreamFailure::boxed(
                AudioError::NoOutputDevice,
                processor,
            ));
        };

        let old_sr = self.active_sample_rate;
        let require_exact = !self.allow_adaptive_sample_rate;
        let Some(negotiated_sr) = desc.negotiate_sample_rate(old_sr, require_exact) else {
            return Err(OpenStreamFailure::boxed(
                AudioError::UnsupportedStreamConfig(format!(
                    "device '{}' does not support {} Hz",
                    desc.display_name,
                    old_sr.get()
                )),
                processor,
            ));
        };

        if is_rebind {
            self.state = SupervisorState::Rebinding {
                target_device_id: desc.device_id.clone(),
                negotiated_sample_rate: negotiated_sr,
                channels: desc.channels,
            };
        }

        let request = OutputStreamRequest {
            device_id: desc.device_id.clone(),
            preferred_sample_rate: negotiated_sr,
            require_exact_sample_rate: require_exact,
        };
        match self.host.open_output_stream(&request, processor) {
            Ok(stream) => {
                let actual_sr = stream.sample_rate();
                Ok(OpenedOutputStream {
                    stream,
                    old_sample_rate: old_sr,
                    new_sample_rate: actual_sr,
                })
            }
            Err(failure) => Err(failure),
        }
    }
}

fn select_candidate_device<'a>(
    devices: &'a [HotplugOutputDeviceDescriptor],
    preferred_device_id: Option<&str>,
) -> Option<&'a HotplugOutputDeviceDescriptor> {
    if let Some(pref) = preferred_device_id
        && let Some(exact) = devices.iter().find(|d| d.device_id == pref)
    {
        return Some(exact);
    }
    if let Some(default_dev) = devices.iter().find(|d| d.is_default) {
        return Some(default_dev);
    }
    devices.first()
}
