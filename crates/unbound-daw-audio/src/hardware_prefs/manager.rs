use std::path::{Path, PathBuf};

use crate::hardware_prefs::config::{
    HardwareBufferFrames, HardwarePrefsConfig, HardwarePrefsError, HardwareSampleRate,
    TransportStateSnapshot,
};
use crate::hardware_prefs::devices::{
    AudioDeviceDescriptor, AudioDeviceDirection, AudioDeviceEnumerator, AudioDeviceInventory,
    SystemAudioDeviceEnumerator, VirtualAudioDeviceEnumerator,
};
use crate::hardware_prefs::latency::{LatencyBreakdown, compute_latency_breakdown};
use crate::hardware_prefs::midi::{MidiPortRegistry, MidiPortStatusEntry};
use crate::hardware_prefs::persistence::{
    RecoveryNotice, load_prefs_or_recover, save_prefs_atomic,
};
use crate::hardware_prefs::test_tone::{
    CALIBRATION_TONE_DEFAULT_DURATION_MS, CalibrationToneGenerator, CalibrationToneMeasurement,
    measure_calibration_tone,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRollbackRecord {
    pub direction: AudioDeviceDirection,
    pub attempted_device_id: String,
    pub restored_device_id: String,
    pub reason: String,
    pub transport_preserved: TransportStateSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwarePrefsSnapshot {
    pub config: HardwarePrefsConfig,
    pub inventory: AudioDeviceInventory,
    pub latency: LatencyBreakdown,
    pub midi_ports: Vec<MidiPortStatusEntry>,
    pub test_tone_active: bool,
    pub test_tone_last_peak_linear: f32,
    pub last_measurement: Option<CalibrationToneMeasurement>,
    pub last_rollback: Option<SwitchRollbackRecord>,
    pub startup_recovery: Option<RecoveryNotice>,
    pub transport: TransportStateSnapshot,
}

pub struct HardwarePrefsManager<E: AudioDeviceEnumerator> {
    enumerator: E,
    config_path: Option<PathBuf>,
    config: HardwarePrefsConfig,
    last_working_output_id: String,
    last_working_input_id: Option<String>,
    inventory: AudioDeviceInventory,
    midi_registry: MidiPortRegistry,
    tone_generator: CalibrationToneGenerator,
    last_measurement: Option<CalibrationToneMeasurement>,
    last_rollback: Option<SwitchRollbackRecord>,
    startup_recovery: Option<RecoveryNotice>,
    transport: TransportStateSnapshot,
}

impl HardwarePrefsManager<SystemAudioDeviceEnumerator> {
    pub fn new_system(config_path: Option<PathBuf>) -> Result<Self, HardwarePrefsError> {
        Self::with_enumerator(SystemAudioDeviceEnumerator::new(), config_path)
    }
}

impl HardwarePrefsManager<VirtualAudioDeviceEnumerator> {
    pub fn new_virtual(config_path: Option<PathBuf>) -> Result<Self, HardwarePrefsError> {
        Self::with_enumerator(VirtualAudioDeviceEnumerator::new(), config_path)
    }
}

impl<E: AudioDeviceEnumerator> HardwarePrefsManager<E> {
    pub fn with_enumerator(
        enumerator: E,
        config_path: Option<PathBuf>,
    ) -> Result<Self, HardwarePrefsError> {
        let (mut config, startup_recovery) = match config_path.as_deref() {
            Some(path) => {
                let loaded = load_prefs_or_recover(path);
                (loaded.config, loaded.recovery)
            }
            None => (HardwarePrefsConfig::default(), None),
        };

        let inventory = enumerator.enumerate()?;
        if inventory
            .find_output(&config.audio.output_device_id)
            .is_none()
            && let Some(default_out) = inventory.default_output()
        {
            config.audio.output_device_id = default_out.device_id.clone();
            config.audio.backend_kind = default_out.backend_kind;
        }
        if let Some(ref current_in) = config.audio.input_device_id
            && inventory.find_input(current_in).is_none()
        {
            config.audio.input_device_id = inventory.default_input().map(|d| d.device_id.clone());
        }

        let mut midi_registry = MidiPortRegistry::new();
        midi_registry.refresh_system_hardware_ports();
        midi_registry.apply_enabled_port_ids(&config.midi.enabled_port_ids);

        let last_working_output_id = config.audio.output_device_id.clone();
        let last_working_input_id = config.audio.input_device_id.clone();
        let tone_generator = CalibrationToneGenerator::new(config.audio.sample_rate.as_hz());

        Ok(Self {
            enumerator,
            config_path,
            config,
            last_working_output_id,
            last_working_input_id,
            inventory,
            midi_registry,
            tone_generator,
            last_measurement: None,
            last_rollback: None,
            startup_recovery,
            transport: TransportStateSnapshot::default(),
        })
    }

    pub fn enumerator(&self) -> &E {
        &self.enumerator
    }

    pub fn enumerator_mut(&mut self) -> &mut E {
        &mut self.enumerator
    }

    pub fn midi_registry(&self) -> &MidiPortRegistry {
        &self.midi_registry
    }

    pub fn midi_registry_mut(&mut self) -> &mut MidiPortRegistry {
        &mut self.midi_registry
    }

    pub fn config(&self) -> &HardwarePrefsConfig {
        &self.config
    }

    pub fn set_transport_state(&mut self, transport: TransportStateSnapshot) {
        self.transport = transport;
    }

    pub fn transport_state(&self) -> TransportStateSnapshot {
        self.transport
    }

    pub fn refresh_devices(&mut self) -> Result<&AudioDeviceInventory, HardwarePrefsError> {
        self.inventory = self.enumerator.enumerate()?;
        self.midi_registry.refresh_system_hardware_ports();
        Ok(&self.inventory)
    }

    pub fn switch_output_device(
        &mut self,
        device_id: &str,
        transport: TransportStateSnapshot,
    ) -> Result<&AudioDeviceDescriptor, HardwarePrefsError> {
        self.transport = transport;
        let previous = self.last_working_output_id.clone();

        if let Err(err) = self.enumerator.validate_switch(
            AudioDeviceDirection::Output,
            device_id,
            self.config.audio.sample_rate,
            self.config.audio.buffer_frames,
        ) {
            self.config.audio.output_device_id = previous.clone();
            let reason = err.to_string();
            self.last_rollback = Some(SwitchRollbackRecord {
                direction: AudioDeviceDirection::Output,
                attempted_device_id: device_id.to_owned(),
                restored_device_id: previous.clone(),
                reason: reason.clone(),
                transport_preserved: transport,
            });
            return Err(HardwarePrefsError::DeviceSwitchRolledBack {
                attempted_device_id: device_id.to_owned(),
                restored_device_id: previous,
                reason,
            });
        }

        let desc = self
            .inventory
            .find_output(device_id)
            .cloned()
            .ok_or_else(|| HardwarePrefsError::DeviceNotFound(device_id.to_owned()))?;
        self.config.audio.output_device_id = desc.device_id.clone();
        self.config.audio.backend_kind = desc.backend_kind;
        self.last_working_output_id = desc.device_id;
        self.last_rollback = None;

        self.inventory
            .find_output(&self.config.audio.output_device_id)
            .ok_or_else(|| HardwarePrefsError::DeviceNotFound(device_id.to_owned()))
    }

    pub fn switch_input_device(
        &mut self,
        device_id: Option<&str>,
        transport: TransportStateSnapshot,
    ) -> Result<Option<&AudioDeviceDescriptor>, HardwarePrefsError> {
        self.transport = transport;
        let Some(target_id) = device_id else {
            self.config.audio.input_device_id = None;
            self.last_working_input_id = None;
            self.last_rollback = None;
            return Ok(None);
        };

        let previous = self.last_working_input_id.clone();
        if let Err(err) = self.enumerator.validate_switch(
            AudioDeviceDirection::Input,
            target_id,
            self.config.audio.sample_rate,
            self.config.audio.buffer_frames,
        ) {
            self.config.audio.input_device_id = previous.clone();
            let restored = previous.unwrap_or_else(|| "none".to_owned());
            let reason = err.to_string();
            self.last_rollback = Some(SwitchRollbackRecord {
                direction: AudioDeviceDirection::Input,
                attempted_device_id: target_id.to_owned(),
                restored_device_id: restored.clone(),
                reason: reason.clone(),
                transport_preserved: transport,
            });
            return Err(HardwarePrefsError::DeviceSwitchRolledBack {
                attempted_device_id: target_id.to_owned(),
                restored_device_id: restored,
                reason,
            });
        }

        self.config.audio.input_device_id = Some(target_id.to_owned());
        self.last_working_input_id = Some(target_id.to_owned());
        self.last_rollback = None;
        Ok(self.inventory.find_input(target_id))
    }

    pub fn set_sample_rate(
        &mut self,
        sample_rate_hz: u32,
    ) -> Result<LatencyBreakdown, HardwarePrefsError> {
        let rate = HardwareSampleRate::from_hz(sample_rate_hz)?;
        let out_id = self.config.audio.output_device_id.clone();
        self.enumerator.validate_switch(
            AudioDeviceDirection::Output,
            &out_id,
            rate,
            self.config.audio.buffer_frames,
        )?;
        self.config.audio.sample_rate = rate;
        Ok(self.latency_breakdown())
    }

    pub fn set_buffer_frames(
        &mut self,
        buffer_frames: u32,
    ) -> Result<LatencyBreakdown, HardwarePrefsError> {
        let frames = HardwareBufferFrames::from_frames(buffer_frames)?;
        let out_id = self.config.audio.output_device_id.clone();
        self.enumerator.validate_switch(
            AudioDeviceDirection::Output,
            &out_id,
            self.config.audio.sample_rate,
            frames,
        )?;
        self.config.audio.buffer_frames = frames;
        Ok(self.latency_breakdown())
    }

    pub fn latency_breakdown(&self) -> LatencyBreakdown {
        let out_extra = self
            .inventory
            .find_output(&self.config.audio.output_device_id)
            .map_or(32, |d| d.extra_latency_frames);
        let in_extra = self
            .config
            .audio
            .input_device_id
            .as_deref()
            .and_then(|id| self.inventory.find_input(id))
            .map_or(32, |d| d.extra_latency_frames);
        compute_latency_breakdown(
            self.config.audio.sample_rate,
            self.config.audio.buffer_frames,
            in_extra,
            out_extra,
        )
    }

    pub fn set_midi_port_enabled(
        &mut self,
        port_id: &str,
        enabled: bool,
    ) -> Result<bool, HardwarePrefsError> {
        let state = self.midi_registry.set_port_enabled(port_id, enabled)?;
        self.config.midi.enabled_port_ids = self.midi_registry.enabled_port_ids();
        Ok(state)
    }

    pub fn record_midi_activity(
        &mut self,
        port_id: &str,
        now_ms: u64,
    ) -> Result<bool, HardwarePrefsError> {
        self.midi_registry.record_activity(port_id, now_ms)
    }

    pub fn trigger_calibration_tone(&mut self, duration_ms: Option<u32>) {
        let dur = duration_ms.unwrap_or(CALIBRATION_TONE_DEFAULT_DURATION_MS);
        self.tone_generator
            .trigger(self.config.audio.sample_rate.as_hz(), dur);
    }

    pub fn trigger_and_measure_calibration_tone(
        &mut self,
        duration_ms: Option<u32>,
    ) -> CalibrationToneMeasurement {
        let dur = duration_ms.unwrap_or(CALIBRATION_TONE_DEFAULT_DURATION_MS);
        let sr = self.config.audio.sample_rate.as_hz();
        self.tone_generator.trigger(sr, dur);
        let frames =
            ((usize::try_from(sr).unwrap_or(48_000) * usize::try_from(dur).unwrap_or(450)) / 1_000)
                .max(64);
        let mut left = vec![0.0_f32; frames];
        let mut right = vec![0.0_f32; frames];
        self.tone_generator
            .render_stereo_block(&mut left, &mut right);
        let measurement = measure_calibration_tone(&left, sr);
        self.last_measurement = Some(measurement);
        measurement
    }

    pub fn render_calibration_tone_block(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        self.tone_generator.render_stereo_block(left, right)
    }

    pub fn save(&self) -> Result<(), HardwarePrefsError> {
        let path = self.config_path.as_deref().ok_or_else(|| {
            HardwarePrefsError::PersistenceFailed("no config path configured".to_owned())
        })?;
        save_prefs_atomic(path, &self.config)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), HardwarePrefsError> {
        save_prefs_atomic(path, &self.config)
    }

    pub fn reset_to_defaults(&mut self) -> Result<(), HardwarePrefsError> {
        let mut defaults = HardwarePrefsConfig::default();
        if let Some(default_out) = self.inventory.default_output() {
            defaults.audio.output_device_id = default_out.device_id.clone();
            defaults.audio.backend_kind = default_out.backend_kind;
        }
        defaults.audio.input_device_id =
            self.inventory.default_input().map(|d| d.device_id.clone());
        self.config = defaults;
        self.last_working_output_id = self.config.audio.output_device_id.clone();
        self.last_working_input_id = self.config.audio.input_device_id.clone();
        self.midi_registry
            .apply_enabled_port_ids(&self.config.midi.enabled_port_ids);
        self.last_rollback = None;
        Ok(())
    }

    pub fn snapshot(&self, now_ms: u64) -> HardwarePrefsSnapshot {
        HardwarePrefsSnapshot {
            config: self.config.clone(),
            inventory: self.inventory.clone(),
            latency: self.latency_breakdown(),
            midi_ports: self.midi_registry.entries(now_ms),
            test_tone_active: self.tone_generator.is_active(),
            test_tone_last_peak_linear: self.tone_generator.last_peak_linear(),
            last_measurement: self.last_measurement,
            last_rollback: self.last_rollback.clone(),
            startup_recovery: self.startup_recovery.clone(),
            transport: self.transport,
        }
    }
}
