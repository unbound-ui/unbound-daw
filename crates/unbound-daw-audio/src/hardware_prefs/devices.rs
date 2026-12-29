use std::collections::{BTreeMap, BTreeSet};

use crate::hardware_prefs::config::{
    AudioBackendDriverKind, DEFAULT_VIRTUAL_INPUT_DEVICE_ID, DEFAULT_VIRTUAL_INPUT_DEVICE_NAME,
    DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID, DEFAULT_VIRTUAL_OUTPUT_DEVICE_NAME, HardwareBufferFrames,
    HardwarePrefsError, HardwareSampleRate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioDeviceDirection {
    Output,
    Input,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceDescriptor {
    pub device_id: String,
    pub name: String,
    pub direction: AudioDeviceDirection,
    pub backend_kind: AudioBackendDriverKind,
    pub is_default: bool,
    pub channels: u16,
    pub supported_sample_rates: Vec<u32>,
    pub extra_latency_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioDeviceInventory {
    pub outputs: Vec<AudioDeviceDescriptor>,
    pub inputs: Vec<AudioDeviceDescriptor>,
}

impl AudioDeviceInventory {
    pub fn find_output(&self, device_id: &str) -> Option<&AudioDeviceDescriptor> {
        self.outputs.iter().find(|d| d.device_id == device_id)
    }

    pub fn find_input(&self, device_id: &str) -> Option<&AudioDeviceDescriptor> {
        self.inputs.iter().find(|d| d.device_id == device_id)
    }

    pub fn default_output(&self) -> Option<&AudioDeviceDescriptor> {
        self.outputs
            .iter()
            .find(|d| d.is_default)
            .or_else(|| self.outputs.first())
    }

    pub fn default_input(&self) -> Option<&AudioDeviceDescriptor> {
        self.inputs
            .iter()
            .find(|d| d.is_default)
            .or_else(|| self.inputs.first())
    }
}

pub trait AudioDeviceEnumerator: Send {
    fn enumerate(&self) -> Result<AudioDeviceInventory, HardwarePrefsError>;

    fn validate_switch(
        &self,
        direction: AudioDeviceDirection,
        device_id: &str,
        sample_rate: HardwareSampleRate,
        buffer_frames: HardwareBufferFrames,
    ) -> Result<(), HardwarePrefsError>;
}

pub fn default_virtual_output_descriptor(is_default: bool) -> AudioDeviceDescriptor {
    AudioDeviceDescriptor {
        device_id: DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID.to_owned(),
        name: DEFAULT_VIRTUAL_OUTPUT_DEVICE_NAME.to_owned(),
        direction: AudioDeviceDirection::Output,
        backend_kind: AudioBackendDriverKind::VirtualLoopback,
        is_default,
        channels: 2,
        supported_sample_rates: vec![44_100, 48_000, 96_000],
        extra_latency_frames: 32,
    }
}

pub fn default_virtual_input_descriptor(is_default: bool) -> AudioDeviceDescriptor {
    AudioDeviceDescriptor {
        device_id: DEFAULT_VIRTUAL_INPUT_DEVICE_ID.to_owned(),
        name: DEFAULT_VIRTUAL_INPUT_DEVICE_NAME.to_owned(),
        direction: AudioDeviceDirection::Input,
        backend_kind: AudioBackendDriverKind::VirtualLoopback,
        is_default,
        channels: 2,
        supported_sample_rates: vec![44_100, 48_000, 96_000],
        extra_latency_frames: 32,
    }
}

#[derive(Debug, Clone)]
pub struct VirtualAudioDeviceEnumerator {
    inventory: AudioDeviceInventory,
    failing_devices: BTreeMap<String, String>,
    rejected_rates: BTreeSet<(String, u32)>,
}

impl Default for VirtualAudioDeviceEnumerator {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualAudioDeviceEnumerator {
    pub fn new() -> Self {
        Self {
            inventory: AudioDeviceInventory {
                outputs: vec![
                    default_virtual_output_descriptor(true),
                    AudioDeviceDescriptor {
                        device_id: "virtual:studio-monitor-1".to_owned(),
                        name: "虚拟监听声卡主输出".to_owned(),
                        direction: AudioDeviceDirection::Output,
                        backend_kind: AudioBackendDriverKind::VirtualLoopback,
                        is_default: false,
                        channels: 2,
                        supported_sample_rates: vec![44_100, 48_000, 96_000],
                        extra_latency_frames: 16,
                    },
                ],
                inputs: vec![
                    default_virtual_input_descriptor(true),
                    AudioDeviceDescriptor {
                        device_id: "virtual:mic-preamp-1".to_owned(),
                        name: "虚拟录音接口通道 1-2".to_owned(),
                        direction: AudioDeviceDirection::Input,
                        backend_kind: AudioBackendDriverKind::VirtualLoopback,
                        is_default: false,
                        channels: 2,
                        supported_sample_rates: vec![44_100, 48_000, 96_000],
                        extra_latency_frames: 16,
                    },
                ],
            },
            failing_devices: BTreeMap::new(),
            rejected_rates: BTreeSet::new(),
        }
    }

    pub fn add_device(&mut self, device: AudioDeviceDescriptor) {
        match device.direction {
            AudioDeviceDirection::Output => {
                self.inventory
                    .outputs
                    .retain(|d| d.device_id != device.device_id);
                self.inventory.outputs.push(device);
            }
            AudioDeviceDirection::Input => {
                self.inventory
                    .inputs
                    .retain(|d| d.device_id != device.device_id);
                self.inventory.inputs.push(device);
            }
        }
    }

    pub fn inject_switch_failure(&mut self, device_id: &str, reason: &str) {
        self.failing_devices
            .insert(device_id.to_owned(), reason.to_owned());
    }

    pub fn clear_switch_failure(&mut self, device_id: &str) {
        self.failing_devices.remove(device_id);
    }

    pub fn inject_rate_rejection(&mut self, device_id: &str, sample_rate_hz: u32) {
        self.rejected_rates
            .insert((device_id.to_owned(), sample_rate_hz));
    }
}

impl AudioDeviceEnumerator for VirtualAudioDeviceEnumerator {
    fn enumerate(&self) -> Result<AudioDeviceInventory, HardwarePrefsError> {
        Ok(self.inventory.clone())
    }

    fn validate_switch(
        &self,
        direction: AudioDeviceDirection,
        device_id: &str,
        sample_rate: HardwareSampleRate,
        _buffer_frames: HardwareBufferFrames,
    ) -> Result<(), HardwarePrefsError> {
        let found = match direction {
            AudioDeviceDirection::Output => self.inventory.find_output(device_id),
            AudioDeviceDirection::Input => self.inventory.find_input(device_id),
        };
        let Some(desc) = found else {
            return Err(HardwarePrefsError::DeviceNotFound(device_id.to_owned()));
        };
        if let Some(reason) = self.failing_devices.get(device_id) {
            return Err(HardwarePrefsError::InvalidConfig(reason.clone()));
        }
        let hz = sample_rate.as_hz();
        if self.rejected_rates.contains(&(device_id.to_owned(), hz))
            || (!desc.supported_sample_rates.is_empty()
                && !desc.supported_sample_rates.contains(&hz))
        {
            return Err(HardwarePrefsError::UnsupportedSampleRate(hz));
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemAudioDeviceEnumerator;

impl SystemAudioDeviceEnumerator {
    pub fn new() -> Self {
        Self
    }

    #[cfg(feature = "cpal-backend")]
    fn enumerate_cpal_devices() -> (Vec<AudioDeviceDescriptor>, Vec<AudioDeviceDescriptor>) {
        use cpal::traits::{DeviceTrait, HostTrait};

        let host = cpal::default_host();
        let default_out_name = host
            .default_output_device()
            .and_then(|d| {
                d.description()
                    .ok()
                    .map(|desc| desc.name().trim().to_owned())
            })
            .filter(|n| !n.is_empty());
        let default_in_name = host
            .default_input_device()
            .and_then(|d| {
                d.description()
                    .ok()
                    .map(|desc| desc.name().trim().to_owned())
            })
            .filter(|n| !n.is_empty());

        let mut outputs = Vec::new();
        if let Ok(devices) = host.output_devices() {
            for (idx, dev) in devices.enumerate() {
                let name = dev
                    .description()
                    .ok()
                    .map(|desc| desc.name().trim().to_owned())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("系统音频输出设备 {}", idx + 1));
                let channels = dev
                    .default_output_config()
                    .map(|c| c.channels())
                    .unwrap_or(2);
                let mut rates = Vec::new();
                if let Ok(ranges) = dev.supported_output_configs() {
                    for range in ranges {
                        for rate in HardwareSampleRate::ALL {
                            let hz = rate.as_hz();
                            if range.min_sample_rate() <= hz
                                && hz <= range.max_sample_rate()
                                && !rates.contains(&hz)
                            {
                                rates.push(hz);
                            }
                        }
                    }
                }
                if rates.is_empty() {
                    rates = vec![44_100, 48_000];
                }
                rates.sort_unstable();
                let is_default = default_out_name.as_deref() == Some(name.as_str());
                outputs.push(AudioDeviceDescriptor {
                    device_id: format!("cpal:out:{idx}:{name}"),
                    name,
                    direction: AudioDeviceDirection::Output,
                    backend_kind: AudioBackendDriverKind::CpalHardware,
                    is_default,
                    channels,
                    supported_sample_rates: rates,
                    extra_latency_frames: 64,
                });
            }
        }

        let mut inputs = Vec::new();
        if let Ok(devices) = host.input_devices() {
            for (idx, dev) in devices.enumerate() {
                let name = dev
                    .description()
                    .ok()
                    .map(|desc| desc.name().trim().to_owned())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("系统音频输入设备 {}", idx + 1));
                let channels = dev
                    .default_input_config()
                    .map(|c| c.channels())
                    .unwrap_or(2);
                let mut rates = Vec::new();
                if let Ok(ranges) = dev.supported_input_configs() {
                    for range in ranges {
                        for rate in HardwareSampleRate::ALL {
                            let hz = rate.as_hz();
                            if range.min_sample_rate() <= hz
                                && hz <= range.max_sample_rate()
                                && !rates.contains(&hz)
                            {
                                rates.push(hz);
                            }
                        }
                    }
                }
                if rates.is_empty() {
                    rates = vec![44_100, 48_000];
                }
                rates.sort_unstable();
                let is_default = default_in_name.as_deref() == Some(name.as_str());
                inputs.push(AudioDeviceDescriptor {
                    device_id: format!("cpal:in:{idx}:{name}"),
                    name,
                    direction: AudioDeviceDirection::Input,
                    backend_kind: AudioBackendDriverKind::CpalHardware,
                    is_default,
                    channels,
                    supported_sample_rates: rates,
                    extra_latency_frames: 64,
                });
            }
        }

        (outputs, inputs)
    }

    #[cfg(not(feature = "cpal-backend"))]
    fn enumerate_cpal_devices() -> (Vec<AudioDeviceDescriptor>, Vec<AudioDeviceDescriptor>) {
        (Vec::new(), Vec::new())
    }
}

impl AudioDeviceEnumerator for SystemAudioDeviceEnumerator {
    fn enumerate(&self) -> Result<AudioDeviceInventory, HardwarePrefsError> {
        let (mut outputs, mut inputs) = Self::enumerate_cpal_devices();
        let has_hw_out = !outputs.is_empty();
        let has_hw_in = !inputs.is_empty();
        outputs.push(default_virtual_output_descriptor(!has_hw_out));
        inputs.push(default_virtual_input_descriptor(!has_hw_in));
        Ok(AudioDeviceInventory { outputs, inputs })
    }

    fn validate_switch(
        &self,
        direction: AudioDeviceDirection,
        device_id: &str,
        sample_rate: HardwareSampleRate,
        _buffer_frames: HardwareBufferFrames,
    ) -> Result<(), HardwarePrefsError> {
        let inventory = self.enumerate()?;
        let found = match direction {
            AudioDeviceDirection::Output => inventory.find_output(device_id),
            AudioDeviceDirection::Input => inventory.find_input(device_id),
        };
        let Some(desc) = found else {
            return Err(HardwarePrefsError::DeviceNotFound(device_id.to_owned()));
        };
        let hz = sample_rate.as_hz();
        if !desc.supported_sample_rates.is_empty() && !desc.supported_sample_rates.contains(&hz) {
            return Err(HardwarePrefsError::UnsupportedSampleRate(hz));
        }
        Ok(())
    }
}
