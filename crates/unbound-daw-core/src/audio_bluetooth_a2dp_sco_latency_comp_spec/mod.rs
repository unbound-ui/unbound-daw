use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothAudioCodec {
    Sbc,
    Aac,
    AptxLowLatency,
    Ldac,
    LeAudioLc3,
    ScoCvsd,
    ScoMsbc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothTransportProfile {
    A2dpHighQuality,
    LeAudioUnicast,
    HfpScoVoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationSource {
    AvdtpDelayReport,
    CodecModelFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndpointTransport {
    WiredOrUsb,
    BuiltInHardware,
    BluetoothA2dp,
    BluetoothLeAudio,
    BluetoothHfpSco,
    VirtualLoopback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScoFallbackPolicy {
    AutoSwitchToWiredOrBuiltIn,
    BlockRecordingWithAlert,
    AllowScoWithDegradedWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputSwitchAction {
    KeepCurrentInput,
    SwitchInputEndpoint,
    BlockRecordingArm,
    AllowDegradedSco,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    AvdtpFallbackToCodecModel,
    AvdtpReportOutOfRange,
    AvdtpSlewRateClamped,
    HighMonitoringLatencyWarning,
    ScoProfileDropPrevented,
    ScoProfileDropDetected,
    ScoFallbackNoAlternativeInput,
    LoopbackMonitoringMuted,
    DegradedScoRecordingActive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BluetoothLatencyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
        detail_zh: String,
    },
    InvalidParameter {
        field_name: &'static str,
        detail_zh: String,
    },
    EmptyDeviceId {
        detail_zh: String,
    },
    EndpointNotFound {
        endpoint_id: String,
        detail_zh: String,
    },
    InvalidEndpointRole {
        endpoint_id: String,
        detail_zh: String,
    },
}

impl fmt::Display for BluetoothLatencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate {
                sample_rate_hz,
                detail_zh,
            } => write!(f, "采样率无效（{} Hz）：{}", sample_rate_hz, detail_zh),
            Self::InvalidParameter {
                field_name,
                detail_zh,
            } => write!(f, "参数 {} 无效：{}", field_name, detail_zh),
            Self::EmptyDeviceId { detail_zh } => write!(f, "设备标识无效：{}", detail_zh),
            Self::EndpointNotFound {
                endpoint_id,
                detail_zh,
            } => write!(f, "未找到音频端点 {}：{}", endpoint_id, detail_zh),
            Self::InvalidEndpointRole {
                endpoint_id,
                detail_zh,
            } => write!(f, "音频端点 {} 角色不匹配：{}", endpoint_id, detail_zh),
        }
    }
}

impl std::error::Error for BluetoothLatencyError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CodecLatencyProfile {
    pub codec: BluetoothAudioCodec,
    pub profile: BluetoothTransportProfile,
    pub nominal_sample_rate_hz: u32,
    pub channel_count: u8,
    pub encode_delay_ms: f64,
    pub air_transport_delay_ms: f64,
    pub decode_and_jitter_delay_ms: f64,
    pub min_typical_ms: f64,
    pub max_typical_ms: f64,
}

impl CodecLatencyProfile {
    pub fn default_profile_for(codec: BluetoothAudioCodec) -> Self {
        match codec {
            BluetoothAudioCodec::Sbc => Self {
                codec,
                profile: BluetoothTransportProfile::A2dpHighQuality,
                nominal_sample_rate_hz: 48_000,
                channel_count: 2,
                encode_delay_ms: 28.0,
                air_transport_delay_ms: 62.0,
                decode_and_jitter_delay_ms: 90.0,
                min_typical_ms: 140.0,
                max_typical_ms: 240.0,
            },
            BluetoothAudioCodec::Aac => Self {
                codec,
                profile: BluetoothTransportProfile::A2dpHighQuality,
                nominal_sample_rate_hz: 48_000,
                channel_count: 2,
                encode_delay_ms: 35.0,
                air_transport_delay_ms: 55.0,
                decode_and_jitter_delay_ms: 75.0,
                min_typical_ms: 125.0,
                max_typical_ms: 220.0,
            },
            BluetoothAudioCodec::AptxLowLatency => Self {
                codec,
                profile: BluetoothTransportProfile::A2dpHighQuality,
                nominal_sample_rate_hz: 48_000,
                channel_count: 2,
                encode_delay_ms: 8.0,
                air_transport_delay_ms: 16.0,
                decode_and_jitter_delay_ms: 14.0,
                min_typical_ms: 30.0,
                max_typical_ms: 48.0,
            },
            BluetoothAudioCodec::Ldac => Self {
                codec,
                profile: BluetoothTransportProfile::A2dpHighQuality,
                nominal_sample_rate_hz: 48_000,
                channel_count: 2,
                encode_delay_ms: 32.0,
                air_transport_delay_ms: 68.0,
                decode_and_jitter_delay_ms: 95.0,
                min_typical_ms: 155.0,
                max_typical_ms: 260.0,
            },
            BluetoothAudioCodec::LeAudioLc3 => Self {
                codec,
                profile: BluetoothTransportProfile::LeAudioUnicast,
                nominal_sample_rate_hz: 48_000,
                channel_count: 2,
                encode_delay_ms: 7.5,
                air_transport_delay_ms: 10.5,
                decode_and_jitter_delay_ms: 10.0,
                min_typical_ms: 18.0,
                max_typical_ms: 40.0,
            },
            BluetoothAudioCodec::ScoCvsd => Self {
                codec,
                profile: BluetoothTransportProfile::HfpScoVoice,
                nominal_sample_rate_hz: 8_000,
                channel_count: 1,
                encode_delay_ms: 7.5,
                air_transport_delay_ms: 12.5,
                decode_and_jitter_delay_ms: 10.0,
                min_typical_ms: 20.0,
                max_typical_ms: 45.0,
            },
            BluetoothAudioCodec::ScoMsbc => Self {
                codec,
                profile: BluetoothTransportProfile::HfpScoVoice,
                nominal_sample_rate_hz: 16_000,
                channel_count: 1,
                encode_delay_ms: 8.5,
                air_transport_delay_ms: 13.5,
                decode_and_jitter_delay_ms: 12.0,
                min_typical_ms: 22.0,
                max_typical_ms: 48.0,
            },
        }
    }

    pub fn total_nominal_ms(&self) -> f64 {
        self.encode_delay_ms + self.air_transport_delay_ms + self.decode_and_jitter_delay_ms
    }

    pub fn total_nominal_samples(
        &self,
        host_sample_rate_hz: u32,
    ) -> Result<u64, BluetoothLatencyError> {
        validate_sample_rate(host_sample_rate_hz)?;
        Ok(ms_to_samples_unsigned(
            self.total_nominal_ms(),
            host_sample_rate_hz,
        ))
    }

    pub fn is_low_latency_monitoring_safe(&self, threshold_ms: f64) -> bool {
        threshold_ms.is_finite()
            && threshold_ms >= 0.0
            && self.total_nominal_ms() <= threshold_ms
            && self.profile != BluetoothTransportProfile::HfpScoVoice
    }

    pub fn codec_label_zh(&self) -> &'static str {
        codec_display_name_zh(self.codec)
    }
}

