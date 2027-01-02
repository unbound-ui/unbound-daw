use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 16_000;
const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MAX_TAIL_LENGTH_MS: u32 = 500;
const DEFAULT_MIN_TAIL_LENGTH_MS: u32 = 10;
const DEFAULT_MAX_REFERENCE_DELAY_MS: f64 = 250.0;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 64;
const DEFAULT_VP_FIXED_LATENCY_MS: f64 = 4.5;
const DUCKING_ATTENUATION_DEFAULT_DB: f64 = -12.0;
const DUCKING_ATTENUATION_MIN_DB: f64 = -6.0;
const DUCKING_ATTENUATION_MID_DB: f64 = -12.0;
const DUCKING_ATTENUATION_MAX_DB: f64 = -18.0;
const DUCKING_ATTENUATION_FLOOR_DB: f64 = -36.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceProcessingMode {
    Disabled,
    VoiceChat,
    MonitoringPassThrough,
    HybridBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DuckingLevel {
    Default,
    Min,
    Mid,
    Max,
}

impl DuckingLevel {
    pub fn attenuation_db(self) -> f64 {
        match self {
            Self::Default => DUCKING_ATTENUATION_DEFAULT_DB,
            Self::Min => DUCKING_ATTENUATION_MIN_DB,
            Self::Mid => DUCKING_ATTENUATION_MID_DB,
            Self::Max => DUCKING_ATTENUATION_MAX_DB,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            Self::Default => 0,
            Self::Min => 1,
            Self::Mid => 2,
            Self::Max => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceQualityMode {
    LowLatency,
    Balanced,
    HighQuality,
}

impl VoiceQualityMode {
    pub fn extra_latency_ms(self) -> f64 {
        match self {
            Self::LowLatency => 1.0,
            Self::Balanced => 3.0,
            Self::HighQuality => 8.0,
        }
    }

    pub fn code(self) -> u32 {
        match self {
            Self::LowLatency => 0,
            Self::Balanced => 1,
            Self::HighQuality => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassReason {
    DeviceUnsupported,
    SampleRateOutOfRange,
    BufferSizeUnsupported,
    MusicPlaybackProtected,
    RecordingArmedProtected,
    ExclusiveMonitoring,
    AggregateDeviceFallback,
    UserExplicitBypass,
    ZeroChannelBus,
}

impl BypassReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::DeviceUnsupported => "设备不支持 CoreAudio 语音处理单元",
            Self::SampleRateOutOfRange => "采样率超出语音处理单元允许范围",
            Self::BufferSizeUnsupported => "缓冲帧数不在允许集合内",
            Self::MusicPlaybackProtected => "音乐回放保护已触发自动旁通",
            Self::RecordingArmedProtected => "录音待命保护已触发自动旁通",
            Self::ExclusiveMonitoring => "独占监听模式已触发自动旁通",
            Self::AggregateDeviceFallback => "聚合设备回退为旁通模式",
            Self::UserExplicitBypass => "用户显式开启语音处理旁通",
            Self::ZeroChannelBus => "输入或输出总线声道数为零",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Bool(bool),
    U32(u32),
    F64(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpecError {
    EmptyDeviceId,
    InvalidSampleRateRange { min_hz: u32, max_hz: u32 },
    EmptyAllowedBuffers,
    InvalidBufferSize { frames: u32 },
    InvalidTailLength { tail_ms: u32 },
    InvalidReferenceDelay { delay_ms: f64 },
    InvalidDuckingAttenuation { attenuation_db: f64 },
    InvalidAuditCapacity { capacity: usize },
    InvalidDeviceSampleRate { sample_rate_hz: u32 },
    InvalidDeviceBufferFrames { buffer_frames: u32 },
    MissingBaselineState,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "设备标识不能为空"),
            Self::InvalidSampleRateRange { min_hz, max_hz } => {
                write!(
                    f,
                    "采样率范围无效：最小 {min_hz} Hz 大于最大 {max_hz} Hz 或为零"
                )
            }
            Self::EmptyAllowedBuffers => write!(f, "允许的缓冲帧数集合不能为空"),
            Self::InvalidBufferSize { frames } => {
                write!(f, "缓冲帧数无效：{frames}，必须大于零且为 2 的幂")
            }
            Self::InvalidTailLength { tail_ms } => {
                write!(
                    f,
                    "回声尾音长度无效：{tail_ms} ms，允许范围为 {DEFAULT_MIN_TAIL_LENGTH_MS}..={DEFAULT_MAX_TAIL_LENGTH_MS} ms"
                )
            }
            Self::InvalidReferenceDelay { delay_ms } => {
                write!(
                    f,
                    "参考信号延迟无效：{delay_ms} ms，必须为有限非负值且不超过 {DEFAULT_MAX_REFERENCE_DELAY_MS} ms"
                )
            }
            Self::InvalidDuckingAttenuation { attenuation_db } => {
                write!(
                    f,
                    "闪避衰减值无效：{attenuation_db} dB，必须为有限值且位于 {DUCKING_ATTENUATION_FLOOR_DB}..=0.0 dB"
                )
            }
            Self::InvalidAuditCapacity { capacity } => {
                write!(f, "审计记录容量无效：{capacity}，必须大于零")
            }
            Self::InvalidDeviceSampleRate { sample_rate_hz } => {
                write!(f, "设备采样率无效：{sample_rate_hz} Hz，必须大于零")
            }
            Self::InvalidDeviceBufferFrames { buffer_frames } => {
                write!(f, "设备缓冲帧数无效：{buffer_frames}，必须大于零")
            }
            Self::MissingBaselineState => write!(f, "尚未应用任何基线状态，无法执行回滚"),
        }
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingConfig {
    pub enable_advanced_ducking: bool,
    pub ducking_level: DuckingLevel,
    pub other_audio_attenuation_db: f64,
    pub disable_ducking_on_music_playback: bool,
}

impl Default for DuckingConfig {
    fn default() -> Self {
        Self {
            enable_advanced_ducking: false,
            ducking_level: DuckingLevel::Default,
            other_audio_attenuation_db: DuckingLevel::Default.attenuation_db(),
            disable_ducking_on_music_playback: true,
        }
    }
}

impl DuckingConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.other_audio_attenuation_db.is_finite()
            || self.other_audio_attenuation_db > 0.0
            || self.other_audio_attenuation_db < DUCKING_ATTENUATION_FLOOR_DB
        {
            return Err(SpecError::InvalidDuckingAttenuation {
                attenuation_db: self.other_audio_attenuation_db,
            });
        }
        Ok(())
    }

    pub fn effective_attenuation_db(&self) -> f64 {
        let level_db = self.ducking_level.attenuation_db();
        if self.other_audio_attenuation_db < level_db {
            self.other_audio_attenuation_db
        } else {
            level_db
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EchoCancellationConfig {
    pub mode: VoiceProcessingMode,
    pub bypass_voice_processing: bool,
    pub agc_enabled: bool,
    pub mute_output: bool,
    pub quality_mode: VoiceQualityMode,
    pub tail_length_ms: u32,
    pub reference_delay_ms: f64,
}

impl Default for EchoCancellationConfig {
    fn default() -> Self {
        Self {
            mode: VoiceProcessingMode::VoiceChat,
            bypass_voice_processing: false,
            agc_enabled: false,
            mute_output: false,
            quality_mode: VoiceQualityMode::Balanced,
            tail_length_ms: 120,
            reference_delay_ms: 0.0,
        }
    }
}

impl EchoCancellationConfig {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.tail_length_ms < DEFAULT_MIN_TAIL_LENGTH_MS
            || self.tail_length_ms > DEFAULT_MAX_TAIL_LENGTH_MS
        {
            return Err(SpecError::InvalidTailLength {
                tail_ms: self.tail_length_ms,
            });
        }
        if !self.reference_delay_ms.is_finite()
            || self.reference_delay_ms < 0.0
            || self.reference_delay_ms > DEFAULT_MAX_REFERENCE_DELAY_MS
        {
            return Err(SpecError::InvalidReferenceDelay {
                delay_ms: self.reference_delay_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassPolicy {
    pub bypass_on_exclusive_monitoring: bool,
    pub bypass_on_music_playback: bool,
    pub bypass_on_recording_armed: bool,
    pub bypass_on_aggregate_device: bool,
    pub min_sample_rate_hz: u32,
    pub max_sample_rate_hz: u32,
    pub allowed_buffer_frames: BTreeSet<u32>,
}

impl Default for BypassPolicy {
    fn default() -> Self {
        let mut allowed_buffer_frames = BTreeSet::new();
        allowed_buffer_frames.insert(64);
        allowed_buffer_frames.insert(128);
        allowed_buffer_frames.insert(256);
        allowed_buffer_frames.insert(512);
        allowed_buffer_frames.insert(1024);
        Self {
            bypass_on_exclusive_monitoring: true,
            bypass_on_music_playback: true,
            bypass_on_recording_armed: true,
            bypass_on_aggregate_device: true,
            min_sample_rate_hz: DEFAULT_MIN_SAMPLE_RATE_HZ,
            max_sample_rate_hz: DEFAULT_MAX_SAMPLE_RATE_HZ,
            allowed_buffer_frames,
        }
    }
}

impl BypassPolicy {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.min_sample_rate_hz == 0 || self.min_sample_rate_hz > self.max_sample_rate_hz {
            return Err(SpecError::InvalidSampleRateRange {
                min_hz: self.min_sample_rate_hz,
                max_hz: self.max_sample_rate_hz,
            });
        }
        if self.allowed_buffer_frames.is_empty() {
            return Err(SpecError::EmptyAllowedBuffers);
        }
        for &frames in &self.allowed_buffer_frames {
            if frames == 0 || !frames.is_power_of_two() {
                return Err(SpecError::InvalidBufferSize { frames });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCapabilities {
    pub device_id: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub has_input_bus: bool,
    pub has_output_bus: bool,
    pub is_aggregate_device: bool,
    pub supports_voice_processing_io: bool,
    pub supports_advanced_ducking: bool,
    pub input_channels: u16,
    pub output_channels: u16,
}

impl DeviceCapabilities {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.device_id.trim().is_empty() {
            return Err(SpecError::EmptyDeviceId);
        }
        if self.sample_rate_hz == 0 {
            return Err(SpecError::InvalidDeviceSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_frames == 0 {
            return Err(SpecError::InvalidDeviceBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        Ok(())
    }

    pub fn buffer_duration_ms(&self) -> f64 {
        (f64::from(self.buffer_frames) * 1000.0) / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SessionContext {
    pub is_music_playback_active: bool,
    pub is_recording_armed: bool,
    pub is_monitoring_exclusive: bool,
    pub is_talkback_active: bool,
    pub active_peer_streams: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceProcessingSpec {
    pub echo_cancel: EchoCancellationConfig,
    pub ducking: DuckingConfig,
    pub bypass_policy: BypassPolicy,
}

impl Default for VoiceProcessingSpec {
    fn default() -> Self {
        Self {
            echo_cancel: EchoCancellationConfig::default(),
            ducking: DuckingConfig::default(),
            bypass_policy: BypassPolicy::default(),
        }
    }
}

impl VoiceProcessingSpec {
    pub fn validate(&self) -> Result<(), SpecError> {
        self.echo_cancel.validate()?;
        self.ducking.validate()?;
        self.bypass_policy.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveVoiceProcessingState {
    pub mode: VoiceProcessingMode,
    pub voice_processing_active: bool,
    pub aec_active: bool,
    pub agc_active: bool,
    pub mute_output: bool,
    pub ducking_active: bool,
    pub ducking_attenuation_db: f64,
    pub estimated_latency_ms: f64,
    pub bypass_reasons: BTreeSet<BypassReason>,
    pub property_writes: BTreeMap<String, PropertyValue>,
}

impl EffectiveVoiceProcessingState {
    pub fn is_bypassed(&self) -> bool {
        !self.voice_processing_active
    }

    pub fn reason_descriptions_zh(&self) -> Vec<&'static str> {
        self.bypass_reasons
            .iter()
            .map(|r| r.description_zh())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionAuditEntry {
    pub sequence: u64,
    pub device_id: String,
    pub voice_processing_active: bool,
    pub ducking_active: bool,
    pub bypass_reasons: BTreeSet<BypassReason>,
    pub changed_properties: BTreeMap<String, PropertyValue>,
}

pub struct VoiceProcessingController {
    spec: VoiceProcessingSpec,
    max_audit_entries: usize,
    sequence: u64,
    applied_properties: BTreeMap<String, PropertyValue>,
    baseline_state: Option<EffectiveVoiceProcessingState>,
    current_state: Option<EffectiveVoiceProcessingState>,
    audit_log: Vec<TransitionAuditEntry>,
}

impl VoiceProcessingController {
    pub fn new(spec: VoiceProcessingSpec) -> Result<Self, SpecError> {
        Self::with_audit_capacity(spec, DEFAULT_MAX_AUDIT_ENTRIES)
    }

    pub fn with_audit_capacity(
        spec: VoiceProcessingSpec,
        max_audit_entries: usize,
    ) -> Result<Self, SpecError> {
        spec.validate()?;
        if max_audit_entries == 0 {
            return Err(SpecError::InvalidAuditCapacity {
                capacity: max_audit_entries,
            });
        }
        Ok(Self {
            spec,
            max_audit_entries,
            sequence: 0,
            applied_properties: BTreeMap::new(),
            baseline_state: None,
            current_state: None,
            audit_log: Vec::new(),
        })
    }

    pub fn spec(&self) -> &VoiceProcessingSpec {
        &self.spec
    }

    pub fn update_spec(&mut self, spec: VoiceProcessingSpec) -> Result<(), SpecError> {
        spec.validate()?;
        self.spec = spec;
        Ok(())
    }

    pub fn current_state(&self) -> Option<&EffectiveVoiceProcessingState> {
        self.current_state.as_ref()
    }

    pub fn audit_log(&self) -> &[TransitionAuditEntry] {
        &self.audit_log
    }

    pub fn evaluate_state(
        &self,
        device: &DeviceCapabilities,
        session: &SessionContext,
    ) -> Result<EffectiveVoiceProcessingState, SpecError> {
        device.validate()?;
        let mut bypass_reasons = BTreeSet::new();

        if !device.supports_voice_processing_io {
            bypass_reasons.insert(BypassReason::DeviceUnsupported);
        }
        if !device.has_input_bus
            || !device.has_output_bus
            || device.input_channels == 0
            || device.output_channels == 0
        {
            bypass_reasons.insert(BypassReason::ZeroChannelBus);
        }
        if device.sample_rate_hz < self.spec.bypass_policy.min_sample_rate_hz
            || device.sample_rate_hz > self.spec.bypass_policy.max_sample_rate_hz
        {
            bypass_reasons.insert(BypassReason::SampleRateOutOfRange);
        }
        if !self
            .spec
            .bypass_policy
            .allowed_buffer_frames
            .contains(&device.buffer_frames)
        {
            bypass_reasons.insert(BypassReason::BufferSizeUnsupported);
        }
        if self.spec.bypass_policy.bypass_on_aggregate_device && device.is_aggregate_device {
            bypass_reasons.insert(BypassReason::AggregateDeviceFallback);
        }
        if self.spec.bypass_policy.bypass_on_exclusive_monitoring && session.is_monitoring_exclusive
        {
            bypass_reasons.insert(BypassReason::ExclusiveMonitoring);
        }
        if self.spec.bypass_policy.bypass_on_music_playback
            && session.is_music_playback_active
            && !session.is_talkback_active
        {
            bypass_reasons.insert(BypassReason::MusicPlaybackProtected);
        }
        if self.spec.bypass_policy.bypass_on_recording_armed
            && session.is_recording_armed
            && !session.is_talkback_active
        {
            bypass_reasons.insert(BypassReason::RecordingArmedProtected);
        }
        if self.spec.echo_cancel.bypass_voice_processing
            || matches!(
                self.spec.echo_cancel.mode,
                VoiceProcessingMode::Disabled | VoiceProcessingMode::MonitoringPassThrough
            )
        {
            bypass_reasons.insert(BypassReason::UserExplicitBypass);
        }

        let voice_processing_active = bypass_reasons.is_empty();
        let aec_active = voice_processing_active
            && matches!(
                self.spec.echo_cancel.mode,
                VoiceProcessingMode::VoiceChat | VoiceProcessingMode::HybridBypass
            );
        let agc_active = voice_processing_active && self.spec.echo_cancel.agc_enabled;
        let ducking_allowed_by_session = !(self.spec.ducking.disable_ducking_on_music_playback
            && session.is_music_playback_active);
        let ducking_active = voice_processing_active
            && device.supports_advanced_ducking
            && self.spec.ducking.enable_advanced_ducking
            && ducking_allowed_by_session
            && (session.is_talkback_active || session.active_peer_streams > 0);
        let ducking_attenuation_db = if ducking_active {
            self.spec.ducking.effective_attenuation_db()
        } else {
            0.0
        };

        let base_latency_ms = device.buffer_duration_ms();
        let estimated_latency_ms = if voice_processing_active {
            base_latency_ms
                + DEFAULT_VP_FIXED_LATENCY_MS
                + self.spec.echo_cancel.quality_mode.extra_latency_ms()
                + self.spec.echo_cancel.reference_delay_ms
        } else {
            base_latency_ms
        };

        let mut property_writes = BTreeMap::new();
        property_writes.insert(
            "kAUVoiceIOProperty_BypassVoiceProcessing".to_string(),
            PropertyValue::Bool(!voice_processing_active),
        );
        property_writes.insert(
            "kAUVoiceIOProperty_VoiceProcessingEnableAGC".to_string(),
            PropertyValue::Bool(agc_active),
        );
        property_writes.insert(
            "kAUVoiceIOProperty_MuteOutput".to_string(),
            PropertyValue::Bool(self.spec.echo_cancel.mute_output),
        );
        property_writes.insert(
            "kAUVoiceIOProperty_VoiceProcessingQuality".to_string(),
            PropertyValue::U32(self.spec.echo_cancel.quality_mode.code()),
        );
        property_writes.insert(
            "kAUVoiceIOProperty_OtherAudioDuckingConfiguration_EnableAdvancedDucking".to_string(),
            PropertyValue::Bool(ducking_active),
        );
        property_writes.insert(
            "kAUVoiceIOProperty_OtherAudioDuckingConfiguration_DuckingLevel".to_string(),
            PropertyValue::U32(self.spec.ducking.ducking_level.code()),
        );
        property_writes.insert(
            "unbound_daw.voice_processing.ducking_attenuation_db".to_string(),
            PropertyValue::F64(ducking_attenuation_db),
        );
        property_writes.insert(
            "unbound_daw.voice_processing.tail_length_ms".to_string(),
            PropertyValue::U32(self.spec.echo_cancel.tail_length_ms),
        );
        property_writes.insert(
            "unbound_daw.voice_processing.device_id".to_string(),
            PropertyValue::Text(device.device_id.clone()),
        );

        Ok(EffectiveVoiceProcessingState {
            mode: self.spec.echo_cancel.mode,
            voice_processing_active,
            aec_active,
            agc_active,
            mute_output: self.spec.echo_cancel.mute_output,
            ducking_active,
            ducking_attenuation_db,
            estimated_latency_ms,
            bypass_reasons,
            property_writes,
        })
    }

    pub fn apply(
        &mut self,
        device: &DeviceCapabilities,
        session: &SessionContext,
    ) -> Result<
        (
            EffectiveVoiceProcessingState,
            BTreeMap<String, PropertyValue>,
        ),
        SpecError,
    > {
        let next_state = self.evaluate_state(device, session)?;
        let changed = self.compute_property_diff(&next_state.property_writes);
        self.sequence += 1;
        for (key, value) in &changed {
            self.applied_properties.insert(key.clone(), value.clone());
        }
        if self.baseline_state.is_none() {
            self.baseline_state = Some(next_state.clone());
        }
        self.current_state = Some(next_state.clone());
        self.record_audit(TransitionAuditEntry {
            sequence: self.sequence,
            device_id: device.device_id.clone(),
            voice_processing_active: next_state.voice_processing_active,
            ducking_active: next_state.ducking_active,
            bypass_reasons: next_state.bypass_reasons.clone(),
            changed_properties: changed.clone(),
        });
        Ok((next_state, changed))
    }

    pub fn restore_baseline(
        &mut self,
        device_id: &str,
    ) -> Result<
        (
            EffectiveVoiceProcessingState,
            BTreeMap<String, PropertyValue>,
        ),
        SpecError,
    > {
        let baseline = self
            .baseline_state
            .clone()
            .ok_or(SpecError::MissingBaselineState)?;
        let changed = self.compute_property_diff(&baseline.property_writes);
        self.sequence += 1;
        for (key, value) in &changed {
            self.applied_properties.insert(key.clone(), value.clone());
        }
        self.current_state = Some(baseline.clone());
        self.record_audit(TransitionAuditEntry {
            sequence: self.sequence,
            device_id: device_id.to_string(),
            voice_processing_active: baseline.voice_processing_active,
            ducking_active: baseline.ducking_active,
            bypass_reasons: baseline.bypass_reasons.clone(),
            changed_properties: changed.clone(),
        });
        Ok((baseline, changed))
    }

    fn compute_property_diff(
        &self,
        desired: &BTreeMap<String, PropertyValue>,
    ) -> BTreeMap<String, PropertyValue> {
        let mut diff = BTreeMap::new();
        for (key, value) in desired {
            let needs_write = match self.applied_properties.get(key) {
                Some(existing) => existing != value,
                None => true,
            };
            if needs_write {
                diff.insert(key.clone(), value.clone());
            }
        }
        diff
    }

    fn record_audit(&mut self, entry: TransitionAuditEntry) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }
}

#[cfg(test)]
mod tests;
