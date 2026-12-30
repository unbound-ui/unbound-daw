use std::path::PathBuf;

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ControlCommandSpec};
use unbound_daw_audio::hardware_prefs::{
    AudioDeviceDescriptor, AudioDeviceDirection, AudioDeviceEnumerator, CalibrationToneMeasurement,
    HardwarePrefsError, HardwarePrefsManager, HardwarePrefsSnapshot, LatencyBreakdown,
    MidiPortStatusEntry, OverloadRiskLevel, RecoveryNotice, SwitchRollbackRecord,
    SystemAudioDeviceEnumerator, TransportStateSnapshot, VirtualAudioDeviceEnumerator,
};

use crate::bridge::BridgeError;

pub const CTL_HARDWARE_PREFS_GET: &str = "daw.hardware_prefs.get";
pub const CTL_HARDWARE_PREFS_REFRESH: &str = "daw.hardware_prefs.refresh";
pub const CTL_HARDWARE_PREFS_SET_OUTPUT: &str = "daw.hardware_prefs.set_output_device";
pub const CTL_HARDWARE_PREFS_SET_INPUT: &str = "daw.hardware_prefs.set_input_device";
pub const CTL_HARDWARE_PREFS_SET_SAMPLE_RATE: &str = "daw.hardware_prefs.set_sample_rate";
pub const CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES: &str = "daw.hardware_prefs.set_buffer_frames";
pub const CTL_HARDWARE_PREFS_SET_MIDI_PORT: &str = "daw.hardware_prefs.set_midi_port_enabled";
pub const CTL_HARDWARE_PREFS_TRIGGER_TONE: &str = "daw.hardware_prefs.trigger_test_tone";
pub const CTL_HARDWARE_PREFS_SAVE: &str = "daw.hardware_prefs.save";
pub const CTL_HARDWARE_PREFS_RESET: &str = "daw.hardware_prefs.reset";

pub fn hardware_prefs_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_GET.to_owned(),
            description: "查询当前硬件音频设备、采样率、缓冲延迟与 MIDI 端口状态快照".to_owned(),
            risk: CommandRisk::ReadOnly,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "now_ms": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_REFRESH.to_owned(),
            description: "重新扫描音频输出/输入设备与 MIDI 输入端口".to_owned(),
            risk: CommandRisk::ReadOnly,
            params_schema: json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SET_OUTPUT.to_owned(),
            description: "热切换音频输出设备，失败时确定性回滚并保持走带状态".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["device_id"],
                "properties": {
                    "device_id": { "type": "string" }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SET_INPUT.to_owned(),
            description: "热切换或清空音频输入设备".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "device_id": { "type": ["string", "null"] }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SET_SAMPLE_RATE.to_owned(),
            description: "切换采样率（44100 / 48000 / 96000 Hz）并重算往返延迟".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["sample_rate_hz"],
                "properties": {
                    "sample_rate_hz": { "type": "integer", "enum": [44100, 48000, 96000] }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES.to_owned(),
            description: "切换音频缓冲帧数（64 / 128 / 256 / 512 / 1024 / 2048）".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["buffer_frames"],
                "properties": {
                    "buffer_frames": { "type": "integer", "enum": [64, 128, 256, 512, 1024, 2048] }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SET_MIDI_PORT.to_owned(),
            description: "启用或禁用指定 MIDI 输入端口".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["port_id", "enabled"],
                "properties": {
                    "port_id": { "type": "string" },
                    "enabled": { "type": "boolean" }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_TRIGGER_TONE.to_owned(),
            description: "触发内置 440 Hz / -12 dBFS 正弦校准测试音并返回实测电平".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "duration_ms": { "type": "integer", "minimum": 40, "maximum": 5000 }
                }
            }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_SAVE.to_owned(),
            description: "原子持久化当前硬件音频与 MIDI 偏好配置".to_owned(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        },
        ControlCommandSpec {
            name: CTL_HARDWARE_PREFS_RESET.to_owned(),
            description: "恢复硬件音频与 MIDI 默认安全配置".to_owned(),
            risk: CommandRisk::Destructive,
            params_schema: json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        },
    ]
}

fn map_prefs_err(err: HardwarePrefsError) -> BridgeError {
    BridgeError::InvalidParam(err.to_string())
}

pub enum ActiveHardwarePrefsBridge {
    System(HardwarePrefsBridge<SystemAudioDeviceEnumerator>),
    Virtual(HardwarePrefsBridge<VirtualAudioDeviceEnumerator>),
}

impl ActiveHardwarePrefsBridge {
    pub fn new_for_mode(
        mode: crate::config::AudioOutputMode,
        config_path: Option<PathBuf>,
    ) -> Result<Self, BridgeError> {
        match mode {
            crate::config::AudioOutputMode::Auto | crate::config::AudioOutputMode::Hardware => {
                match HardwarePrefsBridge::new_system(config_path.clone()) {
                    Ok(bridge) => Ok(Self::System(bridge)),
                    Err(_) => Ok(Self::Virtual(HardwarePrefsBridge::new_virtual(
                        config_path,
                    )?)),
                }
            }
            crate::config::AudioOutputMode::NullManual => Ok(Self::Virtual(
                HardwarePrefsBridge::new_virtual(config_path)?,
            )),
        }
    }