pub fn codec_display_name_zh(codec: BluetoothAudioCodec) -> &'static str {
    match codec {
        BluetoothAudioCodec::Sbc => "SBC（标准蓝牙子带编码）",
        BluetoothAudioCodec::Aac => "AAC（蓝牙高级音频编码）",
        BluetoothAudioCodec::AptxLowLatency => "aptX-LL（低延迟编码）",
        BluetoothAudioCodec::Ldac => "LDAC（高码率编码）",
        BluetoothAudioCodec::LeAudioLc3 => "LE-Audio LC3（低功耗音频编码）",
        BluetoothAudioCodec::ScoCvsd => "HFP/SCO CVSD（8kHz 窄带单声道）",
        BluetoothAudioCodec::ScoMsbc => "HFP/SCO mSBC（16kHz 宽带单声道）",
    }
}

pub fn all_default_codec_profiles() -> BTreeMap<BluetoothAudioCodec, CodecLatencyProfile> {
    let codecs = [
        BluetoothAudioCodec::Sbc,
        BluetoothAudioCodec::Aac,
        BluetoothAudioCodec::AptxLowLatency,
        BluetoothAudioCodec::Ldac,
        BluetoothAudioCodec::LeAudioLc3,
        BluetoothAudioCodec::ScoCvsd,
        BluetoothAudioCodec::ScoMsbc,
    ];
    let mut table = BTreeMap::new();
    for codec in codecs {
        table.insert(codec, CodecLatencyProfile::default_profile_for(codec));
    }
    table
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvdtpDelayReport {
    pub device_id: String,
    pub codec: BluetoothAudioCodec,
    pub reported_tenths_ms: u16,
    pub host_buffer_latency_ms: f64,
    pub timestamp_ms: u64,
    pub is_avdtp_supported: bool,
}

impl AvdtpDelayReport {
    pub fn reported_ms(&self) -> f64 {
        f64::from(self.reported_tenths_ms) * 0.1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyCompensationConfig {
    pub host_sample_rate_hz: u32,
    pub smoothing_alpha: f64,
    pub max_step_change_ms: f64,
    pub manual_offset_ms: f64,
    pub enable_visual_playhead_comp: bool,
    pub enable_recording_alignment_comp: bool,
    pub monitoring_warning_threshold_ms: f64,
    pub max_allowed_avdtp_delay_ms: f64,
}

impl LatencyCompensationConfig {
    pub fn default_daw_config() -> Self {
        Self {
            host_sample_rate_hz: 48_000,
            smoothing_alpha: 0.35,
            max_step_change_ms: 25.0,
            manual_offset_ms: 0.0,
            enable_visual_playhead_comp: true,
            enable_recording_alignment_comp: true,
            monitoring_warning_threshold_ms: 45.0,
            max_allowed_avdtp_delay_ms: 1_000.0,
        }
    }

    pub fn validate(&self) -> Result<(), BluetoothLatencyError> {
        validate_sample_rate(self.host_sample_rate_hz)?;
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "smoothing_alpha",
                detail_zh: String::from("平滑系数必须位于 (0.0, 1.0] 区间内"),
            });
        }
        if !self.max_step_change_ms.is_finite() || self.max_step_change_ms <= 0.0 {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "max_step_change_ms",
                detail_zh: String::from("单次最大延迟变化步长必须大于 0 毫秒"),
            });
        }
        if !self.manual_offset_ms.is_finite() || self.manual_offset_ms.abs() > 500.0 {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "manual_offset_ms",
                detail_zh: String::from("手动微调偏移量必须在 [-500.0, 500.0] 毫秒范围内"),
            });
        }
        if !self.monitoring_warning_threshold_ms.is_finite()
            || self.monitoring_warning_threshold_ms < 0.0
        {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "monitoring_warning_threshold_ms",
                detail_zh: String::from("监听高延迟告警阈值不能为负数或非有限值"),
            });
        }
        if !self.max_allowed_avdtp_delay_ms.is_finite() || self.max_allowed_avdtp_delay_ms < 50.0 {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "max_allowed_avdtp_delay_ms",
                detail_zh: String::from("AVDTP 允许最大上报延迟上限不能低于 50 毫秒"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompensationSnapshot {
    pub device_id: String,
    pub codec: BluetoothAudioCodec,
    pub source: CompensationSource,
    pub raw_bluetooth_delay_ms: f64,
    pub smoothed_bluetooth_delay_ms: f64,
    pub host_buffer_latency_ms: f64,
    pub manual_offset_ms: f64,
    pub visual_playhead_offset_ms: f64,
    pub visual_playhead_offset_samples: i64,
    pub recording_alignment_shift_samples: i64,
    pub round_trip_monitoring_ms: f64,
    pub last_updated_ms: u64,
    pub diagnostics: Vec<BluetoothDiagnostic>,
}

#[derive(Debug, Clone)]
struct DeviceLatencyState {
    last_codec: BluetoothAudioCodec,
    smoothed_bt_delay_ms: f64,
    last_timestamp_ms: u64,
}

#[derive(Debug, Clone)]
pub struct LatencyCompensationTracker {
    config: LatencyCompensationConfig,
    codec_profiles: BTreeMap<BluetoothAudioCodec, CodecLatencyProfile>,
    device_states: BTreeMap<String, DeviceLatencyState>,
    high_latency_devices: BTreeSet<String>,
}

impl LatencyCompensationTracker {
    pub fn new(config: LatencyCompensationConfig) -> Result<Self, BluetoothLatencyError> {
        config.validate()?;
        Ok(Self {
            config,
            codec_profiles: all_default_codec_profiles(),
            device_states: BTreeMap::new(),
            high_latency_devices: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &LatencyCompensationConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: LatencyCompensationConfig,
    ) -> Result<(), BluetoothLatencyError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn high_latency_devices(&self) -> &BTreeSet<String> {
        &self.high_latency_devices
    }

    pub fn process_avdtp_report(
        &mut self,
        report: &AvdtpDelayReport,
    ) -> Result<CompensationSnapshot, BluetoothLatencyError> {
        if report.device_id.trim().is_empty() {
            return Err(BluetoothLatencyError::EmptyDeviceId {
                detail_zh: String::from("AVDTP 延迟上报缺少有效的蓝牙设备标识"),
            });
        }
        if !report.host_buffer_latency_ms.is_finite() || report.host_buffer_latency_ms < 0.0 {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "host_buffer_latency_ms",
                detail_zh: String::from("宿主音频缓冲延迟不能为负数或非有限值"),
            });
        }

        let profile = match self.codec_profiles.get(&report.codec) {
            Some(existing) => existing.clone(),
            None => CodecLatencyProfile::default_profile_for(report.codec),
        };

        let mut diagnostics = Vec::new();

        let (source, mut raw_bt_delay_ms) =
            if report.is_avdtp_supported && report.reported_tenths_ms > 0 {
                (CompensationSource::AvdtpDelayReport, report.reported_ms())
            } else {
                let nominal = profile.total_nominal_ms();
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    code: DiagnosticCode::AvdtpFallbackToCodecModel,
                    message_zh: format!(
                        "设备 {} 未提供有效 AVDTP 延迟上报，已回退至 {} 典型编解码模型（{:.1} ms）",
                        report.device_id,
                        profile.codec_label_zh(),
                        nominal
                    ),
                });
                (CompensationSource::CodecModelFallback, nominal)
            };

        if source == CompensationSource::AvdtpDelayReport {
            let lower_bound = profile.min_typical_ms * 0.5;
            let upper_bound = self
                .config
                .max_allowed_avdtp_delay_ms
                .min(profile.max_typical_ms * 2.5);
            if raw_bt_delay_ms > self.config.max_allowed_avdtp_delay_ms {
                let original = raw_bt_delay_ms;
                raw_bt_delay_ms = self.config.max_allowed_avdtp_delay_ms;
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::AvdtpReportOutOfRange,
                    message_zh: format!(
                        "设备 {} 上报的 AVDTP 延迟 {:.1} ms 超出安全上限，已限幅至 {:.1} ms",
                        report.device_id, original, raw_bt_delay_ms
                    ),
                });
            } else if raw_bt_delay_ms < lower_bound || raw_bt_delay_ms > upper_bound {
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::AvdtpReportOutOfRange,
                    message_zh: format!(
                        "设备 {} 上报的 AVDTP 延迟 {:.1} ms 偏离 {} 常规范围（{:.1}-{:.1} ms），请留意音画同步偏移",
                        report.device_id,
                        raw_bt_delay_ms,
                        profile.codec_label_zh(),
                        profile.min_typical_ms,
                        profile.max_typical_ms
                    ),
                });
            }
        }

        let smoothed_bt_delay_ms = match self.device_states.get(&report.device_id) {
            Some(prev) if prev.last_codec == report.codec => {
                let ema_target = prev.smoothed_bluetooth_delay()
                    + self.config.smoothing_alpha
                        * (raw_bt_delay_ms - prev.smoothed_bluetooth_delay());
                let delta = ema_target - prev.smoothed_bluetooth_delay();
                if delta.abs() > self.config.max_step_change_ms {
                    let clamped = prev.smoothed_bluetooth_delay()
                        + delta.signum() * self.config.max_step_change_ms;
                    diagnostics.push(BluetoothDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        code: DiagnosticCode::AvdtpSlewRateClamped,
                        message_zh: format!(
                            "设备 {} 蓝牙延迟突变已触发平滑限速（目标 {:.1} ms，本次收敛至 {:.1} ms），避免播放头视觉跳变",
                            report.device_id, ema_target, clamped
                        ),
                    });
                    clamped
                } else {
                    ema_target
                }
            }
            _ => raw_bt_delay_ms,
        };

        self.device_states.insert(
            report.device_id.clone(),
            DeviceLatencyState {
                last_codec: report.codec,
                smoothed_bt_delay_ms,
                last_timestamp_ms: report.timestamp_ms,
            },
        );

        let total_output_ms =
            (smoothed_bt_delay_ms + report.host_buffer_latency_ms + self.config.manual_offset_ms)
                .max(0.0);

        let visual_playhead_offset_ms = if self.config.enable_visual_playhead_comp {
            total_output_ms
        } else {
            0.0
        };
        let visual_playhead_offset_samples =
            ms_to_samples_signed(visual_playhead_offset_ms, self.config.host_sample_rate_hz);

        let recording_alignment_shift_samples = if self.config.enable_recording_alignment_comp {
            -ms_to_samples_signed(total_output_ms, self.config.host_sample_rate_hz)
        } else {
            0
        };

        let round_trip_monitoring_ms = smoothed_bt_delay_ms + report.host_buffer_latency_ms * 2.0;
        if round_trip_monitoring_ms > self.config.monitoring_warning_threshold_ms {
            self.high_latency_devices.insert(report.device_id.clone());
            diagnostics.push(BluetoothDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: DiagnosticCode::HighMonitoringLatencyWarning,
                message_zh: format!(
                    "蓝牙设备 {} 往返监听延迟达 {:.1} ms（高于阈值 {:.1} ms），建议录音时关闭软件返听或改用有线耳机",
                    report.device_id,
                    round_trip_monitoring_ms,
                    self.config.monitoring_warning_threshold_ms
                ),
            });
        } else {
            self.high_latency_devices.remove(&report.device_id);
        }

        Ok(CompensationSnapshot {
            device_id: report.device_id.clone(),
            codec: report.codec,
            source,
            raw_bluetooth_delay_ms: raw_bt_delay_ms,
            smoothed_bluetooth_delay_ms: smoothed_bt_delay_ms,
            host_buffer_latency_ms: report.host_buffer_latency_ms,
            manual_offset_ms: self.config.manual_offset_ms,
            visual_playhead_offset_ms,
            visual_playhead_offset_samples,
            recording_alignment_shift_samples,
            round_trip_monitoring_ms,
            last_updated_ms: report.timestamp_ms,
            diagnostics,
        })
    }

    pub fn last_timestamp_for(&self, device_id: &str) -> Option<u64> {
        self.device_states
            .get(device_id)
            .map(|state| state.last_timestamp_ms)
    }
}

