use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_PLUGIN_COUNT: usize = 256;
const NS_PER_SECOND: u128 = 1_000_000_000;
const BPS_SCALE: u128 = 10_000;
const DEFAULT_HEADROOM_BPS: u16 = 1_500;
const DEFAULT_ELEVATED_BPS: u16 = 5_000;
const DEFAULT_WARNING_BPS: u16 = 7_000;
const DEFAULT_CRITICAL_BPS: u16 = 8_500;
const DEFAULT_OVERLOAD_BPS: u16 = 10_000;
const DEFAULT_CONSECUTIVE_SPIKES: u32 = 3;
const DEFAULT_COOLDOWN_BLOCKS: u32 = 4;
const DEFAULT_HISTORY_SAMPLES: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BLOCK_SIZE: u32 = 16;
const MAX_BLOCK_SIZE: u32 = 8_192;
const MAX_HEADROOM_BPS: u16 = 5_000;
const MAX_HISTORY_SAMPLES: usize = 1_024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginProcessKind {
    Instrument,
    AudioEffect,
    MidiProcessor,
    Analyzer,
    Utility,
}

impl PluginProcessKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Instrument => "乐器",
            Self::AudioEffect => "音频效果",
            Self::MidiProcessor => "MIDI 处理器",
            Self::Analyzer => "分析器",
            Self::Utility => "工具",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpikeAlertLevel {
    Nominal,
    Elevated,
    Warning,
    Critical,
    Overload,
}

impl SpikeAlertLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::Elevated => 1,
            Self::Warning => 2,
            Self::Critical => 3,
            Self::Overload => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Elevated => "偏高",
            Self::Warning => "警告",
            Self::Critical => "严重",
            Self::Overload => "过载",
        }
    }

    pub fn default_action(self) -> AlertAction {
        match self {
            Self::Nominal => AlertAction::None,
            Self::Elevated => AlertAction::RecordMetric,
            Self::Warning => AlertAction::HighlightMeter,
            Self::Critical => AlertAction::RecommendBypass,
            Self::Overload => AlertAction::ForceSafetyMute,
        }
    }

    pub fn should_flag_plugin(self) -> bool {
        self >= Self::Warning
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertAction {
    None,
    RecordMetric,
    HighlightMeter,
    SuggestFreeze,
    RecommendBypass,
    ForceSafetyMute,
}

impl AlertAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无需处置",
            Self::RecordMetric => "记录指标",
            Self::HighlightMeter => "高亮电平表",
            Self::SuggestFreeze => "建议冻结轨道",
            Self::RecommendBypass => "建议旁通插件",
            Self::ForceSafetyMute => "触发安全静音保护",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfilerError {
    InvalidBufferConfig {
        field: &'static str,
        value: u64,
    },
    InvalidThresholdOrder {
        reason: &'static str,
    },
    InvalidSample {
        plugin_id: String,
        reason: &'static str,
    },
    PluginNotFound {
        plugin_id: String,
    },
    DuplicatePlugin {
        plugin_id: String,
    },
    EmptyPluginId,
    CapacityExceeded {
        max_plugins: usize,
    },
}

impl fmt::Display for ProfilerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBufferConfig { field, value } => {
                write!(
                    f,
                    "缓冲区配置无效：字段 {field} 的取值 {value} 超出允许范围"
                )
            }
            Self::InvalidThresholdOrder { reason } => {
                write!(f, "告警阈值配置无效：{reason}")
            }
            Self::InvalidSample { plugin_id, reason } => {
                write!(f, "插件 {plugin_id} 的耗时采样无效：{reason}")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到已注册插件：{plugin_id}")
            }
            Self::DuplicatePlugin { plugin_id } => {
                write!(f, "插件标识重复注册：{plugin_id}")
            }
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::CapacityExceeded { max_plugins } => {
                write!(f, "插件剖析槽位已满，上限为 {max_plugins}")
            }
        }
    }
}

impl std::error::Error for ProfilerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferBudget {
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub safety_headroom_bps: u16,
}

impl Default for BufferBudget {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            block_size_samples: 256,
            safety_headroom_bps: DEFAULT_HEADROOM_BPS,
        }
    }
}