    pub fn snapshot(&self, now_ms: u64) -> HardwarePrefsSnapshot {
        match self {
            Self::System(b) => b.snapshot(now_ms),
            Self::Virtual(b) => b.snapshot(now_ms),
        }
    }

    pub fn execute_control_command(
        &mut self,
        name: &str,
        params: &Value,
        transport: TransportStateSnapshot,
        now_ms: u64,
    ) -> Result<Value, BridgeError> {
        match self {
            Self::System(b) => b.execute_control_command(name, params, transport, now_ms),
            Self::Virtual(b) => b.execute_control_command(name, params, transport, now_ms),
        }
    }
}

pub struct HardwarePrefsBridge<E: AudioDeviceEnumerator = SystemAudioDeviceEnumerator> {
    manager: HardwarePrefsManager<E>,
}

impl HardwarePrefsBridge<SystemAudioDeviceEnumerator> {
    pub fn new_system(config_path: Option<PathBuf>) -> Result<Self, BridgeError> {
        let manager = HardwarePrefsManager::new_system(config_path).map_err(map_prefs_err)?;
        Ok(Self { manager })
    }
}

impl HardwarePrefsBridge<VirtualAudioDeviceEnumerator> {
    pub fn new_virtual(config_path: Option<PathBuf>) -> Result<Self, BridgeError> {
        let manager = HardwarePrefsManager::new_virtual(config_path).map_err(map_prefs_err)?;
        Ok(Self { manager })
    }
}

impl<E: AudioDeviceEnumerator> HardwarePrefsBridge<E> {
    pub fn with_enumerator(
        enumerator: E,
        config_path: Option<PathBuf>,
    ) -> Result<Self, BridgeError> {
        let manager = HardwarePrefsManager::with_enumerator(enumerator, config_path)
            .map_err(map_prefs_err)?;
        Ok(Self { manager })
    }

    pub fn manager(&self) -> &HardwarePrefsManager<E> {
        &self.manager
    }

    pub fn manager_mut(&mut self) -> &mut HardwarePrefsManager<E> {
        &mut self.manager
    }

    pub fn snapshot(&self, now_ms: u64) -> HardwarePrefsSnapshot {
        self.manager.snapshot(now_ms)
    }

    pub fn execute_control_command(
        &mut self,
        name: &str,
        params: &Value,
        transport: TransportStateSnapshot,
        now_ms: u64,
    ) -> Result<Value, BridgeError> {
        match name {
            CTL_HARDWARE_PREFS_GET => {
                let ts = params
                    .get("now_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(now_ms);
                Ok(snapshot_to_json(&self.manager.snapshot(ts)))
            }
            CTL_HARDWARE_PREFS_REFRESH => {
                self.manager.refresh_devices().map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_SET_OUTPUT => {
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 device_id".to_owned()))?;
                self.manager
                    .switch_output_device(device_id, transport)
                    .map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_SET_INPUT => {
                let device_id = match params.get("device_id") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(s)) => Some(s.as_str()),
                    Some(_) => {
                        return Err(BridgeError::InvalidParam(
                            "device_id 必须为字符串或空值".to_owned(),
                        ));
                    }
                };
                self.manager
                    .switch_input_device(device_id, transport)
                    .map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_SET_SAMPLE_RATE => {
                let hz = params
                    .get("sample_rate_hz")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        BridgeError::InvalidParam("缺少有效的 sample_rate_hz".to_owned())
                    })?;
                self.manager.set_sample_rate(hz).map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_SET_BUFFER_FRAMES => {
                let frames = params
                    .get("buffer_frames")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        BridgeError::InvalidParam("缺少有效的 buffer_frames".to_owned())
                    })?;
                self.manager
                    .set_buffer_frames(frames)
                    .map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_SET_MIDI_PORT => {
                let port_id = params
                    .get("port_id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 port_id".to_owned()))?;
                let enabled = params
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 enabled".to_owned()))?;
                self.manager
                    .set_midi_port_enabled(port_id, enabled)
                    .map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            CTL_HARDWARE_PREFS_TRIGGER_TONE => {
                let duration_ms = params
                    .get("duration_ms")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok());
                let measurement = self
                    .manager
                    .trigger_and_measure_calibration_tone(duration_ms);
                Ok(json!({
                    "measurement": measurement_to_json(&measurement),
                    "snapshot": snapshot_to_json(&self.manager.snapshot(now_ms)),
                }))
            }
            CTL_HARDWARE_PREFS_SAVE => {
                self.manager.save().map_err(map_prefs_err)?;
                Ok(json!({
                    "saved": true,
                    "snapshot": snapshot_to_json(&self.manager.snapshot(now_ms)),
                }))
            }
            CTL_HARDWARE_PREFS_RESET => {
                self.manager.reset_to_defaults().map_err(map_prefs_err)?;
                Ok(snapshot_to_json(&self.manager.snapshot(now_ms)))
            }
            other => Err(BridgeError::InvalidParam(format!(
                "未知硬件偏好控制指令：{other}"
            ))),
        }
    }
}