impl DeviceLatencyState {
    fn smoothed_bluetooth_delay(&self) -> f64 {
        self.smoothed_bt_delay_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEndpointInfo {
    pub endpoint_id: String,
    pub display_name: String,
    pub hardware_group_id: String,
    pub transport: EndpointTransport,
    pub sample_rate_hz: u32,
    pub channel_count: u8,
    pub is_input: bool,
    pub is_available: bool,
    pub priority_score: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordingRouteRequest {
    pub output_endpoint_id: String,
    pub requested_input_endpoint_id: String,
    pub software_monitoring_requested: bool,
    pub policy: ScoFallbackPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeStreamObservation {
    pub output_endpoint_id: String,
    pub active_profile: BluetoothTransportProfile,
    pub active_sample_rate_hz: u32,
    pub active_channel_count: u8,
    pub recording_armed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteSwitchDecision {
    pub action: InputSwitchAction,
    pub selected_input_id: Option<String>,
    pub output_profile_preserved: bool,
    pub a2dp_sco_drop_detected: bool,
    pub software_monitoring_muted: bool,
    pub loopback_risk_detected: bool,
    pub diagnostics: Vec<BluetoothDiagnostic>,
}

#[derive(Debug, Clone, Default)]
pub struct ScoFallbackGuard {
    endpoints: BTreeMap<String, AudioEndpointInfo>,
    protected_output_ids: BTreeSet<String>,
}

impl ScoFallbackGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        endpoint: AudioEndpointInfo,
    ) -> Result<(), BluetoothLatencyError> {
        if endpoint.endpoint_id.trim().is_empty() {
            return Err(BluetoothLatencyError::EmptyDeviceId {
                detail_zh: String::from("音频端点标识不能为空"),
            });
        }
        validate_sample_rate(endpoint.sample_rate_hz)?;
        if endpoint.channel_count == 0 {
            return Err(BluetoothLatencyError::InvalidParameter {
                field_name: "channel_count",
                detail_zh: String::from("音频端点声道数必须大于 0"),
            });
        }
        if !endpoint.is_input && endpoint.transport == EndpointTransport::BluetoothA2dp {
            self.protected_output_ids
                .insert(endpoint.endpoint_id.clone());
        } else {
            self.protected_output_ids.remove(&endpoint.endpoint_id);
        }
        self.endpoints
            .insert(endpoint.endpoint_id.clone(), endpoint);
        Ok(())
    }

    pub fn protected_a2dp_outputs(&self) -> &BTreeSet<String> {
        &self.protected_output_ids
    }

    pub fn evaluate_recording_route(
        &self,
        request: &RecordingRouteRequest,
    ) -> Result<RouteSwitchDecision, BluetoothLatencyError> {
        let output = self
            .endpoints
            .get(&request.output_endpoint_id)
            .ok_or_else(|| BluetoothLatencyError::EndpointNotFound {
                endpoint_id: request.output_endpoint_id.clone(),
                detail_zh: String::from("请确认目标输出音频端点已注册"),
            })?;
        if output.is_input {
            return Err(BluetoothLatencyError::InvalidEndpointRole {
                endpoint_id: output.endpoint_id.clone(),
                detail_zh: String::from("输出端点不能是麦克风或录音输入设备"),
            });
        }

        let input = self
            .endpoints
            .get(&request.requested_input_endpoint_id)
            .ok_or_else(|| BluetoothLatencyError::EndpointNotFound {
                endpoint_id: request.requested_input_endpoint_id.clone(),
                detail_zh: String::from("请确认目标录音输入端点已注册"),
            })?;
        if !input.is_input {
            return Err(BluetoothLatencyError::InvalidEndpointRole {
                endpoint_id: input.endpoint_id.clone(),
                detail_zh: String::from("录音输入端点必须是输入设备"),
            });
        }

        let mut diagnostics = Vec::new();
        let output_is_a2dp = output.transport == EndpointTransport::BluetoothA2dp;
        let same_bt_headset = !output.hardware_group_id.is_empty()
            && output.hardware_group_id == input.hardware_group_id;
        let input_triggers_sco = input.transport == EndpointTransport::BluetoothHfpSco
            || (output_is_a2dp && same_bt_headset);
        let loopback_risk = input.transport == EndpointTransport::VirtualLoopback
            || (same_bt_headset && input_triggers_sco);

        if !input_triggers_sco {
            let mut mute_monitoring = false;
            if loopback_risk && request.software_monitoring_requested {
                mute_monitoring = true;
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::LoopbackMonitoringMuted,
                    message_zh: format!(
                        "检测到输入端点「{}」存在音频回环风险，已自动关闭实时软件监听以防啸叫",
                        input.display_name
                    ),
                });
            }
            return Ok(RouteSwitchDecision {
                action: InputSwitchAction::KeepCurrentInput,
                selected_input_id: Some(input.endpoint_id.clone()),
                output_profile_preserved: true,
                a2dp_sco_drop_detected: false,
                software_monitoring_muted: mute_monitoring,
                loopback_risk_detected: loopback_risk,
                diagnostics,
            });
        }

        match request.policy {
            ScoFallbackPolicy::AutoSwitchToWiredOrBuiltIn => {
                if let Some(fallback_mic) = self.select_best_safe_input(&output.hardware_group_id) {
                    diagnostics.push(BluetoothDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::ScoProfileDropPrevented,
                        message_zh: format!(
                            "启用蓝牙麦克风「{}」会导致输出「{}」从 A2DP 立体声跌落至 HFP/SCO 16kHz 单声道，已自动切换录音输入至「{}」",
                            input.display_name, output.display_name, fallback_mic.display_name
                        ),
                    });
                    let mute_monitoring = request.software_monitoring_requested && output_is_a2dp;
                    if mute_monitoring {
                        diagnostics.push(BluetoothDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            code: DiagnosticCode::LoopbackMonitoringMuted,
                            message_zh: String::from(
                                "蓝牙 A2DP 输出延迟较高，切换安全输入后已自动静音实时软件返听以避免拍点干扰与串音回环",
                            ),
                        });
                    }
                    Ok(RouteSwitchDecision {
                        action: InputSwitchAction::SwitchInputEndpoint,
                        selected_input_id: Some(fallback_mic.endpoint_id.clone()),
                        output_profile_preserved: true,
                        a2dp_sco_drop_detected: true,
                        software_monitoring_muted: mute_monitoring,
                        loopback_risk_detected: loopback_risk,
                        diagnostics,
                    })
                } else {
                    diagnostics.push(BluetoothDiagnostic {
                        severity: DiagnosticSeverity::Critical,
                        code: DiagnosticCode::ScoFallbackNoAlternativeInput,
                        message_zh: format!(
                            "未检测到可用的有线、USB 或内置麦克风可替代蓝牙输入「{}」，已阻止录音武装以防止 A2DP 跌落至 HFP/SCO 16kHz 单声道",
                            input.display_name
                        ),
                    });
                    Ok(RouteSwitchDecision {
                        action: InputSwitchAction::BlockRecordingArm,
                        selected_input_id: None,
                        output_profile_preserved: true,
                        a2dp_sco_drop_detected: true,
                        software_monitoring_muted: true,
                        loopback_risk_detected: loopback_risk,
                        diagnostics,
                    })
                }
            }
            ScoFallbackPolicy::BlockRecordingWithAlert => {
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Critical,
                    code: DiagnosticCode::ScoProfileDropDetected,
                    message_zh: format!(
                        "已按严格策略阻止启用蓝牙麦克风「{}」：同一蓝牙耳麦启用麦克风将强制触发 A2DP 跌落 HFP/SCO 16kHz 单声道模式",
                        input.display_name
                    ),
                });
                Ok(RouteSwitchDecision {
                    action: InputSwitchAction::BlockRecordingArm,
                    selected_input_id: None,
                    output_profile_preserved: true,
                    a2dp_sco_drop_detected: true,
                    software_monitoring_muted: true,
                    loopback_risk_detected: loopback_risk,
                    diagnostics,
                })
            }
            ScoFallbackPolicy::AllowScoWithDegradedWarning => {
                diagnostics.push(BluetoothDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: DiagnosticCode::DegradedScoRecordingActive,
                    message_zh: format!(
                        "已按降级兼容策略放行蓝牙麦克风「{}」，输出链路将降级为 HFP/SCO 16kHz 单声道语音模式",
                        input.display_name
                    ),
                });
                let mute_monitoring = request.software_monitoring_requested;
                if mute_monitoring {
                    diagnostics.push(BluetoothDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        code: DiagnosticCode::LoopbackMonitoringMuted,
                        message_zh: String::from(
                            "HFP/SCO 同耳麦双向通路下已强制静音软件返听，防止音频回环与啸叫",
                        ),
                    });
                }
                Ok(RouteSwitchDecision {
                    action: InputSwitchAction::AllowDegradedSco,
                    selected_input_id: Some(input.endpoint_id.clone()),
                    output_profile_preserved: false,
                    a2dp_sco_drop_detected: true,
                    software_monitoring_muted: mute_monitoring,
                    loopback_risk_detected: loopback_risk,
                    diagnostics,
                })
            }
        }
    }

    pub fn detect_runtime_sco_drop(
        &self,
        observation: &RuntimeStreamObservation,
    ) -> Option<BluetoothDiagnostic> {
        let was_protected_a2dp = self
            .protected_output_ids
            .contains(&observation.output_endpoint_id);
        let dropped_to_sco = observation.active_profile == BluetoothTransportProfile::HfpScoVoice
            || (observation.active_sample_rate_hz <= 16_000
                && observation.active_channel_count == 1);

        if was_protected_a2dp && dropped_to_sco {
            let context_zh = if observation.recording_armed {
                "当前处于录音武装状态"
            } else {
                "可能被后台通信应用抢占麦克风"
            };
            Some(BluetoothDiagnostic {
                severity: DiagnosticSeverity::Critical,
                code: DiagnosticCode::ScoProfileDropDetected,
                message_zh: format!(
                    "检测到蓝牙输出端点 {} 已从 A2DP 立体声跌落至 HFP/SCO {} Hz {} 声道（{}），请切换非蓝牙麦克风以恢复高音质监听",
                    observation.output_endpoint_id,
                    observation.active_sample_rate_hz,
                    observation.active_channel_count,
                    context_zh
                ),
            })
        } else {
            None
        }
    }

    fn select_best_safe_input(&self, excluded_group_id: &str) -> Option<&AudioEndpointInfo> {
        self.endpoints
            .values()
            .filter(|ep| {
                ep.is_input
                    && ep.is_available
                    && matches!(
                        ep.transport,
                        EndpointTransport::WiredOrUsb | EndpointTransport::BuiltInHardware
                    )
                    && (excluded_group_id.is_empty() || ep.hardware_group_id != excluded_group_id)
            })
            .max_by(|a, b| {
                let transport_rank = |t: EndpointTransport| match t {
                    EndpointTransport::WiredOrUsb => 2u8,
                    EndpointTransport::BuiltInHardware => 1u8,
                    _ => 0u8,
                };
                transport_rank(a.transport)
                    .cmp(&transport_rank(b.transport))
                    .then_with(|| a.priority_score.cmp(&b.priority_score))
                    .then_with(|| b.endpoint_id.cmp(&a.endpoint_id))
            })
    }
}

