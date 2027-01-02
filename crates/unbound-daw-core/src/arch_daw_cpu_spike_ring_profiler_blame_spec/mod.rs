use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PluginInstanceId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BusId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AudioCallbackSeq(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SpikeIncidentId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PluginFormat {
    Vst3,
    Clap,
    Au,
    Lv2,
    InternalDsp,
    BuiltinSynth,
}

impl PluginFormat {
    pub fn code(self) -> u8 {
        match self {
            Self::Vst3 => 1,
            Self::Clap => 2,
            Self::Au => 3,
            Self::Lv2 => 4,
            Self::InternalDsp => 5,
            Self::BuiltinSynth => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3 插件",
            Self::Clap => "CLAP 插件",
            Self::Au => "Audio Unit 插件",
            Self::Lv2 => "LV2 插件",
            Self::InternalDsp => "内置 DSP 处理单元",
            Self::BuiltinSynth => "内置合成器",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ExecutionStage {
    InputCapture,
    MidiDispatch,
    PluginProcess,
    AutomationEval,
    SendRouting,
    BusSumming,
    MasterLimiter,
    OutputSubmit,
}

impl ExecutionStage {
    pub fn code(self) -> u8 {
        match self {
            Self::InputCapture => 1,
            Self::MidiDispatch => 2,
            Self::PluginProcess => 3,
            Self::AutomationEval => 4,
            Self::SendRouting => 5,
            Self::BusSumming => 6,
            Self::MasterLimiter => 7,
            Self::OutputSubmit => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InputCapture => "音频输入采集",
            Self::MidiDispatch => "MIDI 事件分发",
            Self::PluginProcess => "插件音频处理",
            Self::AutomationEval => "自动化曲线求值",
            Self::SendRouting => "发送与路由分发",
            Self::BusSumming => "总线混音合流",
            Self::MasterLimiter => "母带限幅处理",
            Self::OutputSubmit => "音频输出提交",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SpikeSeverity {
    Normal,
    Elevated,
    Warning,
    Critical,
    XrunDropout,
}

impl SpikeSeverity {
    pub fn rank(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Elevated => 1,
            Self::Warning => 2,
            Self::Critical => 3,
            Self::XrunDropout => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "轻度抬升",
            Self::Warning => "负载预警",
            Self::Critical => "严重尖峰",
            Self::XrunDropout => "欠载断音",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BlameCause {
    ExclusiveComputeSpike,
    DenormalFloatStall,
    LockContentionWait,
    HeapAllocationJitter,
    SimdFallbackPenalty,
    ParameterAutomationBurst,
    VoicePolyphonyBurst,
    ThreadPreemptionNoise,
    MultiPluginCompound,
}

impl BlameCause {
    pub fn code(self) -> u8 {
        match self {
            Self::ExclusiveComputeSpike => 1,
            Self::DenormalFloatStall => 2,
            Self::LockContentionWait => 3,
            Self::HeapAllocationJitter => 4,
            Self::SimdFallbackPenalty => 5,
            Self::ParameterAutomationBurst => 6,
            Self::VoicePolyphonyBurst => 7,
            Self::ThreadPreemptionNoise => 8,
            Self::MultiPluginCompound => 9,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExclusiveComputeSpike => "插件独占算力尖峰",
            Self::DenormalFloatStall => "非规格化浮点停顿",
            Self::LockContentionWait => "音频线程锁竞争等待",
            Self::HeapAllocationJitter => "实时回调堆分配抖动",
            Self::SimdFallbackPenalty => "SIMD 标量回退惩罚",
            Self::ParameterAutomationBurst => "参数自动化突发密集更新",
            Self::VoicePolyphonyBurst => "复音数突发激增",
            Self::ThreadPreemptionNoise => "操作系统线程抢占干扰",
            Self::MultiPluginCompound => "多插件叠加过载",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MitigationAction {
    MonitorOnly,
    SuggestOversamplingDownstep,
    SuggestFreezeTrack,
    EnableDenormalFlush,
    IncreaseBufferSize,
    IsolatePluginSandbox,
    AutoBypassRecommended,
}

impl MitigationAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MonitorOnly => "持续观察",
            Self::SuggestOversamplingDownstep => "建议降低插件过采样倍率",
            Self::SuggestFreezeTrack => "建议冻结所在轨道",
            Self::EnableDenormalFlush => "建议开启 FTZ/DAZ 非规格化清零保护",
            Self::IncreaseBufferSize => "建议适当增大音频缓冲帧数",
            Self::IsolatePluginSandbox => "建议将该插件隔离至独立沙盒进程",
            Self::AutoBypassRecommended => "建议触发自动旁路以防止持续断音",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OverflowPolicy {
    OverwriteOldest,
    FreezeOnFull,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BlameAttributionMode {
    InclusiveWallTime,
    ExclusiveSelfTime,
    BudgetOverrunDelta,
    WeightedHybrid,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProfilerError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidRingCapacity {
        capacity: usize,
    },
    InvalidIncidentCapacity {
        capacity: usize,
    },
    InvalidThresholdOrder {
        elevated_bps: u32,
        warning_bps: u32,
        critical_bps: u32,
        xrun_bps: u32,
    },
    InvalidBlameWeights {
        self_weight_bps: u32,
        overrun_weight_bps: u32,
        jitter_weight_bps: u32,
    },
    InvalidBaselineAlpha {
        alpha_bps: u32,
    },
    InvalidSpikeMultiplier {
        multiplier_bps: u32,
    },
    InvalidBypassThreshold {
        consecutive_spikes: u32,
    },
    DuplicatePluginRegistration {
        plugin_id: PluginInstanceId,
    },
    UnknownPluginInstance {
        plugin_id: PluginInstanceId,
    },
    InvalidPluginDescriptor {
        plugin_id: PluginInstanceId,
        reason_zh: String,
    },
    NonMonotonicCallbackSequence {
        min_next_seq: u64,
        actual_seq: u64,
    },
    InvalidCallbackBudget {
        callback_seq: AudioCallbackSeq,
        budget_ns: u64,
    },
    EmptyCallbackSpans {
        callback_seq: AudioCallbackSeq,
    },
    DuplicateSpanId {
        callback_seq: AudioCallbackSeq,
        span_id: u64,
    },
    InvalidSpanBounds {
        span_id: u64,
        start_offset_ns: u64,
        end_offset_ns: u64,
        total_callback_ns: u64,
    },
    InvalidParentSpan {
        span_id: u64,
        parent_span_id: u64,
        reason_zh: String,
    },
    RingFrozenFull {
        capacity: usize,
    },
    InvalidPercentile {
        percentile_bps: u32,
    },
    EmptyRingBuffer,
    AuditIntegrityMismatch {
        callback_seq: AudioCallbackSeq,
        reason_zh: String,
    },
}

impl ProfilerError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率无效：{} Hz，允许范围为 8000 至 384000 Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                format!(
                    "缓冲帧数无效：{} 帧，允许范围为 16 至 8192 帧",
                    buffer_frames
                )
            }
            Self::InvalidRingCapacity { capacity } => {
                format!(
                    "环形缓冲区容量无效：{}，必须为 8 至 65536 之间的 2 的幂",
                    capacity
                )
            }
            Self::InvalidIncidentCapacity { capacity } => {
                format!("尖峰事件保留上限无效：{}，允许范围为 1 至 16384", capacity)
            }
            Self::InvalidThresholdOrder {
                elevated_bps,
                warning_bps,
                critical_bps,
                xrun_bps,
            } => {
                format!(
                    "负载阈值顺序无效：轻度抬升 {}、预警 {}、严重 {}、断音 {} 必须严格递增且断音阈值至少为 10000 万分比",
                    elevated_bps, warning_bps, critical_bps, xrun_bps
                )
            }
            Self::InvalidBlameWeights {
                self_weight_bps,
                overrun_weight_bps,
                jitter_weight_bps,
            } => {
                format!(
                    "归责权重之和必须为 10000 万分比，当前为 独占 {} + 超基线增量 {} + 抖动异常 {}",
                    self_weight_bps, overrun_weight_bps, jitter_weight_bps
                )
            }
            Self::InvalidBaselineAlpha { alpha_bps } => {
                format!(
                    "基线指数平滑系数无效：{} 万分比，允许范围为 1 至 10000",
                    alpha_bps
                )
            }
            Self::InvalidSpikeMultiplier { multiplier_bps } => {
                format!(
                    "尖峰倍数阈值无效：{} 万分比，必须不小于 10000（即 1.0 倍）",
                    multiplier_bps
                )
            }
            Self::InvalidBypassThreshold { consecutive_spikes } => {
                format!(
                    "自动旁路连续尖峰阈值无效：{}，必须大于 0",
                    consecutive_spikes
                )
            }
            Self::DuplicatePluginRegistration { plugin_id } => {
                format!("插件实例编号 {} 已注册，禁止重复登记", plugin_id.0)
            }
            Self::UnknownPluginInstance { plugin_id } => {
                format!("未找到已注册的插件实例编号 {}", plugin_id.0)
            }
            Self::InvalidPluginDescriptor {
                plugin_id,
                reason_zh,
            } => {
                format!("插件实例 {} 描述信息无效：{}", plugin_id.0, reason_zh)
            }
            Self::NonMonotonicCallbackSequence {
                min_next_seq,
                actual_seq,
            } => {
                format!(
                    "音频回调序号非单调递增：要求不小于 {}，实际收到 {}",
                    min_next_seq, actual_seq
                )
            }
            Self::InvalidCallbackBudget {
                callback_seq,
                budget_ns,
            } => {
                format!(
                    "音频回调 {} 的时间预算无效：{} 纳秒，必须大于 0",
                    callback_seq.0, budget_ns
                )
            }
            Self::EmptyCallbackSpans { callback_seq } => {
                format!("音频回调 {} 缺少耗时片段记录，无法执行剖析", callback_seq.0)
            }
            Self::DuplicateSpanId {
                callback_seq,
                span_id,
            } => {
                format!(
                    "音频回调 {} 中存在重复的耗时片段编号 {}",
                    callback_seq.0, span_id
                )
            }
            Self::InvalidSpanBounds {
                span_id,
                start_offset_ns,
                end_offset_ns,
                total_callback_ns,
            } => {
                format!(
                    "耗时片段 {} 边界非法：起始 {} 纳秒、结束 {} 纳秒、回调总耗时 {} 纳秒",
                    span_id, start_offset_ns, end_offset_ns, total_callback_ns
                )
            }
            Self::InvalidParentSpan {
                span_id,
                parent_span_id,
                reason_zh,
            } => {
                format!(
                    "耗时片段 {} 引用父片段 {} 非法：{}",
                    span_id, parent_span_id, reason_zh
                )
            }
            Self::RingFrozenFull { capacity } => {
                format!(
                    "环形剖析缓冲区已满（容量 {}）且处于冻结保留模式，拒绝继续写入",
                    capacity
                )
            }
            Self::InvalidPercentile { percentile_bps } => {
                format!(
                    "分位数参数无效：{} 万分比，允许范围为 1 至 10000",
                    percentile_bps
                )
            }
            Self::EmptyRingBuffer => "环形剖析缓冲区为空，暂无可统计的音频回调记录".to_string(),
            Self::AuditIntegrityMismatch {
                callback_seq,
                reason_zh,
            } => {
                format!(
                    "音频回调 {} 的完整性审计校验失败：{}",
                    callback_seq.0, reason_zh
                )
            }
        }
    }
}

impl fmt::Display for ProfilerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for ProfilerError {}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProfilerConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub ring_capacity: usize,
    pub max_incident_records: usize,
    pub overflow_policy: OverflowPolicy,
    pub elevated_load_bps: u32,
    pub warning_load_bps: u32,
    pub critical_load_bps: u32,
    pub xrun_load_bps: u32,
    pub spike_baseline_multiplier_bps: u32,
    pub baseline_ewma_alpha_bps: u32,
    pub attribution_mode: BlameAttributionMode,
    pub self_time_weight_bps: u32,
    pub overrun_delta_weight_bps: u32,
    pub jitter_weight_bps: u32,
    pub consecutive_spikes_for_bypass: u32,
    pub voice_burst_threshold: u16,
    pub automation_burst_threshold: u16,
}

impl ProfilerConfig {
    pub fn studio_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 256,
            ring_capacity: 1024,
            max_incident_records: 256,
            overflow_policy: OverflowPolicy::OverwriteOldest,
            elevated_load_bps: 6_000,
            warning_load_bps: 7_800,
            critical_load_bps: 9_200,
            xrun_load_bps: 10_000,
            spike_baseline_multiplier_bps: 22_000,
            baseline_ewma_alpha_bps: 1_250,
            attribution_mode: BlameAttributionMode::WeightedHybrid,
            self_time_weight_bps: 5_000,
            overrun_delta_weight_bps: 3_500,
            jitter_weight_bps: 1_500,
            consecutive_spikes_for_bypass: 3,
            voice_burst_threshold: 64,
            automation_burst_threshold: 32,
        }
    }

    pub fn live_ultra_low_latency() -> Self {
        Self {
            sample_rate_hz: 96_000,
            buffer_frames: 64,
            ring_capacity: 2048,
            max_incident_records: 512,
            overflow_policy: OverflowPolicy::OverwriteOldest,
            elevated_load_bps: 5_000,
            warning_load_bps: 7_000,
            critical_load_bps: 8_500,
            xrun_load_bps: 10_000,
            spike_baseline_multiplier_bps: 18_000,
            baseline_ewma_alpha_bps: 2_000,
            attribution_mode: BlameAttributionMode::WeightedHybrid,
            self_time_weight_bps: 4_500,
            overrun_delta_weight_bps: 4_000,
            jitter_weight_bps: 1_500,
            consecutive_spikes_for_bypass: 2,
            voice_burst_threshold: 48,
            automation_burst_threshold: 24,
        }
    }

    pub fn offline_forensic_freeze() -> Self {
        Self {
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            ring_capacity: 512,
            max_incident_records: 512,
            overflow_policy: OverflowPolicy::FreezeOnFull,
            elevated_load_bps: 6_500,
            warning_load_bps: 8_000,
            critical_load_bps: 9_500,
            xrun_load_bps: 10_000,
            spike_baseline_multiplier_bps: 20_000,
            baseline_ewma_alpha_bps: 1_000,
            attribution_mode: BlameAttributionMode::BudgetOverrunDelta,
            self_time_weight_bps: 5_000,
            overrun_delta_weight_bps: 3_500,
            jitter_weight_bps: 1_500,
            consecutive_spikes_for_bypass: 4,
            voice_burst_threshold: 96,
            automation_burst_threshold: 48,
        }
    }

    pub fn budget_ns(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let numerator = (self.buffer_frames as u128).saturating_mul(1_000_000_000u128);
        (numerator / (self.sample_rate_hz as u128)) as u64
    }

    pub fn validate(&self) -> Result<(), ProfilerError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(ProfilerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(16..=8_192).contains(&self.buffer_frames) {
            return Err(ProfilerError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if !(8..=65_536).contains(&self.ring_capacity) || !self.ring_capacity.is_power_of_two() {
            return Err(ProfilerError::InvalidRingCapacity {
                capacity: self.ring_capacity,
            });
        }
        if !(1..=16_384).contains(&self.max_incident_records) {
            return Err(ProfilerError::InvalidIncidentCapacity {
                capacity: self.max_incident_records,
            });
        }
        if self.elevated_load_bps == 0
            || !(self.elevated_load_bps < self.warning_load_bps
                && self.warning_load_bps < self.critical_load_bps
                && self.critical_load_bps < self.xrun_load_bps)
            || self.xrun_load_bps < 10_000
        {
            return Err(ProfilerError::InvalidThresholdOrder {
                elevated_bps: self.elevated_load_bps,
                warning_bps: self.warning_load_bps,
                critical_bps: self.critical_load_bps,
                xrun_bps: self.xrun_load_bps,
            });
        }
        let weight_sum = self
            .self_time_weight_bps
            .saturating_add(self.overrun_delta_weight_bps)
            .saturating_add(self.jitter_weight_bps);
        if weight_sum != 10_000 {
            return Err(ProfilerError::InvalidBlameWeights {
                self_weight_bps: self.self_time_weight_bps,
                overrun_weight_bps: self.overrun_delta_weight_bps,
                jitter_weight_bps: self.jitter_weight_bps,
            });
        }
        if !(1..=10_000).contains(&self.baseline_ewma_alpha_bps) {
            return Err(ProfilerError::InvalidBaselineAlpha {
                alpha_bps: self.baseline_ewma_alpha_bps,
            });
        }
        if self.spike_baseline_multiplier_bps < 10_000 {
            return Err(ProfilerError::InvalidSpikeMultiplier {
                multiplier_bps: self.spike_baseline_multiplier_bps,
            });
        }
        if self.consecutive_spikes_for_bypass == 0 {
            return Err(ProfilerError::InvalidBypassThreshold {
                consecutive_spikes: self.consecutive_spikes_for_bypass,
            });
        }
        Ok(())
    }

    pub fn classify_severity(&self, load_bps: u32) -> SpikeSeverity {
        if load_bps >= self.xrun_load_bps {
            SpikeSeverity::XrunDropout
        } else if load_bps >= self.critical_load_bps {
            SpikeSeverity::Critical
        } else if load_bps >= self.warning_load_bps {
            SpikeSeverity::Warning
        } else if load_bps >= self.elevated_load_bps {
            SpikeSeverity::Elevated
        } else {
            SpikeSeverity::Normal
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginDescriptor {
    pub plugin_id: PluginInstanceId,
    pub track_id: TrackId,
    pub bus_id: Option<BusId>,
    pub display_name: String,
    pub vendor_name: String,
    pub format: PluginFormat,
    pub reported_latency_samples: u32,
    pub supports_denormal_flush: bool,
    pub sandboxed: bool,
    pub oversampling_factor: u8,
}

impl PluginDescriptor {
    pub fn validate(&self) -> Result<(), ProfilerError> {
        if self.display_name.trim().is_empty() {
            return Err(ProfilerError::InvalidPluginDescriptor {
                plugin_id: self.plugin_id,
                reason_zh: "插件名称不能为空".to_string(),
            });
        }
        if self.vendor_name.trim().is_empty() {
            return Err(ProfilerError::InvalidPluginDescriptor {
                plugin_id: self.plugin_id,
                reason_zh: "插件厂商名称不能为空".to_string(),
            });
        }
        if self.oversampling_factor == 0 || !self.oversampling_factor.is_power_of_two() {
            return Err(ProfilerError::InvalidPluginDescriptor {
                plugin_id: self.plugin_id,
                reason_zh: "过采样倍率必须为正整数且为 2 的幂".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StageSpanRecord {
    pub span_id: u64,
    pub parent_span_id: Option<u64>,
    pub stage: ExecutionStage,
    pub plugin_id: Option<PluginInstanceId>,
    pub track_id: Option<TrackId>,
    pub start_offset_ns: u64,
    pub end_offset_ns: u64,
    pub lock_wait_ns: u64,
    pub alloc_count: u32,
    pub denormal_detected: bool,
    pub simd_fallback_triggered: bool,
    pub active_voices: u16,
    pub automation_events: u16,
}

impl StageSpanRecord {
    pub fn inclusive_ns(&self) -> u64 {
        self.end_offset_ns.saturating_sub(self.start_offset_ns)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AudioCallbackFrame {
    pub seq: AudioCallbackSeq,
    pub timestamp_ns: u64,
    pub total_callback_ns: u64,
    pub budget_ns_override: Option<u64>,
    pub os_preemption_ns: u64,
    pub spans: Vec<StageSpanRecord>,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct PluginAnomalyFlags {
    pub lock_wait_ns: u64,
    pub alloc_count: u32,
    pub denormal_detected: bool,
    pub simd_fallback_triggered: bool,
    pub peak_voices: u16,
    pub automation_events: u16,
}

impl PluginAnomalyFlags {
    pub fn merge_from_span(&mut self, span: &StageSpanRecord) {
        self.lock_wait_ns = self.lock_wait_ns.saturating_add(span.lock_wait_ns);
        self.alloc_count = self.alloc_count.saturating_add(span.alloc_count);
        if span.denormal_detected {
            self.denormal_detected = true;
        }
        if span.simd_fallback_triggered {
            self.simd_fallback_triggered = true;
        }
        if span.active_voices > self.peak_voices {
            self.peak_voices = span.active_voices;
        }
        self.automation_events = self
            .automation_events
            .saturating_add(span.automation_events);
    }

    pub fn jitter_penalty_score(&self, cfg: &ProfilerConfig) -> u64 {
        let mut penalty = 0u64;
        if self.lock_wait_ns > 0 {
            penalty = penalty.saturating_add(self.lock_wait_ns.saturating_mul(2));
        }
        if self.alloc_count > 0 {
            penalty = penalty.saturating_add((self.alloc_count as u64).saturating_mul(25_000));
        }
        if self.denormal_detected {
            penalty = penalty.saturating_add(80_000);
        }
        if self.simd_fallback_triggered {
            penalty = penalty.saturating_add(40_000);
        }
        if self.peak_voices >= cfg.voice_burst_threshold {
            penalty = penalty.saturating_add(30_000);
        }
        if self.automation_events >= cfg.automation_burst_threshold {
            penalty = penalty.saturating_add(20_000);
        }
        penalty
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CallbackProfileEntry {
    pub seq: AudioCallbackSeq,
    pub timestamp_ns: u64,
    pub total_callback_ns: u64,
    pub budget_ns: u64,
    pub load_bps: u32,
    pub severity: SpikeSeverity,
    pub xrun_occurred: bool,
    pub os_preemption_ns: u64,
    pub stage_exclusive_ns: BTreeMap<ExecutionStage, u64>,
    pub plugin_exclusive_ns: BTreeMap<PluginInstanceId, u64>,
    pub plugin_inclusive_ns: BTreeMap<PluginInstanceId, u64>,
    pub plugin_anomalies: BTreeMap<PluginInstanceId, PluginAnomalyFlags>,
    pub unattributed_ns: u64,
    pub fingerprint_fnv1a: u64,
}

impl CallbackProfileEntry {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        hash = fnv1a_update_u64(hash, self.seq.0);
        hash = fnv1a_update_u64(hash, self.timestamp_ns);
        hash = fnv1a_update_u64(hash, self.total_callback_ns);
        hash = fnv1a_update_u64(hash, self.budget_ns);
        hash = fnv1a_update_u64(hash, self.load_bps as u64);
        hash = fnv1a_update_u64(hash, self.severity.rank() as u64);
        hash = fnv1a_update_u64(hash, if self.xrun_occurred { 1 } else { 0 });
        hash = fnv1a_update_u64(hash, self.os_preemption_ns);
        hash = fnv1a_update_u64(hash, self.unattributed_ns);
        for (stage, ns) in &self.stage_exclusive_ns {
            hash = fnv1a_update_u64(hash, stage.code() as u64);
            hash = fnv1a_update_u64(hash, *ns);
        }
        for (plugin_id, ns) in &self.plugin_exclusive_ns {
            hash = fnv1a_update_u64(hash, plugin_id.0);
            hash = fnv1a_update_u64(hash, *ns);
        }
        for (plugin_id, ns) in &self.plugin_inclusive_ns {
            hash = fnv1a_update_u64(hash, plugin_id.0 ^ 0x5a5a_5a5a_5a5a_5a5au64);
            hash = fnv1a_update_u64(hash, *ns);
        }
        hash
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CpuSpikeRingBuffer {
    slots: Vec<Option<CallbackProfileEntry>>,
    capacity: usize,
    mask: usize,
    write_cursor: u64,
    retained_len: usize,
    dropped_oldest_count: u64,
    overflow_policy: OverflowPolicy,
    frozen: bool,
}

impl CpuSpikeRingBuffer {
    pub fn new(capacity: usize, overflow_policy: OverflowPolicy) -> Result<Self, ProfilerError> {
        if !(8..=65_536).contains(&capacity) || !capacity.is_power_of_two() {
            return Err(ProfilerError::InvalidRingCapacity { capacity });
        }
        Ok(Self {
            slots: vec![None; capacity],
            capacity,
            mask: capacity - 1,
            write_cursor: 0,
            retained_len: 0,
            dropped_oldest_count: 0,
            overflow_policy,
            frozen: false,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.retained_len
    }

    pub fn is_empty(&self) -> bool {
        self.retained_len == 0
    }

    pub fn is_full(&self) -> bool {
        self.retained_len == self.capacity
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    pub fn total_written(&self) -> u64 {
        self.write_cursor
    }

    pub fn dropped_oldest_count(&self) -> u64 {
        self.dropped_oldest_count
    }

    pub fn push(&mut self, entry: CallbackProfileEntry) -> Result<bool, ProfilerError> {
        if self.frozen {
            return Err(ProfilerError::RingFrozenFull {
                capacity: self.capacity,
            });
        }
        let mut overwrote = false;
        if self.retained_len == self.capacity {
            match self.overflow_policy {
                OverflowPolicy::OverwriteOldest => {
                    overwrote = true;
                    self.dropped_oldest_count = self.dropped_oldest_count.saturating_add(1);
                }
                OverflowPolicy::FreezeOnFull => {
                    self.frozen = true;
                    return Err(ProfilerError::RingFrozenFull {
                        capacity: self.capacity,
                    });
                }
            }
        } else {
            self.retained_len += 1;
        }
        let slot_index = (self.write_cursor as usize) & self.mask;
        self.slots[slot_index] = Some(entry);
        self.write_cursor = self.write_cursor.saturating_add(1);
        if self.retained_len == self.capacity
            && self.overflow_policy == OverflowPolicy::FreezeOnFull
        {
            self.frozen = true;
        }
        Ok(overwrote)
    }

    pub fn latest(&self) -> Option<&CallbackProfileEntry> {
        if self.retained_len == 0 || self.write_cursor == 0 {
            return None;
        }
        let slot_index = ((self.write_cursor - 1) as usize) & self.mask;
        self.slots[slot_index].as_ref()
    }

    pub fn chronological_entries(&self) -> Vec<&CallbackProfileEntry> {
        let mut out = Vec::with_capacity(self.retained_len);
        if self.retained_len == 0 {
            return out;
        }
        let start_cursor = self.write_cursor.saturating_sub(self.retained_len as u64);
        for offset in 0..self.retained_len {
            let cursor = start_cursor.saturating_add(offset as u64);
            let slot_index = (cursor as usize) & self.mask;
            if let Some(entry) = self.slots[slot_index].as_ref() {
                out.push(entry);
            }
        }
        out
    }

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.write_cursor = 0;
        self.retained_len = 0;
        self.dropped_oldest_count = 0;
        self.frozen = false;
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginBaselineState {
    pub plugin_id: PluginInstanceId,
    pub sample_count: u64,
    pub ewma_exclusive_ns: u64,
    pub ewma_abs_dev_ns: u64,
    pub peak_exclusive_ns: u64,
    pub total_exclusive_ns: u128,
    pub spike_hit_count: u64,
    pub consecutive_spike_count: u32,
    pub max_consecutive_spike_count: u32,
    pub xrun_involvement_count: u64,
    pub total_blame_bps_accum: u64,
    pub lock_wait_total_ns: u64,
    pub alloc_event_total: u64,
    pub denormal_hit_count: u64,
    pub simd_fallback_hit_count: u64,
}

impl PluginBaselineState {
    pub fn new(plugin_id: PluginInstanceId) -> Self {
        Self {
            plugin_id,
            sample_count: 0,
            ewma_exclusive_ns: 0,
            ewma_abs_dev_ns: 0,
            peak_exclusive_ns: 0,
            total_exclusive_ns: 0,
            spike_hit_count: 0,
            consecutive_spike_count: 0,
            max_consecutive_spike_count: 0,
            xrun_involvement_count: 0,
            total_blame_bps_accum: 0,
            lock_wait_total_ns: 0,
            alloc_event_total: 0,
            denormal_hit_count: 0,
            simd_fallback_hit_count: 0,
        }
    }

    pub fn mean_exclusive_ns(&self) -> u64 {
        if self.sample_count == 0 {
            return 0;
        }
        (self.total_exclusive_ns / (self.sample_count as u128)) as u64
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginBlameShare {
    pub plugin_id: PluginInstanceId,
    pub track_id: TrackId,
    pub display_name: String,
    pub blame_bps: u32,
    pub exclusive_ns: u64,
    pub inclusive_ns: u64,
    pub baseline_ewma_ns: u64,
    pub overrun_delta_ns: u64,
    pub primary_cause: BlameCause,
    pub recommended_action: MitigationAction,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SpikeIncidentReport {
    pub incident_id: SpikeIncidentId,
    pub callback_seq: AudioCallbackSeq,
    pub timestamp_ns: u64,
    pub severity: SpikeSeverity,
    pub total_callback_ns: u64,
    pub budget_ns: u64,
    pub load_bps: u32,
    pub os_preemption_ns: u64,
    pub os_preemption_bps: u32,
    pub dominant_cause: BlameCause,
    pub blamed_plugins: Vec<PluginBlameShare>,
    pub diagnostic_summary_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CallbackIngestOutcome {
    pub callback_seq: AudioCallbackSeq,
    pub load_bps: u32,
    pub severity: SpikeSeverity,
    pub xrun_occurred: bool,
    pub overwrote_oldest: bool,
    pub incident_id: Option<SpikeIncidentId>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LoadPercentileSummary {
    pub sample_count: usize,
    pub min_load_bps: u32,
    pub p50_load_bps: u32,
    pub p90_load_bps: u32,
    pub p95_load_bps: u32,
    pub p99_load_bps: u32,
    pub max_load_bps: u32,
    pub mean_load_bps: u32,
    pub xrun_count: usize,
    pub xrun_rate_bps: u32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginBlameSummary {
    pub plugin_id: PluginInstanceId,
    pub track_id: TrackId,
    pub display_name: String,
    pub format: PluginFormat,
    pub sample_count: u64,
    pub mean_exclusive_ns: u64,
    pub ewma_exclusive_ns: u64,
    pub peak_exclusive_ns: u64,
    pub spike_hit_count: u64,
    pub max_consecutive_spike_count: u32,
    pub xrun_involvement_count: u64,
    pub total_blame_bps_accum: u64,
    pub recommended_action: MitigationAction,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TrackCpuSummary {
    pub track_id: TrackId,
    pub plugin_ids: BTreeSet<PluginInstanceId>,
    pub total_exclusive_ns: u128,
    pub peak_callback_exclusive_ns: u64,
    pub spike_callback_count: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StageCpuSummary {
    pub stage: ExecutionStage,
    pub total_exclusive_ns: u128,
    pub share_bps: u32,
    pub peak_exclusive_ns: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProfilerAuditReport {
    pub ring_entries_checked: usize,
    pub incident_records_checked: usize,
    pub registered_plugins: usize,
    pub dropped_oldest_count: u64,
    pub snapshot_fingerprint_fnv1a: u64,
}

#[derive(Clone, Debug)]
pub struct AudioCpuSpikeProfiler {
    config: ProfilerConfig,
    ring: CpuSpikeRingBuffer,
    plugins: BTreeMap<PluginInstanceId, PluginDescriptor>,
    baselines: BTreeMap<PluginInstanceId, PluginBaselineState>,
    incidents: BTreeMap<SpikeIncidentId, SpikeIncidentReport>,
    next_incident_id: u64,
    last_callback_seq: Option<u64>,
}

impl AudioCpuSpikeProfiler {
    pub fn new(config: ProfilerConfig) -> Result<Self, ProfilerError> {
        config.validate()?;
        let ring = CpuSpikeRingBuffer::new(config.ring_capacity, config.overflow_policy)?;
        Ok(Self {
            config,
            ring,
            plugins: BTreeMap::new(),
            baselines: BTreeMap::new(),
            incidents: BTreeMap::new(),
            next_incident_id: 1,
            last_callback_seq: None,
        })
    }

    pub fn config(&self) -> &ProfilerConfig {
        &self.config
    }

    pub fn ring(&self) -> &CpuSpikeRingBuffer {
        &self.ring
    }

    pub fn register_plugin(&mut self, descriptor: PluginDescriptor) -> Result<(), ProfilerError> {
        descriptor.validate()?;
        if self.plugins.contains_key(&descriptor.plugin_id) {
            return Err(ProfilerError::DuplicatePluginRegistration {
                plugin_id: descriptor.plugin_id,
            });
        }
        let plugin_id = descriptor.plugin_id;
        self.plugins.insert(plugin_id, descriptor);
        self.baselines
            .insert(plugin_id, PluginBaselineState::new(plugin_id));
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: PluginInstanceId) -> Result<(), ProfilerError> {
        if self.plugins.remove(&plugin_id).is_none() {
            return Err(ProfilerError::UnknownPluginInstance { plugin_id });
        }
        self.baselines.remove(&plugin_id);
        Ok(())
    }

    pub fn plugin_descriptor(&self, plugin_id: PluginInstanceId) -> Option<&PluginDescriptor> {
        self.plugins.get(&plugin_id)
    }

    pub fn plugin_baseline(&self, plugin_id: PluginInstanceId) -> Option<&PluginBaselineState> {
        self.baselines.get(&plugin_id)
    }

    pub fn incidents(&self) -> &BTreeMap<SpikeIncidentId, SpikeIncidentReport> {
        &self.incidents
    }

    pub fn record_callback(
        &mut self,
        frame: AudioCallbackFrame,
    ) -> Result<CallbackIngestOutcome, ProfilerError> {
        if self.ring.is_frozen() {
            return Err(ProfilerError::RingFrozenFull {
                capacity: self.ring.capacity(),
            });
        }
        if let Some(prev_seq) = self.last_callback_seq {
            let min_next_seq = prev_seq.saturating_add(1);
            if frame.seq.0 < min_next_seq {
                return Err(ProfilerError::NonMonotonicCallbackSequence {
                    min_next_seq,
                    actual_seq: frame.seq.0,
                });
            }
        }
        let budget_ns = match frame.budget_ns_override {
            Some(v) => v,
            None => self.config.budget_ns(),
        };
        if budget_ns == 0 {
            return Err(ProfilerError::InvalidCallbackBudget {
                callback_seq: frame.seq,
                budget_ns,
            });
        }
        if frame.spans.is_empty() {
            return Err(ProfilerError::EmptyCallbackSpans {
                callback_seq: frame.seq,
            });
        }

        let span_by_id = self.validate_spans(&frame)?;
        let direct_children_ns = compute_direct_children_ns(&frame.spans);

        let mut stage_exclusive_ns: BTreeMap<ExecutionStage, u64> = BTreeMap::new();
        let mut plugin_exclusive_ns: BTreeMap<PluginInstanceId, u64> = BTreeMap::new();
        let mut plugin_inclusive_ns: BTreeMap<PluginInstanceId, u64> = BTreeMap::new();
        let mut plugin_anomalies: BTreeMap<PluginInstanceId, PluginAnomalyFlags> = BTreeMap::new();
        let mut attributed_total_ns = 0u64;

        for span in &frame.spans {
            let inclusive = span.inclusive_ns();
            let children_sum = direct_children_ns
                .get(&span.span_id)
                .copied()
                .map_or(0, |v| v);
            let exclusive = inclusive.saturating_sub(children_sum);
            attributed_total_ns = attributed_total_ns.saturating_add(exclusive);

            let stage_acc = stage_exclusive_ns.entry(span.stage).or_insert(0);
            *stage_acc = stage_acc.saturating_add(exclusive);

            if let Some(plugin_id) = span.plugin_id {
                let excl_acc = plugin_exclusive_ns.entry(plugin_id).or_insert(0);
                *excl_acc = excl_acc.saturating_add(exclusive);

                let incl_acc = plugin_inclusive_ns.entry(plugin_id).or_insert(0);
                *incl_acc = incl_acc.saturating_add(inclusive);

                let flags = plugin_anomalies.entry(plugin_id).or_default();
                flags.merge_from_span(span);
            }
        }

        let _ = span_by_id;

        let load_bps = compute_ratio_bps(frame.total_callback_ns, budget_ns);
        let severity = self.config.classify_severity(load_bps);
        let xrun_occurred = severity == SpikeSeverity::XrunDropout;
        let accounted_with_os = attributed_total_ns.saturating_add(frame.os_preemption_ns);
        let unattributed_ns = frame.total_callback_ns.saturating_sub(accounted_with_os);

        let mut incident_id_out = None;
        let mut blamed_map: BTreeMap<PluginInstanceId, u32> = BTreeMap::new();

        if severity.rank() >= SpikeSeverity::Warning.rank() {
            let report = self.build_spike_incident(
                &frame,
                budget_ns,
                load_bps,
                severity,
                &plugin_exclusive_ns,
                &plugin_inclusive_ns,
                &plugin_anomalies,
            );
            for share in &report.blamed_plugins {
                blamed_map.insert(share.plugin_id, share.blame_bps);
            }
            let assigned_id = report.incident_id;
            self.push_incident(report);
            incident_id_out = Some(assigned_id);
        }

        self.update_baselines(
            severity,
            xrun_occurred,
            &plugin_exclusive_ns,
            &plugin_anomalies,
            &blamed_map,
        );

        let mut entry = CallbackProfileEntry {
            seq: frame.seq,
            timestamp_ns: frame.timestamp_ns,
            total_callback_ns: frame.total_callback_ns,
            budget_ns,
            load_bps,
            severity,
            xrun_occurred,
            os_preemption_ns: frame.os_preemption_ns,
            stage_exclusive_ns,
            plugin_exclusive_ns,
            plugin_inclusive_ns,
            plugin_anomalies,
            unattributed_ns,
            fingerprint_fnv1a: 0,
        };
        entry.fingerprint_fnv1a = entry.compute_fingerprint();

        let overwrote_oldest = self.ring.push(entry)?;
        self.last_callback_seq = Some(frame.seq.0);

        Ok(CallbackIngestOutcome {
            callback_seq: frame.seq,
            load_bps,
            severity,
            xrun_occurred,
            overwrote_oldest,
            incident_id: incident_id_out,
        })
    }

    pub fn compute_load_percentiles(&self) -> Result<LoadPercentileSummary, ProfilerError> {
        let entries = self.ring.chronological_entries();
        if entries.is_empty() {
            return Err(ProfilerError::EmptyRingBuffer);
        }
        let mut loads: Vec<u32> = entries.iter().map(|e| e.load_bps).collect();
        loads.sort_unstable();
        let count = loads.len();
        let sum: u128 = loads.iter().map(|v| *v as u128).sum();
        let mean_load_bps = (sum / (count as u128)) as u32;
        let xrun_count = entries.iter().filter(|e| e.xrun_occurred).count();
        let xrun_rate_bps = compute_ratio_bps(xrun_count as u64, count as u64);

        Ok(LoadPercentileSummary {
            sample_count: count,
            min_load_bps: loads[0],
            p50_load_bps: pick_sorted_percentile(&loads, 5_000)?,
            p90_load_bps: pick_sorted_percentile(&loads, 9_000)?,
            p95_load_bps: pick_sorted_percentile(&loads, 9_500)?,
            p99_load_bps: pick_sorted_percentile(&loads, 9_900)?,
            max_load_bps: loads[count - 1],
            mean_load_bps,
            xrun_count,
            xrun_rate_bps,
        })
    }

    pub fn query_load_percentile(&self, percentile_bps: u32) -> Result<u32, ProfilerError> {
        if !(1..=10_000).contains(&percentile_bps) {
            return Err(ProfilerError::InvalidPercentile { percentile_bps });
        }
        let entries = self.ring.chronological_entries();
        if entries.is_empty() {
            return Err(ProfilerError::EmptyRingBuffer);
        }
        let mut loads: Vec<u32> = entries.iter().map(|e| e.load_bps).collect();
        loads.sort_unstable();
        pick_sorted_percentile(&loads, percentile_bps)
    }

    pub fn compute_plugin_blame_leaderboard(&self, top_n: usize) -> Vec<PluginBlameSummary> {
        let mut rows: Vec<PluginBlameSummary> = Vec::with_capacity(self.plugins.len());
        for (plugin_id, desc) in &self.plugins {
            if let Some(state) = self.baselines.get(plugin_id) {
                let action = recommend_plugin_mitigation_from_baseline(desc, state, &self.config);
                rows.push(PluginBlameSummary {
                    plugin_id: *plugin_id,
                    track_id: desc.track_id,
                    display_name: desc.display_name.clone(),
                    format: desc.format,
                    sample_count: state.sample_count,
                    mean_exclusive_ns: state.mean_exclusive_ns(),
                    ewma_exclusive_ns: state.ewma_exclusive_ns,
                    peak_exclusive_ns: state.peak_exclusive_ns,
                    spike_hit_count: state.spike_hit_count,
                    max_consecutive_spike_count: state.max_consecutive_spike_count,
                    xrun_involvement_count: state.xrun_involvement_count,
                    total_blame_bps_accum: state.total_blame_bps_accum,
                    recommended_action: action,
                });
            }
        }
        rows.sort_by(|a, b| {
            b.total_blame_bps_accum
                .cmp(&a.total_blame_bps_accum)
                .then_with(|| b.xrun_involvement_count.cmp(&a.xrun_involvement_count))
                .then_with(|| b.peak_exclusive_ns.cmp(&a.peak_exclusive_ns))
                .then_with(|| a.plugin_id.cmp(&b.plugin_id))
        });
        if top_n < rows.len() {
            rows.truncate(top_n);
        }
        rows
    }

    pub fn compute_track_cpu_breakdown(&self) -> BTreeMap<TrackId, TrackCpuSummary> {
        let mut out: BTreeMap<TrackId, TrackCpuSummary> = BTreeMap::new();
        for entry in self.ring.chronological_entries() {
            let mut per_callback_track_ns: BTreeMap<TrackId, u64> = BTreeMap::new();
            for (plugin_id, excl_ns) in &entry.plugin_exclusive_ns {
                if let Some(desc) = self.plugins.get(plugin_id) {
                    let track_entry = out.entry(desc.track_id).or_insert_with(|| TrackCpuSummary {
                        track_id: desc.track_id,
                        plugin_ids: BTreeSet::new(),
                        total_exclusive_ns: 0,
                        peak_callback_exclusive_ns: 0,
                        spike_callback_count: 0,
                    });
                    track_entry.plugin_ids.insert(*plugin_id);
                    track_entry.total_exclusive_ns = track_entry
                        .total_exclusive_ns
                        .saturating_add(*excl_ns as u128);
                    let cb_acc = per_callback_track_ns.entry(desc.track_id).or_insert(0);
                    *cb_acc = cb_acc.saturating_add(*excl_ns);
                }
            }
            for (track_id, cb_ns) in per_callback_track_ns {
                if let Some(track_entry) = out.get_mut(&track_id) {
                    if cb_ns > track_entry.peak_callback_exclusive_ns {
                        track_entry.peak_callback_exclusive_ns = cb_ns;
                    }
                    if entry.severity.rank() >= SpikeSeverity::Warning.rank() {
                        track_entry.spike_callback_count =
                            track_entry.spike_callback_count.saturating_add(1);
                    }
                }
            }
        }
        out
    }

    pub fn compute_stage_breakdown(&self) -> BTreeMap<ExecutionStage, StageCpuSummary> {
        let mut totals: BTreeMap<ExecutionStage, (u128, u64)> = BTreeMap::new();
        let mut grand_total = 0u128;
        for entry in self.ring.chronological_entries() {
            for (stage, ns) in &entry.stage_exclusive_ns {
                let acc = totals.entry(*stage).or_insert((0, 0));
                acc.0 = acc.0.saturating_add(*ns as u128);
                if *ns > acc.1 {
                    acc.1 = *ns;
                }
                grand_total = grand_total.saturating_add(*ns as u128);
            }
        }
        let mut out = BTreeMap::new();
        for (stage, (total_exclusive_ns, peak_exclusive_ns)) in totals {
            let share_bps = if grand_total == 0 {
                0
            } else {
                let scaled = total_exclusive_ns.saturating_mul(10_000u128) / grand_total;
                if scaled > u32::MAX as u128 {
                    u32::MAX
                } else {
                    scaled as u32
                }
            };
            out.insert(
                stage,
                StageCpuSummary {
                    stage,
                    total_exclusive_ns,
                    share_bps,
                    peak_exclusive_ns,
                },
            );
        }
        out
    }

    pub fn query_incidents_by_severity(
        &self,
        min_severity: SpikeSeverity,
    ) -> Vec<&SpikeIncidentReport> {
        self.incidents
            .values()
            .filter(|inc| inc.severity.rank() >= min_severity.rank())
            .collect()
    }

    pub fn query_incidents_for_plugin(
        &self,
        plugin_id: PluginInstanceId,
    ) -> Vec<&SpikeIncidentReport> {
        self.incidents
            .values()
            .filter(|inc| inc.blamed_plugins.iter().any(|b| b.plugin_id == plugin_id))
            .collect()
    }

    pub fn verify_ring_integrity(&self) -> Result<ProfilerAuditReport, ProfilerError> {
        let entries = self.ring.chronological_entries();
        let mut prev_seq: Option<u64> = None;
        let mut snapshot_hash = 0xcbf29ce484222325u64;

        for entry in &entries {
            if let Some(prev) = prev_seq {
                if entry.seq.0 <= prev {
                    return Err(ProfilerError::AuditIntegrityMismatch {
                        callback_seq: entry.seq,
                        reason_zh: "环形缓冲区内回调序号未严格单调递增".to_string(),
                    });
                }
            }
            prev_seq = Some(entry.seq.0);

            let recalc_load = compute_ratio_bps(entry.total_callback_ns, entry.budget_ns);
            if recalc_load != entry.load_bps {
                return Err(ProfilerError::AuditIntegrityMismatch {
                    callback_seq: entry.seq,
                    reason_zh: "负载万分比与回调耗时/预算比值不一致".to_string(),
                });
            }

            let recalc_fp = entry.compute_fingerprint();
            if recalc_fp != entry.fingerprint_fnv1a {
                return Err(ProfilerError::AuditIntegrityMismatch {
                    callback_seq: entry.seq,
                    reason_zh: "条目的 FNV-1a 校验指纹与内容不匹配".to_string(),
                });
            }

            snapshot_hash = fnv1a_update_u64(snapshot_hash, entry.fingerprint_fnv1a);
        }

        for (id, inc) in &self.incidents {
            snapshot_hash = fnv1a_update_u64(snapshot_hash, id.0);
            snapshot_hash = fnv1a_update_u64(snapshot_hash, inc.callback_seq.0);
            snapshot_hash = fnv1a_update_u64(snapshot_hash, inc.dominant_cause.code() as u64);
        }

        Ok(ProfilerAuditReport {
            ring_entries_checked: entries.len(),
            incident_records_checked: self.incidents.len(),
            registered_plugins: self.plugins.len(),
            dropped_oldest_count: self.ring.dropped_oldest_count(),
            snapshot_fingerprint_fnv1a: snapshot_hash,
        })
    }

    fn validate_spans<'a>(
        &self,
        frame: &'a AudioCallbackFrame,
    ) -> Result<BTreeMap<u64, &'a StageSpanRecord>, ProfilerError> {
        let mut by_id: BTreeMap<u64, &'a StageSpanRecord> = BTreeMap::new();
        for span in &frame.spans {
            if by_id.contains_key(&span.span_id) {
                return Err(ProfilerError::DuplicateSpanId {
                    callback_seq: frame.seq,
                    span_id: span.span_id,
                });
            }
            if span.start_offset_ns > span.end_offset_ns
                || span.end_offset_ns > frame.total_callback_ns
            {
                return Err(ProfilerError::InvalidSpanBounds {
                    span_id: span.span_id,
                    start_offset_ns: span.start_offset_ns,
                    end_offset_ns: span.end_offset_ns,
                    total_callback_ns: frame.total_callback_ns,
                });
            }
            if let Some(plugin_id) = span.plugin_id {
                if !self.plugins.contains_key(&plugin_id) {
                    return Err(ProfilerError::UnknownPluginInstance { plugin_id });
                }
            }
            by_id.insert(span.span_id, span);
        }

        for span in &frame.spans {
            if let Some(parent_id) = span.parent_span_id {
                if parent_id == span.span_id {
                    return Err(ProfilerError::InvalidParentSpan {
                        span_id: span.span_id,
                        parent_span_id: parent_id,
                        reason_zh: "片段不能将自身设为父片段".to_string(),
                    });
                }
                let parent = match by_id.get(&parent_id) {
                    Some(p) => *p,
                    None => {
                        return Err(ProfilerError::InvalidParentSpan {
                            span_id: span.span_id,
                            parent_span_id: parent_id,
                            reason_zh: "父片段编号在本次回调中不存在".to_string(),
                        });
                    }
                };
                if span.start_offset_ns < parent.start_offset_ns
                    || span.end_offset_ns > parent.end_offset_ns
                {
                    return Err(ProfilerError::InvalidParentSpan {
                        span_id: span.span_id,
                        parent_span_id: parent_id,
                        reason_zh: "子片段时间范围超出父片段时间范围".to_string(),
                    });
                }
                let mut visited = BTreeSet::new();
                visited.insert(span.span_id);
                let mut cursor = Some(parent_id);
                while let Some(curr) = cursor {
                    if !visited.insert(curr) {
                        return Err(ProfilerError::InvalidParentSpan {
                            span_id: span.span_id,
                            parent_span_id: parent_id,
                            reason_zh: "检测到父子片段存在循环引用".to_string(),
                        });
                    }
                    cursor = by_id.get(&curr).and_then(|s| s.parent_span_id);
                }
            }
        }
        Ok(by_id)
    }

    #[allow(clippy::too_many_arguments)]
    fn build_spike_incident(
        &mut self,
        frame: &AudioCallbackFrame,
        budget_ns: u64,
        load_bps: u32,
        severity: SpikeSeverity,
        plugin_exclusive_ns: &BTreeMap<PluginInstanceId, u64>,
        plugin_inclusive_ns: &BTreeMap<PluginInstanceId, u64>,
        plugin_anomalies: &BTreeMap<PluginInstanceId, PluginAnomalyFlags>,
    ) -> SpikeIncidentReport {
        let incident_id = SpikeIncidentId(self.next_incident_id);
        self.next_incident_id = self.next_incident_id.saturating_add(1);

        let os_preemption_bps = compute_ratio_bps(frame.os_preemption_ns, frame.total_callback_ns);
        let mut raw_scores: Vec<(PluginInstanceId, u128, u64, u64, u64, BlameCause)> = Vec::new();
        let mut score_sum = 0u128;

        for (plugin_id, excl_ns) in plugin_exclusive_ns {
            let incl_ns = plugin_inclusive_ns
                .get(plugin_id)
                .copied()
                .map_or(*excl_ns, |v| v);
            let baseline_ewma = self
                .baselines
                .get(plugin_id)
                .map_or(0, |b| b.ewma_exclusive_ns);
            let overrun_delta = excl_ns.saturating_sub(baseline_ewma);
            let flags = plugin_anomalies
                .get(plugin_id)
                .copied()
                .map_or_else(PluginAnomalyFlags::default, |v| v);
            let jitter_score = flags.jitter_penalty_score(&self.config);

            let raw_score = match self.config.attribution_mode {
                BlameAttributionMode::InclusiveWallTime => incl_ns as u128,
                BlameAttributionMode::ExclusiveSelfTime => *excl_ns as u128,
                BlameAttributionMode::BudgetOverrunDelta => {
                    if overrun_delta > 0 {
                        overrun_delta as u128
                    } else {
                        (*excl_ns / 4) as u128
                    }
                }
                BlameAttributionMode::WeightedHybrid => {
                    let s1 =
                        (*excl_ns as u128).saturating_mul(self.config.self_time_weight_bps as u128);
                    let s2 = (overrun_delta as u128)
                        .saturating_mul(self.config.overrun_delta_weight_bps as u128);
                    let s3 = (jitter_score as u128)
                        .saturating_mul(self.config.jitter_weight_bps as u128);
                    (s1.saturating_add(s2).saturating_add(s3)) / 10_000u128
                }
            };

            let cause = infer_plugin_cause(&flags, &self.config);
            if raw_score > 0 {
                score_sum = score_sum.saturating_add(raw_score);
                raw_scores.push((
                    *plugin_id,
                    raw_score,
                    *excl_ns,
                    incl_ns,
                    baseline_ewma,
                    cause,
                ));
            }
        }

        let distributable_bps = if os_preemption_bps >= 5_000 {
            10_000u32.saturating_sub(os_preemption_bps.min(10_000))
        } else {
            10_000u32
        };

        let mut blamed_plugins: Vec<PluginBlameShare> = Vec::with_capacity(raw_scores.len());
        if score_sum > 0 && distributable_bps > 0 {
            let mut allocated = 0u32;
            let mut indexed: Vec<(usize, u32, u128)> = Vec::with_capacity(raw_scores.len());
            for (idx, item) in raw_scores.iter().enumerate() {
                let numer = item.1.saturating_mul(distributable_bps as u128);
                let floor_bps = (numer / score_sum) as u32;
                let rem = numer % score_sum;
                allocated = allocated.saturating_add(floor_bps);
                indexed.push((idx, floor_bps, rem));
            }
            let mut leftover = distributable_bps.saturating_sub(allocated);
            indexed.sort_by(|a, b| {
                b.2.cmp(&a.2)
                    .then_with(|| raw_scores[a.0].0.cmp(&raw_scores[b.0].0))
            });
            for entry in &mut indexed {
                if leftover == 0 {
                    break;
                }
                entry.1 = entry.1.saturating_add(1);
                leftover -= 1;
            }
            let mut bps_by_idx: BTreeMap<usize, u32> = BTreeMap::new();
            for (idx, bps, _) in indexed {
                bps_by_idx.insert(idx, bps);
            }

            for (idx, (plugin_id, _, excl_ns, incl_ns, baseline_ewma, cause)) in
                raw_scores.into_iter().enumerate()
            {
                let blame_bps = bps_by_idx.get(&idx).copied().map_or(0, |v| v);
                if let Some(desc) = self.plugins.get(&plugin_id) {
                    let prev_consec = self
                        .baselines
                        .get(&plugin_id)
                        .map_or(0, |b| b.consecutive_spike_count);
                    let next_consec = prev_consec.saturating_add(1);
                    let flags = plugin_anomalies
                        .get(&plugin_id)
                        .copied()
                        .map_or_else(PluginAnomalyFlags::default, |v| v);
                    let action = recommend_incident_mitigation(
                        desc,
                        cause,
                        severity,
                        next_consec,
                        &flags,
                        &self.config,
                    );
                    blamed_plugins.push(PluginBlameShare {
                        plugin_id,
                        track_id: desc.track_id,
                        display_name: desc.display_name.clone(),
                        blame_bps,
                        exclusive_ns: excl_ns,
                        inclusive_ns: incl_ns,
                        baseline_ewma_ns: baseline_ewma,
                        overrun_delta_ns: excl_ns.saturating_sub(baseline_ewma),
                        primary_cause: cause,
                        recommended_action: action,
                    });
                }
            }
        }

        blamed_plugins.sort_by(|a, b| {
            b.blame_bps
                .cmp(&a.blame_bps)
                .then_with(|| b.exclusive_ns.cmp(&a.exclusive_ns))
                .then_with(|| a.plugin_id.cmp(&b.plugin_id))
        });

        let dominant_cause = if os_preemption_bps >= 5_000 {
            BlameCause::ThreadPreemptionNoise
        } else if let Some(first) = blamed_plugins.first() {
            if blamed_plugins.len() >= 2 && first.blame_bps < 5_000 {
                BlameCause::MultiPluginCompound
            } else {
                first.primary_cause
            }
        } else {
            BlameCause::ExclusiveComputeSpike
        };

        let diagnostic_summary_zh = if let Some(top) = blamed_plugins.first() {
            format!(
                "回调 #{} 触发{}（负载 {}.{:02}%），主导原因：{}，首要归责插件「{}」（归责占比 {}.{:02}%），建议：{}",
                frame.seq.0,
                severity.label_zh(),
                load_bps / 100,
                load_bps % 100,
                dominant_cause.label_zh(),
                top.display_name,
                top.blame_bps / 100,
                top.blame_bps % 100,
                top.recommended_action.label_zh()
            )
        } else {
            format!(
                "回调 #{} 触发{}（负载 {}.{:02}%），主导原因：{}",
                frame.seq.0,
                severity.label_zh(),
                load_bps / 100,
                load_bps % 100,
                dominant_cause.label_zh()
            )
        };

        SpikeIncidentReport {
            incident_id,
            callback_seq: frame.seq,
            timestamp_ns: frame.timestamp_ns,
            severity,
            total_callback_ns: frame.total_callback_ns,
            budget_ns,
            load_bps,
            os_preemption_ns: frame.os_preemption_ns,
            os_preemption_bps,
            dominant_cause,
            blamed_plugins,
            diagnostic_summary_zh,
        }
    }

    fn push_incident(&mut self, report: SpikeIncidentReport) {
        if self.incidents.len() >= self.config.max_incident_records {
            if let Some(oldest_key) = self.incidents.keys().next().copied() {
                self.incidents.remove(&oldest_key);
            }
        }
        self.incidents.insert(report.incident_id, report);
    }

    fn update_baselines(
        &mut self,
        severity: SpikeSeverity,
        xrun_occurred: bool,
        plugin_exclusive_ns: &BTreeMap<PluginInstanceId, u64>,
        plugin_anomalies: &BTreeMap<PluginInstanceId, PluginAnomalyFlags>,
        blamed_map: &BTreeMap<PluginInstanceId, u32>,
    ) {
        let alpha = self.config.baseline_ewma_alpha_bps as u128;
        let inv_alpha = 10_000u128.saturating_sub(alpha);
        let mult = self.config.spike_baseline_multiplier_bps as u128;

        for (plugin_id, excl_ns) in plugin_exclusive_ns {
            if let Some(state) = self.baselines.get_mut(plugin_id) {
                let prev_ewma = state.ewma_exclusive_ns;
                let is_plugin_spike = if state.sample_count > 0 && prev_ewma > 0 {
                    (*excl_ns as u128).saturating_mul(10_000u128)
                        >= (prev_ewma as u128).saturating_mul(mult)
                } else {
                    false
                };
                let blame_bps = blamed_map.get(plugin_id).copied().map_or(0, |v| v);
                let counted_as_spike = is_plugin_spike
                    || (severity.rank() >= SpikeSeverity::Warning.rank() && blame_bps >= 2_500);

                if state.sample_count == 0 {
                    state.ewma_exclusive_ns = *excl_ns;
                    state.ewma_abs_dev_ns = 0;
                } else {
                    let abs_diff = excl_ns.abs_diff(prev_ewma);
                    let next_ewma = ((*excl_ns as u128)
                        .saturating_mul(alpha)
                        .saturating_add((prev_ewma as u128).saturating_mul(inv_alpha)))
                        / 10_000u128;
                    let next_dev = ((abs_diff as u128)
                        .saturating_mul(alpha)
                        .saturating_add((state.ewma_abs_dev_ns as u128).saturating_mul(inv_alpha)))
                        / 10_000u128;
                    state.ewma_exclusive_ns = next_ewma as u64;
                    state.ewma_abs_dev_ns = next_dev as u64;
                }

                state.sample_count = state.sample_count.saturating_add(1);
                if *excl_ns > state.peak_exclusive_ns {
                    state.peak_exclusive_ns = *excl_ns;
                }
                state.total_exclusive_ns =
                    state.total_exclusive_ns.saturating_add(*excl_ns as u128);

                if counted_as_spike {
                    state.spike_hit_count = state.spike_hit_count.saturating_add(1);
                    state.consecutive_spike_count = state.consecutive_spike_count.saturating_add(1);
                    if state.consecutive_spike_count > state.max_consecutive_spike_count {
                        state.max_consecutive_spike_count = state.consecutive_spike_count;
                    }
                } else {
                    state.consecutive_spike_count = 0;
                }

                if xrun_occurred && blame_bps > 0 {
                    state.xrun_involvement_count = state.xrun_involvement_count.saturating_add(1);
                }
                state.total_blame_bps_accum =
                    state.total_blame_bps_accum.saturating_add(blame_bps as u64);

                if let Some(flags) = plugin_anomalies.get(plugin_id) {
                    state.lock_wait_total_ns =
                        state.lock_wait_total_ns.saturating_add(flags.lock_wait_ns);
                    state.alloc_event_total = state
                        .alloc_event_total
                        .saturating_add(flags.alloc_count as u64);
                    if flags.denormal_detected {
                        state.denormal_hit_count = state.denormal_hit_count.saturating_add(1);
                    }
                    if flags.simd_fallback_triggered {
                        state.simd_fallback_hit_count =
                            state.simd_fallback_hit_count.saturating_add(1);
                    }
                }
            }
        }
    }
}

fn compute_direct_children_ns(spans: &[StageSpanRecord]) -> BTreeMap<u64, u64> {
    let mut children_sum: BTreeMap<u64, u64> = BTreeMap::new();
    for span in spans {
        if let Some(parent_id) = span.parent_span_id {
            let acc = children_sum.entry(parent_id).or_insert(0);
            *acc = acc.saturating_add(span.inclusive_ns());
        }
    }
    children_sum
}

fn infer_plugin_cause(flags: &PluginAnomalyFlags, cfg: &ProfilerConfig) -> BlameCause {
    if flags.lock_wait_ns > 0 {
        BlameCause::LockContentionWait
    } else if flags.alloc_count > 0 {
        BlameCause::HeapAllocationJitter
    } else if flags.denormal_detected {
        BlameCause::DenormalFloatStall
    } else if flags.simd_fallback_triggered {
        BlameCause::SimdFallbackPenalty
    } else if flags.peak_voices >= cfg.voice_burst_threshold {
        BlameCause::VoicePolyphonyBurst
    } else if flags.automation_events >= cfg.automation_burst_threshold {
        BlameCause::ParameterAutomationBurst
    } else {
        BlameCause::ExclusiveComputeSpike
    }
}

fn recommend_incident_mitigation(
    desc: &PluginDescriptor,
    cause: BlameCause,
    severity: SpikeSeverity,
    next_consecutive_spikes: u32,
    flags: &PluginAnomalyFlags,
    cfg: &ProfilerConfig,
) -> MitigationAction {
    if next_consecutive_spikes >= cfg.consecutive_spikes_for_bypass
        && severity.rank() >= SpikeSeverity::Critical.rank()
    {
        return MitigationAction::AutoBypassRecommended;
    }
    match cause {
        BlameCause::DenormalFloatStall => {
            if !desc.supports_denormal_flush {
                MitigationAction::EnableDenormalFlush
            } else {
                MitigationAction::IsolatePluginSandbox
            }
        }
        BlameCause::LockContentionWait | BlameCause::HeapAllocationJitter => {
            if !desc.sandboxed {
                MitigationAction::IsolatePluginSandbox
            } else {
                MitigationAction::AutoBypassRecommended
            }
        }
        BlameCause::ExclusiveComputeSpike | BlameCause::SimdFallbackPenalty => {
            if desc.oversampling_factor > 1 {
                MitigationAction::SuggestOversamplingDownstep
            } else if severity == SpikeSeverity::XrunDropout {
                MitigationAction::IncreaseBufferSize
            } else {
                MitigationAction::SuggestFreezeTrack
            }
        }
        BlameCause::VoicePolyphonyBurst | BlameCause::ParameterAutomationBurst => {
            if flags.peak_voices >= cfg.voice_burst_threshold {
                MitigationAction::SuggestFreezeTrack
            } else {
                MitigationAction::MonitorOnly
            }
        }
        BlameCause::ThreadPreemptionNoise | BlameCause::MultiPluginCompound => {
            MitigationAction::IncreaseBufferSize
        }
    }
}

fn recommend_plugin_mitigation_from_baseline(
    desc: &PluginDescriptor,
    state: &PluginBaselineState,
    cfg: &ProfilerConfig,
) -> MitigationAction {
    if state.max_consecutive_spike_count >= cfg.consecutive_spikes_for_bypass
        && state.xrun_involvement_count > 0
    {
        MitigationAction::AutoBypassRecommended
    } else if state.denormal_hit_count > 0 && !desc.supports_denormal_flush {
        MitigationAction::EnableDenormalFlush
    } else if (state.lock_wait_total_ns > 0 || state.alloc_event_total > 0) && !desc.sandboxed {
        MitigationAction::IsolatePluginSandbox
    } else if state.spike_hit_count > 0 && desc.oversampling_factor > 1 {
        MitigationAction::SuggestOversamplingDownstep
    } else if state.spike_hit_count > 0 {
        MitigationAction::SuggestFreezeTrack
    } else {
        MitigationAction::MonitorOnly
    }
}

pub fn compute_ratio_bps(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return 0;
    }
    let scaled = (numerator as u128).saturating_mul(10_000u128) / (denominator as u128);
    if scaled > u32::MAX as u128 {
        u32::MAX
    } else {
        scaled as u32
    }
}

fn pick_sorted_percentile(sorted: &[u32], percentile_bps: u32) -> Result<u32, ProfilerError> {
    if sorted.is_empty() {
        return Err(ProfilerError::EmptyRingBuffer);
    }
    if !(1..=10_000).contains(&percentile_bps) {
        return Err(ProfilerError::InvalidPercentile { percentile_bps });
    }
    let n = sorted.len() as u128;
    let rank = (n.saturating_mul(percentile_bps as u128)).div_ceil(10_000u128);
    let idx = if rank == 0 {
        0usize
    } else {
        (rank as usize).saturating_sub(1).min(sorted.len() - 1)
    };
    Ok(sorted[idx])
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3u64);
    }
    hash
}

#[cfg(test)]
mod tests;