fn device_to_json(desc: &AudioDeviceDescriptor) -> Value {
    json!({
        "device_id": desc.device_id,
        "name": desc.name,
        "direction": match desc.direction {
            AudioDeviceDirection::Output => "output",
            AudioDeviceDirection::Input => "input",
        },
        "backend_kind": desc.backend_kind.as_str(),
        "is_default": desc.is_default,
        "channels": desc.channels,
        "supported_sample_rates": desc.supported_sample_rates,
        "extra_latency_frames": desc.extra_latency_frames,
    })
}

fn latency_to_json(latency: &LatencyBreakdown) -> Value {
    json!({
        "sample_rate_hz": latency.sample_rate_hz,
        "buffer_frames": latency.buffer_frames,
        "input_ms": latency.input_ms,
        "output_ms": latency.output_ms,
        "round_trip_ms": latency.round_trip_ms,
        "callback_budget_ms": latency.callback_budget_ms,
        "overload_risk": match latency.overload_risk {
            OverloadRiskLevel::Low => "low",
            OverloadRiskLevel::Elevated => "elevated",
            OverloadRiskLevel::High => "high",
        },
        "suggested_min_buffer_frames": latency.suggested_min_buffer_frames,
        "overload_hint": latency.overload_hint,
    })
}

fn midi_port_to_json(entry: &MidiPortStatusEntry) -> Value {
    json!({
        "port_id": entry.port_id,
        "name": entry.name,
        "is_virtual": entry.is_virtual,
        "connected": entry.connected,
        "enabled": entry.enabled,
        "active_recently": entry.active_recently,
        "last_activity_ms": entry.last_activity_ms,
        "message_count": entry.message_count,
    })
}

fn measurement_to_json(m: &CalibrationToneMeasurement) -> Value {
    json!({
        "peak_linear": m.peak_linear,
        "rms_linear": m.rms_linear,
        "peak_dbfs": m.peak_dbfs,
        "estimated_freq_hz": m.estimated_freq_hz,
        "non_silent": m.non_silent,
        "rendered_frames": m.rendered_frames,
    })
}

fn rollback_to_json(r: &SwitchRollbackRecord) -> Value {
    json!({
        "direction": match r.direction {
            AudioDeviceDirection::Output => "output",
            AudioDeviceDirection::Input => "input",
        },
        "attempted_device_id": r.attempted_device_id,
        "restored_device_id": r.restored_device_id,
        "reason": r.reason,
        "transport_preserved": {
            "playing": r.transport_preserved.playing,
            "loop_enabled": r.transport_preserved.loop_enabled,
            "playhead_frame": r.transport_preserved.playhead_frame,
        },
    })
}

fn recovery_to_json(r: &RecoveryNotice) -> Value {
    match r {
        RecoveryNotice::MissingCreatedDefault => json!({ "kind": "missing_created_default" }),
        RecoveryNotice::CorruptedResetToDefault { reason } => {
            json!({ "kind": "corrupted_reset_to_default", "reason": reason })
        }
        RecoveryNotice::InvalidValuesResetToDefault { reason } => {
            json!({ "kind": "invalid_values_reset_to_default", "reason": reason })
        }
    }
}

pub fn snapshot_to_json(snap: &HardwarePrefsSnapshot) -> Value {
    json!({
        "schema_version": snap.config.schema_version,
        "audio": {
            "backend_kind": snap.config.audio.backend_kind.as_str(),
            "output_device_id": snap.config.audio.output_device_id,
            "input_device_id": snap.config.audio.input_device_id,
            "sample_rate_hz": snap.config.audio.sample_rate.as_hz(),
            "buffer_frames": snap.config.audio.buffer_frames.as_frames(),
        },
        "inventory": {
            "outputs": snap.inventory.outputs.iter().map(device_to_json).collect::<Vec<_>>(),
            "inputs": snap.inventory.inputs.iter().map(device_to_json).collect::<Vec<_>>(),
        },
        "latency": latency_to_json(&snap.latency),
        "midi_ports": snap.midi_ports.iter().map(midi_port_to_json).collect::<Vec<_>>(),
        "test_tone": {
            "active": snap.test_tone_active,
            "last_peak_linear": snap.test_tone_last_peak_linear,
            "last_measurement": snap.last_measurement.as_ref().map(measurement_to_json),
        },
        "last_rollback": snap.last_rollback.as_ref().map(rollback_to_json),
        "startup_recovery": snap.startup_recovery.as_ref().map(recovery_to_json),
        "transport": {
            "playing": snap.transport.playing,
            "loop_enabled": snap.transport.loop_enabled,
            "playhead_frame": snap.transport.playhead_frame,
        },
    })
}