#[derive(Debug, Clone)]
pub struct BluetoothAudioLatencySpecEngine {
    tracker: LatencyCompensationTracker,
    guard: ScoFallbackGuard,
}

impl BluetoothAudioLatencySpecEngine {
    pub fn new(config: LatencyCompensationConfig) -> Result<Self, BluetoothLatencyError> {
        Ok(Self {
            tracker: LatencyCompensationTracker::new(config)?,
            guard: ScoFallbackGuard::new(),
        })
    }

    pub fn tracker(&self) -> &LatencyCompensationTracker {
        &self.tracker
    }

    pub fn tracker_mut(&mut self) -> &mut LatencyCompensationTracker {
        &mut self.tracker
    }

    pub fn guard(&self) -> &ScoFallbackGuard {
        &self.guard
    }

    pub fn guard_mut(&mut self) -> &mut ScoFallbackGuard {
        &mut self.guard
    }

    pub fn format_chinese_summary(
        &self,
        snapshot: &CompensationSnapshot,
        decision: &RouteSwitchDecision,
    ) -> String {
        let source_zh = match snapshot.source {
            CompensationSource::AvdtpDelayReport => "AVDTP 动态延迟上报",
            CompensationSource::CodecModelFallback => "编解码器典型延迟模型回退",
        };
        let route_zh = match decision.action {
            InputSwitchAction::KeepCurrentInput => "维持当前录音输入",
            InputSwitchAction::SwitchInputEndpoint => "已自动切换至安全非蓝牙输入",
            InputSwitchAction::BlockRecordingArm => "已阻止录音武装",
            InputSwitchAction::AllowDegradedSco => "已放行 HFP/SCO 降级录音",
        };
        format!(
            "蓝牙设备 {}（{}）｜来源：{}｜平滑延迟：{:.1} ms｜播放头视觉偏移：{} 采样｜录音对齐回拉：{} 采样｜输入链路策略：{}",
            snapshot.device_id,
            codec_display_name_zh(snapshot.codec),
            source_zh,
            snapshot.smoothed_bluetooth_delay_ms,
            snapshot.visual_playhead_offset_samples,
            snapshot.recording_alignment_shift_samples,
            route_zh
        )
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BluetoothLatencyError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(BluetoothLatencyError::InvalidSampleRate {
            sample_rate_hz,
            detail_zh: String::from("采样率必须处于 8000 Hz 至 384000 Hz 之间"),
        });
    }
    Ok(())
}

fn ms_to_samples_unsigned(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 {
        return 0;
    }
    ((ms * f64::from(sample_rate_hz)) / 1_000.0).round() as u64
}

fn ms_to_samples_signed(ms: f64, sample_rate_hz: u32) -> i64 {
    if !ms.is_finite() {
        return 0;
    }
    ((ms * f64::from(sample_rate_hz)) / 1_000.0).round() as i64
}

#[cfg(test)]
mod tests;
