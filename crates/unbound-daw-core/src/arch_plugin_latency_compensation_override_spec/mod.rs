use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RuleId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverrideMode {
    Auto,
    ManualOffset(i64),
    FixedLatency(u64),
    ZeroForced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassScope {
    Disabled,
    PluginOnly,
    ChainLiveLowLatency,
    GlobalLiveLowLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginCategory {
    Equalizer,
    Dynamics,
    LinearPhase,
    LookaheadLimiter,
    ConvolutionReverb,
    PitchCorrection,
    HardwareInsert,
    Instrument,
    Utility,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompensationAction {
    KeepActive,
    BypassDropLatency,
    BypassPreserveLatency,
    SubstituteZeroLatency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictResolutionPolicy {
    PreferManualOverride,
    PreferLiveLowLatency,
    PreferMinimumLatency,
    StrictReject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencyWarningKind {
    NegativeClamped,
    HighLatencyBypassed,
    UncompensatedHardwareInsert,
    ParallelPhaseRisk,
    ExcessiveTotalLatency,
    ManualOverrideActive,
    OverrideExceedsReported,
    SidechainMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcSpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBufferSize {
        samples: u32,
    },
    EmptyIdentifier {
        field: String,
    },
    InvalidDryWetRatio {
        plugin_id: String,
    },
    InvalidThresholdMs {
        field: String,
    },
    DuplicatePluginId {
        plugin_id: String,
    },
    MissingTrack {
        track_id: String,
    },
    MissingBus {
        bus_id: String,
    },
    BusRouteCycle {
        bus_id: String,
    },
    PluginTrackMismatch {
        plugin_id: String,
        expected_track_id: String,
        actual_track_id: String,
    },
    LockedRuleProtected {
        plugin_id: String,
    },
    RuleNotFound {
        plugin_id: String,
    },
    OverrideConflictRejected {
        plugin_id: String,
    },
    NegativeEffectiveLatency {
        plugin_id: String,
        reported: u64,
        offset: i64,
    },
    ChecksumMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for PdcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率无效：{rate_hz} Hz，必须位于 8000 至 768000 Hz 之间"
                )
            }
            Self::InvalidBufferSize { samples } => {
                write!(
                    f,
                    "缓冲区大小无效：{samples} 采样点，必须位于 16 至 16384 之间"
                )
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 的标识符不能为空或仅包含空白字符")
            }
            Self::InvalidDryWetRatio { plugin_id } => {
                write!(
                    f,
                    "插件 {plugin_id} 的干湿比无效，必须为 0.0 至 1.0 之间的有限值"
                )
            }
            Self::InvalidThresholdMs { field } => {
                write!(f, "阈值字段 {field} 无效，必须为非负有限毫秒数")
            }
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "检测到重复的插件实例编号：{plugin_id}")
            }
            Self::MissingTrack { track_id } => {
                write!(f, "拓扑中不存在指定轨道：{track_id}")
            }
            Self::MissingBus { bus_id } => {
                write!(f, "拓扑中不存在指定总线：{bus_id}")
            }
            Self::BusRouteCycle { bus_id } => {
                write!(f, "检测到总线路由循环依赖，涉及总线：{bus_id}")
            }
            Self::PluginTrackMismatch {
                plugin_id,
                expected_track_id,
                actual_track_id,
            } => {
                write!(
                    f,
                    "插件 {plugin_id} 归属轨道不一致：期望 {expected_track_id}，实际为 {actual_track_id}"
                )
            }
            Self::LockedRuleProtected { plugin_id } => {
                write!(f, "插件 {plugin_id} 的手动覆写规则已锁定，禁止修改或移除")
            }
            Self::RuleNotFound { plugin_id } => {
                write!(f, "未找到插件 {plugin_id} 对应的手动覆写规则")
            }
            Self::OverrideConflictRejected { plugin_id } => {
                write!(
                    f,
                    "插件 {plugin_id} 的手动覆写与现场低延迟旁通规则冲突，严格策略已拒绝"
                )
            }
            Self::NegativeEffectiveLatency {
                plugin_id,
                reported,
                offset,
            } => {
                write!(
                    f,
                    "插件 {plugin_id} 计算出负有效延迟：上报 {reported} 采样点，手动偏移 {offset} 采样点"
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "补偿计划校验和不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for PdcSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginLatencyNode {
    pub id: PluginInstanceId,
    pub track_id: TrackId,
    pub display_name: String,
    pub category: PluginCategory,
    pub reported_latency_samples: u64,
    pub bypassed_by_user: bool,
    pub is_essential_for_monitoring: bool,
    pub has_zero_latency_variant: bool,
    pub order_index: usize,
    pub is_hardware_insert: bool,
    pub dry_wet_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackNode {
    pub id: TrackId,
    pub display_name: String,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub route_target: Option<BusId>,
    pub is_master: bool,
    pub is_parallel_group: bool,
    pub parallel_group_id: Option<String>,
    pub plugins: Vec<PluginLatencyNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainLink {
    pub source_track_id: TrackId,
    pub target_plugin_id: PluginInstanceId,
    pub target_track_id: TrackId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTopology {
    pub sample_rate_hz: u32,
    pub buffer_size_samples: u32,
    pub tracks: BTreeMap<TrackId, TrackNode>,
    pub bus_routes: BTreeMap<BusId, Option<BusId>>,
    pub sidechain_links: Vec<SidechainLink>,
}

impl SessionTopology {
    pub fn new(sample_rate_hz: u32, buffer_size_samples: u32) -> Result<Self, PdcSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_buffer_size(buffer_size_samples)?;
        Ok(Self {
            sample_rate_hz,
            buffer_size_samples,
            tracks: BTreeMap::new(),
            bus_routes: BTreeMap::new(),
            sidechain_links: Vec::new(),
        })
    }

    pub fn insert_track(&mut self, track: TrackNode) -> Result<(), PdcSpecError> {
        validate_identifier("track.id", &track.id.0)?;
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn insert_bus_route(
        &mut self,
        bus_id: BusId,
        target: Option<BusId>,
    ) -> Result<(), PdcSpecError> {
        validate_identifier("bus_id", &bus_id.0)?;
        if let Some(ref target_id) = target {
            validate_identifier("bus_target", &target_id.0)?;
        }
        self.bus_routes.insert(bus_id, target);
        Ok(())
    }

    pub fn add_sidechain_link(&mut self, link: SidechainLink) -> Result<(), PdcSpecError> {
        validate_identifier("sidechain.source_track_id", &link.source_track_id.0)?;
        validate_identifier("sidechain.target_plugin_id", &link.target_plugin_id.0)?;
        validate_identifier("sidechain.target_track_id", &link.target_track_id.0)?;
        self.sidechain_links.push(link);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), PdcSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_buffer_size(self.buffer_size_samples)?;

        let mut seen_plugins = BTreeSet::new();
        for (track_key, track) in &self.tracks {
            validate_identifier("track.id", &track_key.0)?;
            if let Some(ref target_bus) = track.route_target
                && !self.bus_routes.contains_key(target_bus)
            {
                return Err(PdcSpecError::MissingBus {
                    bus_id: target_bus.0.clone(),
                });
            }
            for plugin in &track.plugins {
                validate_identifier("plugin.id", &plugin.id.0)?;
                if plugin.track_id != *track_key {
                    return Err(PdcSpecError::PluginTrackMismatch {
                        plugin_id: plugin.id.0.clone(),
                        expected_track_id: track_key.0.clone(),
                        actual_track_id: plugin.track_id.0.clone(),
                    });
                }
                if !seen_plugins.insert(plugin.id.clone()) {
                    return Err(PdcSpecError::DuplicatePluginId {
                        plugin_id: plugin.id.0.clone(),
                    });
                }
                if !plugin.dry_wet_ratio.is_finite()
                    || plugin.dry_wet_ratio < 0.0
                    || plugin.dry_wet_ratio > 1.0
                {
                    return Err(PdcSpecError::InvalidDryWetRatio {
                        plugin_id: plugin.id.0.clone(),
                    });
                }
            }
        }

        self.detect_bus_cycles()?;

        for link in &self.sidechain_links {
            if !self.tracks.contains_key(&link.source_track_id) {
                return Err(PdcSpecError::MissingTrack {
                    track_id: link.source_track_id.0.clone(),
                });
            }
            if !self.tracks.contains_key(&link.target_track_id) {
                return Err(PdcSpecError::MissingTrack {
                    track_id: link.target_track_id.0.clone(),
                });
            }
        }

        Ok(())
    }

    fn detect_bus_cycles(&self) -> Result<(), PdcSpecError> {
        for start in self.bus_routes.keys() {
            let mut visited = BTreeSet::new();
            let mut current = Some(start);
            while let Some(bus_id) = current {
                if !visited.insert(bus_id.clone()) {
                    return Err(PdcSpecError::BusRouteCycle {
                        bus_id: bus_id.0.clone(),
                    });
                }
                match self.bus_routes.get(bus_id) {
                    Some(Some(next_bus)) => {
                        if !self.bus_routes.contains_key(next_bus) {
                            return Err(PdcSpecError::MissingBus {
                                bus_id: next_bus.0.clone(),
                            });
                        }
                        current = Some(next_bus);
                    }
                    Some(None) | None => {
                        current = None;
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualOverrideRule {
    pub rule_id: RuleId,
    pub plugin_id: PluginInstanceId,
    pub mode: OverrideMode,
    pub priority: u32,
    pub reason: String,
    pub preserve_on_bypass: bool,
    pub created_revision: u64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualOverrideRegistry {
    rules: BTreeMap<PluginInstanceId, ManualOverrideRule>,
    revision: u64,
}

impl Default for ManualOverrideRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ManualOverrideRegistry {
    pub fn new() -> Self {
        Self {
            rules: BTreeMap::new(),
            revision: 0,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn upsert_rule(&mut self, mut rule: ManualOverrideRule) -> Result<u64, PdcSpecError> {
        validate_identifier("rule.rule_id", &rule.rule_id.0)?;
        validate_identifier("rule.plugin_id", &rule.plugin_id.0)?;
        if let Some(existing) = self.rules.get(&rule.plugin_id)
            && existing.locked
        {
            return Err(PdcSpecError::LockedRuleProtected {
                plugin_id: rule.plugin_id.0.clone(),
            });
        }
        self.revision = self.revision.saturating_add(1);
        rule.created_revision = self.revision;
        self.rules.insert(rule.plugin_id.clone(), rule);
        Ok(self.revision)
    }

    pub fn remove_rule(
        &mut self,
        plugin_id: &PluginInstanceId,
    ) -> Result<ManualOverrideRule, PdcSpecError> {
        let Some(existing) = self.rules.get(plugin_id) else {
            return Err(PdcSpecError::RuleNotFound {
                plugin_id: plugin_id.0.clone(),
            });
        };
        if existing.locked {
            return Err(PdcSpecError::LockedRuleProtected {
                plugin_id: plugin_id.0.clone(),
            });
        }
        let Some(removed) = self.rules.remove(plugin_id) else {
            return Err(PdcSpecError::RuleNotFound {
                plugin_id: plugin_id.0.clone(),
            });
        };
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_locked(
        &mut self,
        plugin_id: &PluginInstanceId,
        locked: bool,
    ) -> Result<u64, PdcSpecError> {
        let Some(existing) = self.rules.get_mut(plugin_id) else {
            return Err(PdcSpecError::RuleNotFound {
                plugin_id: plugin_id.0.clone(),
            });
        };
        existing.locked = locked;
        self.revision = self.revision.saturating_add(1);
        Ok(self.revision)
    }

    pub fn clear_unlocked(&mut self) -> usize {
        let to_remove: Vec<PluginInstanceId> = self
            .rules
            .iter()
            .filter(|(_, rule)| !rule.locked)
            .map(|(id, _)| id.clone())
            .collect();
        let count = to_remove.len();
        for id in to_remove {
            self.rules.remove(&id);
        }
        if count > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        count
    }

    pub fn get_rule(&self, plugin_id: &PluginInstanceId) -> Option<&ManualOverrideRule> {
        self.rules.get(plugin_id)
    }

    pub fn rules(&self) -> &BTreeMap<PluginInstanceId, ManualOverrideRule> {
        &self.rules
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveLowLatencyPolicy {
    pub enabled: bool,
    pub scope: BypassScope,
    pub max_track_latency_samples: u64,
    pub max_track_latency_ms: f64,
    pub exempt_essential_monitoring: bool,
    pub exempt_categories: BTreeSet<PluginCategory>,
    pub drop_latency_on_bypass: bool,
    pub conflict_policy: ConflictResolutionPolicy,
    pub warn_total_latency_ms: f64,
    pub prefer_zero_latency_variant: bool,
    pub clamp_negative_offsets: bool,
}

impl LiveLowLatencyPolicy {
    pub fn validate(&self) -> Result<(), PdcSpecError> {
        if !self.max_track_latency_ms.is_finite() || self.max_track_latency_ms < 0.0 {
            return Err(PdcSpecError::InvalidThresholdMs {
                field: String::from("max_track_latency_ms"),
            });
        }
        if !self.warn_total_latency_ms.is_finite() || self.warn_total_latency_ms < 0.0 {
            return Err(PdcSpecError::InvalidThresholdMs {
                field: String::from("warn_total_latency_ms"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginCompensationDecision {
    pub plugin_id: PluginInstanceId,
    pub track_id: TrackId,
    pub reported_samples: u64,
    pub effective_samples: u64,
    pub action: CompensationAction,
    pub applied_override: Option<OverrideMode>,
    pub bypassed_for_low_latency: bool,
    pub used_zero_latency_variant: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackCompensationSummary {
    pub track_id: TrackId,
    pub display_name: String,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub low_latency_active: bool,
    pub total_reported_samples: u64,
    pub total_effective_samples: u64,
    pub path_latency_samples: u64,
    pub compensation_delay_samples: u64,
    pub effective_latency_ms: f64,
    pub roundtrip_latency_ms: f64,
    pub bypassed_plugin_count: usize,
    pub overridden_plugin_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyWarning {
    pub kind: LatencyWarningKind,
    pub track_id: Option<TrackId>,
    pub plugin_id: Option<PluginInstanceId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdcCompensationPlan {
    pub sample_rate_hz: u32,
    pub buffer_size_samples: u32,
    pub critical_path_latency_samples: u64,
    pub critical_path_latency_ms: f64,
    pub plugin_decisions: BTreeMap<PluginInstanceId, PluginCompensationDecision>,
    pub track_summaries: BTreeMap<TrackId, TrackCompensationSummary>,
    pub bus_latencies: BTreeMap<BusId, u64>,
    pub warnings: Vec<LatencyWarning>,
    pub plan_checksum_hex: String,
}

pub fn build_live_tracking_preset(sample_rate_hz: u32) -> LiveLowLatencyPolicy {
    let mut exempt = BTreeSet::new();
    exempt.insert(PluginCategory::Utility);
    exempt.insert(PluginCategory::Instrument);
    LiveLowLatencyPolicy {
        enabled: true,
        scope: BypassScope::ChainLiveLowLatency,
        max_track_latency_samples: ms_to_samples(3.0, sample_rate_hz),
        max_track_latency_ms: 3.0,
        exempt_essential_monitoring: true,
        exempt_categories: exempt,
        drop_latency_on_bypass: true,
        conflict_policy: ConflictResolutionPolicy::PreferLiveLowLatency,
        warn_total_latency_ms: 10.0,
        prefer_zero_latency_variant: true,
        clamp_negative_offsets: true,
    }
}

pub fn build_mixing_full_pdc_preset() -> LiveLowLatencyPolicy {
    LiveLowLatencyPolicy {
        enabled: false,
        scope: BypassScope::Disabled,
        max_track_latency_samples: u64::MAX,
        max_track_latency_ms: 500.0,
        exempt_essential_monitoring: true,
        exempt_categories: BTreeSet::new(),
        drop_latency_on_bypass: false,
        conflict_policy: ConflictResolutionPolicy::PreferManualOverride,
        warn_total_latency_ms: 60.0,
        prefer_zero_latency_variant: false,
        clamp_negative_offsets: true,
    }
}

pub fn build_mastering_strict_preset() -> LiveLowLatencyPolicy {
    LiveLowLatencyPolicy {
        enabled: false,
        scope: BypassScope::Disabled,
        max_track_latency_samples: u64::MAX,
        max_track_latency_ms: 1000.0,
        exempt_essential_monitoring: true,
        exempt_categories: BTreeSet::new(),
        drop_latency_on_bypass: false,
        conflict_policy: ConflictResolutionPolicy::StrictReject,
        warn_total_latency_ms: 120.0,
        prefer_zero_latency_variant: false,
        clamp_negative_offsets: false,
    }
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64) * 1000.0 / (sample_rate_hz as f64)
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let raw = (ms * (sample_rate_hz as f64) / 1000.0).round();
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else if raw >= u64::MAX as f64 {
        u64::MAX
    } else {
        raw as u64
    }
}

fn validate_sample_rate(rate_hz: u32) -> Result<(), PdcSpecError> {
    if !(8_000..=768_000).contains(&rate_hz) {
        return Err(PdcSpecError::InvalidSampleRate { rate_hz });
    }
    Ok(())
}

fn validate_buffer_size(samples: u32) -> Result<(), PdcSpecError> {
    if !(16..=16_384).contains(&samples) {
        return Err(PdcSpecError::InvalidBufferSize { samples });
    }
    Ok(())
}

fn validate_identifier(field: &str, value: &str) -> Result<(), PdcSpecError> {
    if value.trim().is_empty() {
        return Err(PdcSpecError::EmptyIdentifier {
            field: String::from(field),
        });
    }
    Ok(())
}

fn resolve_override_latency(
    plugin: &PluginLatencyNode,
    rule: &ManualOverrideRule,
    clamp_negative: bool,
    warnings: &mut Vec<LatencyWarning>,
) -> Result<(u64, String), PdcSpecError> {
    match rule.mode {
        OverrideMode::Auto => Ok((
            plugin.reported_latency_samples,
            String::from("遵循插件上报延迟"),
        )),
        OverrideMode::ZeroForced => {
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::ManualOverrideActive,
                track_id: Some(plugin.track_id.clone()),
                plugin_id: Some(plugin.id.clone()),
                message: format!("插件 {} 已强制手动覆写为零延迟补偿", plugin.display_name),
            });
            Ok((0, String::from("手动强制清零延迟")))
        }
        OverrideMode::FixedLatency(fixed) => {
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::ManualOverrideActive,
                track_id: Some(plugin.track_id.clone()),
                plugin_id: Some(plugin.id.clone()),
                message: format!(
                    "插件 {} 使用固定手动补偿值 {} 采样点",
                    plugin.display_name, fixed
                ),
            });
            if fixed > plugin.reported_latency_samples {
                warnings.push(LatencyWarning {
                    kind: LatencyWarningKind::OverrideExceedsReported,
                    track_id: Some(plugin.track_id.clone()),
                    plugin_id: Some(plugin.id.clone()),
                    message: format!(
                        "插件 {} 的固定覆写值 {} 超过上报延迟 {}",
                        plugin.display_name, fixed, plugin.reported_latency_samples
                    ),
                });
            }
            Ok((fixed, format!("手动固定补偿 {} 采样点", fixed)))
        }
        OverrideMode::ManualOffset(offset) => {
            let signed_base = i128::from(plugin.reported_latency_samples);
            let signed_total = signed_base.saturating_add(i128::from(offset));
            let effective = if signed_total < 0 {
                if clamp_negative {
                    warnings.push(LatencyWarning {
                        kind: LatencyWarningKind::NegativeClamped,
                        track_id: Some(plugin.track_id.clone()),
                        plugin_id: Some(plugin.id.clone()),
                        message: format!(
                            "插件 {} 的手动偏移 {} 导致负延迟，已钳制为 0 采样点",
                            plugin.display_name, offset
                        ),
                    });
                    0
                } else {
                    return Err(PdcSpecError::NegativeEffectiveLatency {
                        plugin_id: plugin.id.0.clone(),
                        reported: plugin.reported_latency_samples,
                        offset,
                    });
                }
            } else if signed_total > i128::from(u64::MAX) {
                u64::MAX
            } else {
                signed_total as u64
            };
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::ManualOverrideActive,
                track_id: Some(plugin.track_id.clone()),
                plugin_id: Some(plugin.id.clone()),
                message: format!(
                    "插件 {} 应用手动偏移 {:+} 采样点，生效延迟 {} 采样点",
                    plugin.display_name, offset, effective
                ),
            });
            if effective > plugin.reported_latency_samples {
                warnings.push(LatencyWarning {
                    kind: LatencyWarningKind::OverrideExceedsReported,
                    track_id: Some(plugin.track_id.clone()),
                    plugin_id: Some(plugin.id.clone()),
                    message: format!(
                        "插件 {} 的偏移后延迟 {} 超过上报延迟 {}",
                        plugin.display_name, effective, plugin.reported_latency_samples
                    ),
                });
            }
            Ok((effective, format!("手动偏移 {:+} 采样点", offset)))
        }
    }
}

fn should_apply_low_latency_to_track(track: &TrackNode, policy: &LiveLowLatencyPolicy) -> bool {
    if !policy.enabled {
        return false;
    }
    match policy.scope {
        BypassScope::Disabled => false,
        BypassScope::GlobalLiveLowLatency => !track.is_master,
        BypassScope::ChainLiveLowLatency | BypassScope::PluginOnly => {
            track.record_armed || track.input_monitoring
        }
    }
}

fn effective_bypass_threshold(policy: &LiveLowLatencyPolicy, sample_rate_hz: u32) -> u64 {
    let ms_samples = ms_to_samples(policy.max_track_latency_ms, sample_rate_hz);
    policy.max_track_latency_samples.min(ms_samples)
}

fn evaluate_single_plugin(
    plugin: &PluginLatencyNode,
    track_low_latency: bool,
    threshold_samples: u64,
    rule: Option<&ManualOverrideRule>,
    policy: &LiveLowLatencyPolicy,
    warnings: &mut Vec<LatencyWarning>,
) -> Result<PluginCompensationDecision, PdcSpecError> {
    if plugin.is_hardware_insert && rule.is_none() && plugin.reported_latency_samples == 0 {
        warnings.push(LatencyWarning {
            kind: LatencyWarningKind::UncompensatedHardwareInsert,
            track_id: Some(plugin.track_id.clone()),
            plugin_id: Some(plugin.id.clone()),
            message: format!(
                "硬件插入插件 {} 未上报延迟且无手动覆写规则",
                plugin.display_name
            ),
        });
    }

    let (base_override_samples, override_note) = if let Some(active_rule) = rule {
        let (val, txt) =
            resolve_override_latency(plugin, active_rule, policy.clamp_negative_offsets, warnings)?;
        (Some(val), Some(txt))
    } else {
        (None, None)
    };

    let candidate_latency = base_override_samples.unwrap_or(plugin.reported_latency_samples);
    let applied_override = rule.map(|r| r.mode);

    if plugin.bypassed_by_user {
        let preserve = rule.is_some_and(|r| r.preserve_on_bypass) || !policy.drop_latency_on_bypass;
        let (action, effective_samples, note) = if preserve {
            (
                CompensationAction::BypassPreserveLatency,
                candidate_latency,
                String::from("用户旁通但保留补偿延迟"),
            )
        } else {
            (
                CompensationAction::BypassDropLatency,
                0,
                String::from("用户旁通并释放补偿延迟"),
            )
        };
        return Ok(PluginCompensationDecision {
            plugin_id: plugin.id.clone(),
            track_id: plugin.track_id.clone(),
            reported_samples: plugin.reported_latency_samples,
            effective_samples,
            action,
            applied_override,
            bypassed_for_low_latency: false,
            used_zero_latency_variant: false,
            note,
        });
    }

    let exempt = (policy.exempt_essential_monitoring && plugin.is_essential_for_monitoring)
        || policy.exempt_categories.contains(&plugin.category);

    let wants_low_latency_bypass =
        track_low_latency && !exempt && candidate_latency > threshold_samples;

    if wants_low_latency_bypass {
        let has_active_manual = rule.is_some_and(|r| r.mode != OverrideMode::Auto);
        if has_active_manual {
            match policy.conflict_policy {
                ConflictResolutionPolicy::StrictReject => {
                    return Err(PdcSpecError::OverrideConflictRejected {
                        plugin_id: plugin.id.0.clone(),
                    });
                }
                ConflictResolutionPolicy::PreferManualOverride => {
                    return Ok(PluginCompensationDecision {
                        plugin_id: plugin.id.clone(),
                        track_id: plugin.track_id.clone(),
                        reported_samples: plugin.reported_latency_samples,
                        effective_samples: candidate_latency,
                        action: CompensationAction::KeepActive,
                        applied_override,
                        bypassed_for_low_latency: false,
                        used_zero_latency_variant: false,
                        note: format!(
                            "冲突仲裁保留手动覆写：{}",
                            override_note.unwrap_or_default()
                        ),
                    });
                }
                ConflictResolutionPolicy::PreferMinimumLatency => {
                    if candidate_latency == 0 {
                        return Ok(PluginCompensationDecision {
                            plugin_id: plugin.id.clone(),
                            track_id: plugin.track_id.clone(),
                            reported_samples: plugin.reported_latency_samples,
                            effective_samples: 0,
                            action: CompensationAction::KeepActive,
                            applied_override,
                            bypassed_for_low_latency: false,
                            used_zero_latency_variant: false,
                            note: String::from("冲突仲裁取最低延迟并保持手动清零"),
                        });
                    }
                }
                ConflictResolutionPolicy::PreferLiveLowLatency => {}
            }
        }

        if policy.prefer_zero_latency_variant && plugin.has_zero_latency_variant {
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::HighLatencyBypassed,
                track_id: Some(plugin.track_id.clone()),
                plugin_id: Some(plugin.id.clone()),
                message: format!(
                    "现场低延迟模式已将高延迟插件 {} 切换为零延迟替代版本",
                    plugin.display_name
                ),
            });
            return Ok(PluginCompensationDecision {
                plugin_id: plugin.id.clone(),
                track_id: plugin.track_id.clone(),
                reported_samples: plugin.reported_latency_samples,
                effective_samples: 0,
                action: CompensationAction::SubstituteZeroLatency,
                applied_override,
                bypassed_for_low_latency: true,
                used_zero_latency_variant: true,
                note: String::from("已切换为零延迟替代版本"),
            });
        }

        warnings.push(LatencyWarning {
            kind: LatencyWarningKind::HighLatencyBypassed,
            track_id: Some(plugin.track_id.clone()),
            plugin_id: Some(plugin.id.clone()),
            message: format!(
                "现场低延迟模式已旁通高延迟插件 {}（{} 采样点超过阈值 {}）",
                plugin.display_name, candidate_latency, threshold_samples
            ),
        });

        let (action, effective_samples, note) = if policy.drop_latency_on_bypass {
            (
                CompensationAction::BypassDropLatency,
                0,
                String::from("现场低延迟旁通并清零延迟"),
            )
        } else {
            (
                CompensationAction::BypassPreserveLatency,
                candidate_latency,
                String::from("现场低延迟旁通但保留原补偿延迟"),
            )
        };

        return Ok(PluginCompensationDecision {
            plugin_id: plugin.id.clone(),
            track_id: plugin.track_id.clone(),
            reported_samples: plugin.reported_latency_samples,
            effective_samples,
            action,
            applied_override,
            bypassed_for_low_latency: true,
            used_zero_latency_variant: false,
            note,
        });
    }

    if candidate_latency > 0 && plugin.dry_wet_ratio > 0.0 && plugin.dry_wet_ratio < 1.0 {
        warnings.push(LatencyWarning {
            kind: LatencyWarningKind::ParallelPhaseRisk,
            track_id: Some(plugin.track_id.clone()),
            plugin_id: Some(plugin.id.clone()),
            message: format!(
                "插件 {} 开启了并联干湿混合（{:.2}）且存在 {} 采样点延迟，存在梳状滤波风险",
                plugin.display_name, plugin.dry_wet_ratio, candidate_latency
            ),
        });
    }

    Ok(PluginCompensationDecision {
        plugin_id: plugin.id.clone(),
        track_id: plugin.track_id.clone(),
        reported_samples: plugin.reported_latency_samples,
        effective_samples: candidate_latency,
        action: CompensationAction::KeepActive,
        applied_override,
        bypassed_for_low_latency: false,
        used_zero_latency_variant: false,
        note: override_note.unwrap_or_else(|| String::from("正常运行并应用上报延迟")),
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x1000_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn compute_plan_checksum(
    sample_rate_hz: u32,
    buffer_size_samples: u32,
    critical_path_latency_samples: u64,
    plugin_decisions: &BTreeMap<PluginInstanceId, PluginCompensationDecision>,
    track_summaries: &BTreeMap<TrackId, TrackCompensationSummary>,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, &sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &buffer_size_samples.to_le_bytes());
    fnv1a_update(&mut hash, &critical_path_latency_samples.to_le_bytes());
    for (plugin_id, decision) in plugin_decisions {
        fnv1a_update(&mut hash, plugin_id.0.as_bytes());
        fnv1a_update(&mut hash, b"|");
        fnv1a_update(&mut hash, &decision.effective_samples.to_le_bytes());
        let action_code: u8 = match decision.action {
            CompensationAction::KeepActive => 1,
            CompensationAction::BypassDropLatency => 2,
            CompensationAction::BypassPreserveLatency => 3,
            CompensationAction::SubstituteZeroLatency => 4,
        };
        fnv1a_update(&mut hash, &[action_code]);
    }
    for (track_id, summary) in track_summaries {
        fnv1a_update(&mut hash, track_id.0.as_bytes());
        fnv1a_update(&mut hash, b"|");
        fnv1a_update(&mut hash, &summary.total_effective_samples.to_le_bytes());
        fnv1a_update(&mut hash, &summary.compensation_delay_samples.to_le_bytes());
    }
    format!("{hash:016x}")
}

pub fn evaluate_pdc_plan(
    topology: &SessionTopology,
    registry: &ManualOverrideRegistry,
    policy: &LiveLowLatencyPolicy,
) -> Result<PdcCompensationPlan, PdcSpecError> {
    topology.validate()?;
    policy.validate()?;

    let threshold_samples = effective_bypass_threshold(policy, topology.sample_rate_hz);
    let mut warnings = Vec::new();
    let mut plugin_decisions = BTreeMap::new();
    let mut track_effective_map: BTreeMap<TrackId, u64> = BTreeMap::new();
    let mut track_reported_map: BTreeMap<TrackId, u64> = BTreeMap::new();
    let mut track_bypassed_map: BTreeMap<TrackId, usize> = BTreeMap::new();
    let mut track_overridden_map: BTreeMap<TrackId, usize> = BTreeMap::new();
    let mut track_low_latency_map: BTreeMap<TrackId, bool> = BTreeMap::new();
    let mut bus_latencies: BTreeMap<BusId, u64> = BTreeMap::new();

    for bus_id in topology.bus_routes.keys() {
        bus_latencies.insert(bus_id.clone(), 0);
    }

    for (track_id, track) in &topology.tracks {
        let low_latency = should_apply_low_latency_to_track(track, policy);
        track_low_latency_map.insert(track_id.clone(), low_latency);

        let mut sorted_plugins: Vec<&PluginLatencyNode> = track.plugins.iter().collect();
        sorted_plugins.sort_by_key(|p| (p.order_index, &p.id.0));

        let mut total_reported: u64 = 0;
        let mut total_effective: u64 = 0;
        let mut bypassed_count: usize = 0;
        let mut overridden_count: usize = 0;

        for plugin in sorted_plugins {
            let rule = registry.get_rule(&plugin.id);
            let decision = evaluate_single_plugin(
                plugin,
                low_latency,
                threshold_samples,
                rule,
                policy,
                &mut warnings,
            )?;
            total_reported = total_reported.saturating_add(decision.reported_samples);
            total_effective = total_effective.saturating_add(decision.effective_samples);
            if decision.bypassed_for_low_latency {
                bypassed_count = bypassed_count.saturating_add(1);
            }
            if rule.is_some_and(|r| r.mode != OverrideMode::Auto) {
                overridden_count = overridden_count.saturating_add(1);
            }
            plugin_decisions.insert(plugin.id.clone(), decision);
        }

        track_reported_map.insert(track_id.clone(), total_reported);
        track_effective_map.insert(track_id.clone(), total_effective);
        track_bypassed_map.insert(track_id.clone(), bypassed_count);
        track_overridden_map.insert(track_id.clone(), overridden_count);

        if let Some(ref bus_id) = track.route_target {
            let entry = bus_latencies.entry(bus_id.clone()).or_insert(0);
            if total_effective > *entry {
                *entry = total_effective;
            }
        }
    }

    let bus_ids: Vec<BusId> = topology.bus_routes.keys().cloned().collect();
    for _ in 0..bus_ids.len() {
        let mut changed = false;
        for bus_id in &bus_ids {
            if let Some(Some(parent_bus)) = topology.bus_routes.get(bus_id) {
                let child_lat = bus_latencies.get(bus_id).copied().unwrap_or(0);
                let parent_entry = bus_latencies.entry(parent_bus.clone()).or_insert(0);
                if child_lat > *parent_entry {
                    *parent_entry = child_lat;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let mut parallel_groups: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
    let mut track_path_latencies: BTreeMap<TrackId, u64> = BTreeMap::new();
    let mut critical_path_latency_samples: u64 = 0;

    for (track_id, track) in &topology.tracks {
        let own_lat = track_effective_map.get(track_id).copied().unwrap_or(0);
        let bus_extra = if let Some(ref target_bus) = track.route_target {
            bus_latencies.get(target_bus).copied().unwrap_or(0)
        } else {
            0
        };
        let path_lat = own_lat.max(bus_extra);
        track_path_latencies.insert(track_id.clone(), path_lat);
        if path_lat > critical_path_latency_samples {
            critical_path_latency_samples = path_lat;
        }
        if track.is_parallel_group
            && let Some(ref group_id) = track.parallel_group_id
        {
            parallel_groups
                .entry(group_id.clone())
                .or_default()
                .insert(own_lat);
        }
    }

    for (group_id, latencies) in &parallel_groups {
        if latencies.len() > 1 {
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::ParallelPhaseRisk,
                track_id: None,
                plugin_id: None,
                message: format!(
                    "并联编组 {group_id} 内存在不一致的轨道有效延迟，可能导致相位抵消"
                ),
            });
        }
    }

    for link in &topology.sidechain_links {
        let src_lat = track_effective_map
            .get(&link.source_track_id)
            .copied()
            .unwrap_or(0);
        let tgt_lat = track_effective_map
            .get(&link.target_track_id)
            .copied()
            .unwrap_or(0);
        if src_lat != tgt_lat {
            warnings.push(LatencyWarning {
                kind: LatencyWarningKind::SidechainMismatch,
                track_id: Some(link.target_track_id.clone()),
                plugin_id: Some(link.target_plugin_id.clone()),
                message: format!(
                    "侧链源轨道 {}（{} 采样点）与目标轨道 {}（{} 采样点）延迟不一致",
                    link.source_track_id.0, src_lat, link.target_track_id.0, tgt_lat
                ),
            });
        }
    }

    let critical_path_latency_ms =
        samples_to_ms(critical_path_latency_samples, topology.sample_rate_hz);
    if critical_path_latency_ms > policy.warn_total_latency_ms {
        warnings.push(LatencyWarning {
            kind: LatencyWarningKind::ExcessiveTotalLatency,
            track_id: None,
            plugin_id: None,
            message: format!(
                "工程关键路径总延迟 {:.2} ms 超过告警阈值 {:.2} ms",
                critical_path_latency_ms, policy.warn_total_latency_ms
            ),
        });
    }

    let mut track_summaries = BTreeMap::new();
    let io_roundtrip_samples = u64::from(topology.buffer_size_samples).saturating_mul(2);

    for (track_id, track) in &topology.tracks {
        let own_effective = track_effective_map.get(track_id).copied().unwrap_or(0);
        let path_lat = track_path_latencies.get(track_id).copied().unwrap_or(0);
        let low_latency = track_low_latency_map
            .get(track_id)
            .copied()
            .unwrap_or(false);
        let compensation_delay = if low_latency {
            0
        } else {
            critical_path_latency_samples.saturating_sub(path_lat)
        };
        let effective_latency_ms = samples_to_ms(own_effective, topology.sample_rate_hz);
        let roundtrip_latency_ms = samples_to_ms(
            own_effective.saturating_add(io_roundtrip_samples),
            topology.sample_rate_hz,
        );

        track_summaries.insert(
            track_id.clone(),
            TrackCompensationSummary {
                track_id: track_id.clone(),
                display_name: track.display_name.clone(),
                record_armed: track.record_armed,
                input_monitoring: track.input_monitoring,
                low_latency_active: low_latency,
                total_reported_samples: track_reported_map.get(track_id).copied().unwrap_or(0),
                total_effective_samples: own_effective,
                path_latency_samples: path_lat,
                compensation_delay_samples: compensation_delay,
                effective_latency_ms,
                roundtrip_latency_ms,
                bypassed_plugin_count: track_bypassed_map.get(track_id).copied().unwrap_or(0),
                overridden_plugin_count: track_overridden_map.get(track_id).copied().unwrap_or(0),
            },
        );
    }

    let plan_checksum_hex = compute_plan_checksum(
        topology.sample_rate_hz,
        topology.buffer_size_samples,
        critical_path_latency_samples,
        &plugin_decisions,
        &track_summaries,
    );

    Ok(PdcCompensationPlan {
        sample_rate_hz: topology.sample_rate_hz,
        buffer_size_samples: topology.buffer_size_samples,
        critical_path_latency_samples,
        critical_path_latency_ms,
        plugin_decisions,
        track_summaries,
        bus_latencies,
        warnings,
        plan_checksum_hex,
    })
}

pub fn verify_plan_checksum(
    plan: &PdcCompensationPlan,
    expected_hex: &str,
) -> Result<(), PdcSpecError> {
    let actual = compute_plan_checksum(
        plan.sample_rate_hz,
        plan.buffer_size_samples,
        plan.critical_path_latency_samples,
        &plan.plugin_decisions,
        &plan.track_summaries,
    );
    if actual != expected_hex || plan.plan_checksum_hex != expected_hex {
        return Err(PdcSpecError::ChecksumMismatch {
            expected: String::from(expected_hex),
            actual,
        });
    }
    Ok(())
}

pub fn format_plan_summary(plan: &PdcCompensationPlan) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "插件延迟补偿计划：{} Hz / {} 采样点缓冲区",
        plan.sample_rate_hz, plan.buffer_size_samples
    ));
    lines.push(format!(
        "关键路径总延迟：{} 采样点（{:.2} ms）",
        plan.critical_path_latency_samples, plan.critical_path_latency_ms
    ));
    for summary in plan.track_summaries.values() {
        let mode_label = if summary.low_latency_active {
            "现场低延迟"
        } else {
            "完整补偿"
        };
        lines.push(format!(
            "轨道 {} [{}]：有效 {} 采样点，对齐延迟 {} 采样点，往返 {:.2} ms，旁通 {}，覆写 {}",
            summary.display_name,
            mode_label,
            summary.total_effective_samples,
            summary.compensation_delay_samples,
            summary.roundtrip_latency_ms,
            summary.bypassed_plugin_count,
            summary.overridden_plugin_count
        ));
    }
    lines.push(format!("校验和：{}", plan.plan_checksum_hex));
    lines.push(format!("告警总数：{}", plan.warnings.len()));
    lines.join("\n")
}

#[cfg(test)]
mod tests;