impl BufferBudget {
    pub fn validate(&self) -> Result<(), ProfilerError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ProfilerError::InvalidBufferConfig {
                field: "采样率",
                value: u64::from(self.sample_rate_hz),
            });
        }
        if self.block_size_samples < MIN_BLOCK_SIZE || self.block_size_samples > MAX_BLOCK_SIZE {
            return Err(ProfilerError::InvalidBufferConfig {
                field: "块大小",
                value: u64::from(self.block_size_samples),
            });
        }
        if self.safety_headroom_bps > MAX_HEADROOM_BPS {
            return Err(ProfilerError::InvalidBufferConfig {
                field: "安全余量基点",
                value: u64::from(self.safety_headroom_bps),
            });
        }
        Ok(())
    }

    pub fn block_duration_ns(&self) -> u64 {
        let numerator = u128::from(self.block_size_samples).saturating_mul(NS_PER_SECOND);
        let denominator = u128::from(self.sample_rate_hz);
        if denominator == 0 {
            return 0;
        }
        let duration = numerator / denominator;
        u64::try_from(duration).unwrap_or_else(|_| u64::MAX)
    }

    pub fn usable_budget_ns(&self) -> u64 {
        let total = u128::from(self.block_duration_ns());
        let reserved = u128::from(self.safety_headroom_bps.min(10_000));
        let factor = BPS_SCALE.saturating_sub(reserved);
        let usable = total.saturating_mul(factor) / BPS_SCALE;
        u64::try_from(usable).unwrap_or_else(|_| u64::MAX)
    }

    pub fn load_bps_for_elapsed(&self, elapsed_ns: u64) -> u32 {
        let budget = u128::from(self.usable_budget_ns());
        if budget == 0 {
            return u32::MAX;
        }
        let scaled = u128::from(elapsed_ns).saturating_mul(BPS_SCALE) / budget;
        u32::try_from(scaled).unwrap_or_else(|_| u32::MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertThresholds {
    pub elevated_bps: u16,
    pub warning_bps: u16,
    pub critical_bps: u16,
    pub overload_bps: u16,
    pub consecutive_spikes_for_escalation: u32,
    pub cooldown_blocks: u32,
    pub max_history_samples: usize,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            elevated_bps: DEFAULT_ELEVATED_BPS,
            warning_bps: DEFAULT_WARNING_BPS,
            critical_bps: DEFAULT_CRITICAL_BPS,
            overload_bps: DEFAULT_OVERLOAD_BPS,
            consecutive_spikes_for_escalation: DEFAULT_CONSECUTIVE_SPIKES,
            cooldown_blocks: DEFAULT_COOLDOWN_BLOCKS,
            max_history_samples: DEFAULT_HISTORY_SAMPLES,
        }
    }
}

impl AlertThresholds {
    pub fn validate(&self) -> Result<(), ProfilerError> {
        if self.elevated_bps == 0 {
            return Err(ProfilerError::InvalidThresholdOrder {
                reason: "偏高阈值必须大于零",
            });
        }
        if !(self.elevated_bps < self.warning_bps
            && self.warning_bps < self.critical_bps
            && self.critical_bps <= self.overload_bps)
        {
            return Err(ProfilerError::InvalidThresholdOrder {
                reason: "阈值必须满足 偏高 < 警告 < 严重 <= 过载",
            });
        }
        if self.consecutive_spikes_for_escalation == 0 {
            return Err(ProfilerError::InvalidThresholdOrder {
                reason: "连续峰值升级次数必须大于零",
            });
        }
        if self.max_history_samples == 0 || self.max_history_samples > MAX_HISTORY_SAMPLES {
            return Err(ProfilerError::InvalidThresholdOrder {
                reason: "历史采样窗口大小超出允许范围",
            });
        }
        Ok(())
    }

    pub fn classify_bps(&self, load_bps: u32) -> SpikeAlertLevel {
        if load_bps >= u32::from(self.overload_bps) {
            SpikeAlertLevel::Overload
        } else if load_bps >= u32::from(self.critical_bps) {
            SpikeAlertLevel::Critical
        } else if load_bps >= u32::from(self.warning_bps) {
            SpikeAlertLevel::Warning
        } else if load_bps >= u32::from(self.elevated_bps) {
            SpikeAlertLevel::Elevated
        } else {
            SpikeAlertLevel::Nominal
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub display_name: String,
    pub kind: PluginProcessKind,
    pub track_index: u32,
    pub slot_index: u16,
    pub bypassed: bool,
}

impl PluginDescriptor {
    pub fn validate(&self) -> Result<(), ProfilerError> {
        if self.plugin_id.trim().is_empty() {
            return Err(ProfilerError::EmptyPluginId);
        }
        if self.display_name.trim().is_empty() {
            return Err(ProfilerError::InvalidSample {
                plugin_id: self.plugin_id.clone(),
                reason: "插件显示名称不能为空",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingSample {
    pub block_index: u64,
    pub elapsed_ns: u64,
    pub xrun_detected: bool,
    pub denormal_detected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMetricsSnapshot {
    pub plugin_id: String,
    pub display_name: String,
    pub kind: PluginProcessKind,
    pub bypassed: bool,
    pub sample_count: u64,
    pub last_elapsed_ns: u64,
    pub avg_elapsed_ns: u64,
    pub max_elapsed_ns: u64,
    pub p95_elapsed_ns: u64,
    pub p99_elapsed_ns: u64,
    pub last_load_bps: u32,
    pub peak_load_bps: u32,
    pub avg_load_bps: u32,
    pub xrun_count: u64,
    pub denormal_count: u64,
    pub consecutive_spike_blocks: u32,
    pub current_level: SpikeAlertLevel,
    pub recommended_action: AlertAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpikeAlertEvent {
    pub plugin_id: String,
    pub block_index: u64,
    pub level: SpikeAlertLevel,
    pub previous_level: SpikeAlertLevel,
    pub load_bps: u32,
    pub elapsed_ns: u64,
    pub budget_ns: u64,
    pub action: AlertAction,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostLoadSummary {
    pub block_duration_ns: u64,
    pub usable_budget_ns: u64,
    pub active_plugin_count: usize,
    pub total_avg_elapsed_ns: u64,
    pub total_peak_elapsed_ns: u64,
    pub total_avg_load_bps: u32,
    pub total_peak_load_bps: u32,
    pub highest_level: SpikeAlertLevel,
    pub alerts_by_level: BTreeMap<SpikeAlertLevel, usize>,
    pub flagged_plugins: BTreeSet<String>,
    pub total_xruns: u64,
    pub total_denormals: u64,
}

#[derive(Debug, Clone)]
struct PluginEntry {
    descriptor: PluginDescriptor,
    sample_count: u64,
    last_block_index: Option<u64>,
    last_elapsed_ns: u64,
    total_elapsed_ns: u128,
    max_elapsed_ns: u64,
    xrun_count: u64,
    denormal_count: u64,
    consecutive_spike_blocks: u32,
    cooldown_remaining: u32,
    current_level: SpikeAlertLevel,
    history_ns: VecDeque<u64>,
}

impl PluginEntry {
    fn new(descriptor: PluginDescriptor) -> Self {
        Self {
            descriptor,
            sample_count: 0,
            last_block_index: None,
            last_elapsed_ns: 0,
            total_elapsed_ns: 0,
            max_elapsed_ns: 0,
            xrun_count: 0,
            denormal_count: 0,
            consecutive_spike_blocks: 0,
            cooldown_remaining: 0,
            current_level: SpikeAlertLevel::Nominal,
            history_ns: VecDeque::new(),
        }
    }

    fn reset_stats(&mut self) {
        self.sample_count = 0;
        self.last_block_index = None;
        self.last_elapsed_ns = 0;
        self.total_elapsed_ns = 0;
        self.max_elapsed_ns = 0;
        self.xrun_count = 0;
        self.denormal_count = 0;
        self.consecutive_spike_blocks = 0;
        self.cooldown_remaining = 0;
        self.current_level = SpikeAlertLevel::Nominal;
        self.history_ns.clear();
    }

    fn avg_elapsed_ns(&self) -> u64 {
        if self.sample_count == 0 {
            return 0;
        }
        let avg = self.total_elapsed_ns / u128::from(self.sample_count);
        u64::try_from(avg).unwrap_or_else(|_| u64::MAX)
    }

    fn percentile_ns(&self, numerator: usize, denominator: usize) -> u64 {
        if self.history_ns.is_empty() || denominator == 0 {
            return 0;
        }
        let mut sorted: Vec<u64> = self.history_ns.iter().copied().collect();
        sorted.sort_unstable();
        let len = sorted.len();
        let rank = (len.saturating_mul(numerator)).div_ceil(denominator);
        let idx = rank.saturating_sub(1).min(len.saturating_sub(1));
        sorted[idx]
    }

    fn recommended_action(&self, thresholds: &AlertThresholds) -> AlertAction {
        if self.current_level == SpikeAlertLevel::Warning
            && self.consecutive_spike_blocks >= thresholds.consecutive_spikes_for_escalation
        {
            return AlertAction::SuggestFreeze;
        }
        if self.descriptor.kind == PluginProcessKind::Instrument
            && self.current_level == SpikeAlertLevel::Critical
        {
            return AlertAction::SuggestFreeze;
        }
        self.current_level.default_action()
    }
}

#[derive(Debug, Clone)]
pub struct PluginCpuLoadProfiler {
    budget: BufferBudget,
    thresholds: AlertThresholds,
    entries: BTreeMap<String, PluginEntry>,
    alerts: VecDeque<SpikeAlertEvent>,
    max_alert_queue: usize,
}

impl PluginCpuLoadProfiler {
    pub fn new(budget: BufferBudget, thresholds: AlertThresholds) -> Result<Self, ProfilerError> {
        budget.validate()?;
        thresholds.validate()?;
        Ok(Self {
            budget,
            thresholds,
            entries: BTreeMap::new(),
            alerts: VecDeque::new(),
            max_alert_queue: 256,
        })
    }

    pub fn budget(&self) -> BufferBudget {
        self.budget
    }

    pub fn thresholds(&self) -> AlertThresholds {
        self.thresholds
    }

    pub fn plugin_count(&self) -> usize {
        self.entries.len()
    }

    pub fn reconfigure_budget(&mut self, budget: BufferBudget) -> Result<(), ProfilerError> {
        budget.validate()?;
        self.budget = budget;
        Ok(())
    }

    pub fn reconfigure_thresholds(
        &mut self,
        thresholds: AlertThresholds,
    ) -> Result<(), ProfilerError> {
        thresholds.validate()?;
        self.thresholds = thresholds;
        for entry in self.entries.values_mut() {
            while entry.history_ns.len() > thresholds.max_history_samples {
                entry.history_ns.pop_front();
            }
        }
        Ok(())
    }

    pub fn register_plugin(&mut self, descriptor: PluginDescriptor) -> Result<(), ProfilerError> {
        descriptor.validate()?;
        if self.entries.len() >= MAX_PLUGIN_COUNT {
            return Err(ProfilerError::CapacityExceeded {
                max_plugins: MAX_PLUGIN_COUNT,
            });
        }
        if self.entries.contains_key(&descriptor.plugin_id) {
            return Err(ProfilerError::DuplicatePlugin {
                plugin_id: descriptor.plugin_id,
            });
        }
        let key = descriptor.plugin_id.clone();
        self.entries.insert(key, PluginEntry::new(descriptor));
        Ok(())
    }

    pub fn unregister_plugin(
        &mut self,
        plugin_id: &str,
    ) -> Result<PluginDescriptor, ProfilerError> {
        let entry =
            self.entries
                .remove(plugin_id)
                .ok_or_else(|| ProfilerError::PluginNotFound {
                    plugin_id: plugin_id.to_owned(),
                })?;
        Ok(entry.descriptor)
    }

    pub fn set_bypassed(&mut self, plugin_id: &str, bypassed: bool) -> Result<(), ProfilerError> {
        let entry =
            self.entries
                .get_mut(plugin_id)
                .ok_or_else(|| ProfilerError::PluginNotFound {
                    plugin_id: plugin_id.to_owned(),
                })?;
        entry.descriptor.bypassed = bypassed;
        if bypassed {
            entry.consecutive_spike_blocks = 0;
            entry.cooldown_remaining = 0;
            entry.current_level = SpikeAlertLevel::Nominal;
        }
        Ok(())
    }

    pub fn record_sample(
        &mut self,
        plugin_id: &str,
        sample: TimingSample,
    ) -> Result<Option<SpikeAlertEvent>, ProfilerError> {
        if let Some(entry) = self.entries.get(plugin_id) {
            if let Some(prev_block) = entry.last_block_index {
                if sample.block_index < prev_block {
                    return Err(ProfilerError::InvalidSample {
                        plugin_id: plugin_id.to_owned(),
                        reason: "块序号不能倒退",
                    });
                }
            }
        } else {
            return Err(ProfilerError::PluginNotFound {
                plugin_id: plugin_id.to_owned(),
            });
        }

        let budget_ns = self.budget.usable_budget_ns();
        let load_bps = self.budget.load_bps_for_elapsed(sample.elapsed_ns);
        let raw_level = if sample.xrun_detected {
            SpikeAlertLevel::Overload
        } else {
            self.thresholds.classify_bps(load_bps)
        };

        let thresholds = self.thresholds;
        let entry =
            self.entries
                .get_mut(plugin_id)
                .ok_or_else(|| ProfilerError::PluginNotFound {
                    plugin_id: plugin_id.to_owned(),
                })?;

        entry.sample_count = entry.sample_count.saturating_add(1);
        entry.last_block_index = Some(sample.block_index);
        entry.last_elapsed_ns = sample.elapsed_ns;
        entry.total_elapsed_ns = entry
            .total_elapsed_ns
            .saturating_add(u128::from(sample.elapsed_ns));
        if sample.elapsed_ns > entry.max_elapsed_ns {
            entry.max_elapsed_ns = sample.elapsed_ns;
        }
        if sample.xrun_detected {
            entry.xrun_count = entry.xrun_count.saturating_add(1);
        }
        if sample.denormal_detected {
            entry.denormal_count = entry.denormal_count.saturating_add(1);
        }

        entry.history_ns.push_back(sample.elapsed_ns);
        while entry.history_ns.len() > thresholds.max_history_samples {
            entry.history_ns.pop_front();
        }

        if entry.descriptor.bypassed {
            return Ok(None);
        }

        let previous_level = entry.current_level;
        let mut next_level = raw_level;

        if raw_level >= SpikeAlertLevel::Warning {
            entry.consecutive_spike_blocks = entry.consecutive_spike_blocks.saturating_add(1);
            entry.cooldown_remaining = thresholds.cooldown_blocks;
            if raw_level == SpikeAlertLevel::Warning
                && entry.consecutive_spike_blocks >= thresholds.consecutive_spikes_for_escalation
            {
                next_level = SpikeAlertLevel::Critical;
            }
        } else if sample.denormal_detected && raw_level < SpikeAlertLevel::Elevated {
            next_level = SpikeAlertLevel::Elevated;
            entry.consecutive_spike_blocks = 0;
        } else {
            entry.consecutive_spike_blocks = 0;
            if entry.cooldown_remaining > 0 && raw_level < previous_level {
                entry.cooldown_remaining = entry.cooldown_remaining.saturating_sub(1);
                next_level = previous_level;
            }
        }

        entry.current_level = next_level;

        let escalated = next_level > previous_level;
        let recovered = next_level < previous_level;
        let force_event = sample.xrun_detected && next_level == SpikeAlertLevel::Overload;

        if !(escalated || recovered || force_event) {
            return Ok(None);
        }

        let action = entry.recommended_action(&thresholds);
        let reason_zh = if sample.xrun_detected {
            String::from("检测到音频欠载或缓冲溢出，立即提升至过载级")
        } else if sample.denormal_detected && escalated {
            String::from("检测到非规格化浮点拖慢处理，提升告警等级")
        } else if escalated
            && raw_level == SpikeAlertLevel::Warning
            && next_level == SpikeAlertLevel::Critical
        {
            String::from("连续多个音频块处于警告区间，自动升级为严重级")
        } else if escalated {
            format!(
                "处理负载升至 {} 级（占可用预算 {:.1}%）",
                next_level.label_zh(),
                f64::from(load_bps) / 100.0
            )
        } else {
            format!("处理负载回落至 {} 级", next_level.label_zh())
        };

        let event = SpikeAlertEvent {
            plugin_id: plugin_id.to_owned(),
            block_index: sample.block_index,
            level: next_level,
            previous_level,
            load_bps,
            elapsed_ns: sample.elapsed_ns,
            budget_ns,
            action,
            reason_zh,
        };

        self.alerts.push_back(event.clone());
        while self.alerts.len() > self.max_alert_queue {
            self.alerts.pop_front();
        }
        Ok(Some(event))
    }

    pub fn snapshot(&self, plugin_id: &str) -> Result<PluginMetricsSnapshot, ProfilerError> {
        let entry = self
            .entries
            .get(plugin_id)
            .ok_or_else(|| ProfilerError::PluginNotFound {
                plugin_id: plugin_id.to_owned(),
            })?;
        Ok(self.build_snapshot(entry))
    }

    fn build_snapshot(&self, entry: &PluginEntry) -> PluginMetricsSnapshot {
        let avg_elapsed_ns = entry.avg_elapsed_ns();
        PluginMetricsSnapshot {
            plugin_id: entry.descriptor.plugin_id.clone(),
            display_name: entry.descriptor.display_name.clone(),
            kind: entry.descriptor.kind,
            bypassed: entry.descriptor.bypassed,
            sample_count: entry.sample_count,
            last_elapsed_ns: entry.last_elapsed_ns,
            avg_elapsed_ns,
            max_elapsed_ns: entry.max_elapsed_ns,
            p95_elapsed_ns: entry.percentile_ns(95, 100),
            p99_elapsed_ns: entry.percentile_ns(99, 100),
            last_load_bps: self.budget.load_bps_for_elapsed(entry.last_elapsed_ns),
            peak_load_bps: self.budget.load_bps_for_elapsed(entry.max_elapsed_ns),
            avg_load_bps: self.budget.load_bps_for_elapsed(avg_elapsed_ns),
            xrun_count: entry.xrun_count,
            denormal_count: entry.denormal_count,
            consecutive_spike_blocks: entry.consecutive_spike_blocks,
            current_level: entry.current_level,
            recommended_action: entry.recommended_action(&self.thresholds),
        }
    }

    pub fn top_consumers(&self, limit: usize) -> Vec<PluginMetricsSnapshot> {
        let mut items: Vec<PluginMetricsSnapshot> = self
            .entries
            .values()
            .filter(|entry| !entry.descriptor.bypassed)
            .map(|entry| self.build_snapshot(entry))
            .collect();
        items.sort_by(|a, b| {
            b.peak_load_bps
                .cmp(&a.peak_load_bps)
                .then_with(|| b.avg_load_bps.cmp(&a.avg_load_bps))
                .then_with(|| a.plugin_id.cmp(&b.plugin_id))
        });
        items.truncate(limit);
        items
    }

    pub fn host_summary(&self) -> HostLoadSummary {
        let mut active_plugin_count = 0usize;
        let mut total_avg_elapsed_ns = 0u64;
        let mut total_peak_elapsed_ns = 0u64;
        let mut alerts_by_level: BTreeMap<SpikeAlertLevel, usize> = BTreeMap::new();
        let mut flagged_plugins: BTreeSet<String> = BTreeSet::new();
        let mut highest_level = SpikeAlertLevel::Nominal;
        let mut total_xruns = 0u64;
        let mut total_denormals = 0u64;

        for entry in self.entries.values() {
            if entry.descriptor.bypassed {
                continue;
            }
            active_plugin_count = active_plugin_count.saturating_add(1);
            total_avg_elapsed_ns = total_avg_elapsed_ns.saturating_add(entry.avg_elapsed_ns());
            total_peak_elapsed_ns = total_peak_elapsed_ns.saturating_add(entry.max_elapsed_ns);
            total_xruns = total_xruns.saturating_add(entry.xrun_count);
            total_denormals = total_denormals.saturating_add(entry.denormal_count);
            if entry.current_level > SpikeAlertLevel::Nominal {
                let count = alerts_by_level.entry(entry.current_level).or_insert(0);
                *count = count.saturating_add(1);
            }
            if entry.current_level > highest_level {
                highest_level = entry.current_level;
            }
            if entry.current_level.should_flag_plugin() {
                flagged_plugins.insert(entry.descriptor.plugin_id.clone());
            }
        }

        let total_avg_load_bps = self.budget.load_bps_for_elapsed(total_avg_elapsed_ns);
        let total_peak_load_bps = self.budget.load_bps_for_elapsed(total_peak_elapsed_ns);
        let aggregate_level = self.thresholds.classify_bps(total_peak_load_bps);
        if aggregate_level > highest_level {
            highest_level = aggregate_level;
        }

        HostLoadSummary {
            block_duration_ns: self.budget.block_duration_ns(),
            usable_budget_ns: self.budget.usable_budget_ns(),
            active_plugin_count,
            total_avg_elapsed_ns,
            total_peak_elapsed_ns,
            total_avg_load_bps,
            total_peak_load_bps,
            highest_level,
            alerts_by_level,
            flagged_plugins,
            total_xruns,
            total_denormals,
        }
    }

    pub fn drain_alerts(&mut self) -> Vec<SpikeAlertEvent> {
        self.alerts.drain(..).collect()
    }

    pub fn reset_plugin_stats(&mut self, plugin_id: &str) -> Result<(), ProfilerError> {
        let entry =
            self.entries
                .get_mut(plugin_id)
                .ok_or_else(|| ProfilerError::PluginNotFound {
                    plugin_id: plugin_id.to_owned(),
                })?;
        entry.reset_stats();
        Ok(())
    }

    pub fn reset_all_stats(&mut self) {
        for entry in self.entries.values_mut() {
            entry.reset_stats();
        }
        self.alerts.clear();
    }
}

#[cfg(test)]
mod tests;
