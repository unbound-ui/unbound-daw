#[cfg(test)]
mod tests;

use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
    X16,
    X32,
}

impl OversamplingFactor {
    pub fn all() -> [Self; 6] {
        [Self::X1, Self::X2, Self::X4, Self::X8, Self::X16, Self::X32]
    }
    pub fn multiplier(self) -> u32 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
            Self::X32 => 32,
        }
    }
    pub fn stage_count(self) -> u8 {
        match self {
            Self::X1 => 0,
            Self::X2 => 1,
            Self::X4 => 2,
            Self::X8 => 3,
            Self::X16 => 4,
            Self::X32 => 5,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::X1 => "1x",
            Self::X2 => "2x",
            Self::X4 => "4x",
            Self::X8 => "8x",
            Self::X16 => "16x",
            Self::X32 => "32x",
        }
    }
    pub fn from_multiplier(value: u32) -> Result<Self, OversamplingSpecError> {
        match value {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            8 => Ok(Self::X8),
            16 => Ok(Self::X16),
            32 => Ok(Self::X32),
            other => Err(OversamplingSpecError::InvalidFactorMultiplier(other)),
        }
    }
    pub fn step_down(self) -> Self {
        match self {
            Self::X1 | Self::X2 => Self::X1,
            Self::X4 => Self::X2,
            Self::X8 => Self::X4,
            Self::X16 => Self::X8,
            Self::X32 => Self::X16,
        }
    }
    pub fn step_up(self) -> Self {
        match self {
            Self::X1 => Self::X2,
            Self::X2 => Self::X4,
            Self::X4 => Self::X8,
            Self::X8 => Self::X16,
            Self::X16 | Self::X32 => Self::X32,
        }
    }
    pub fn effective_rate_hz(self, base_sample_rate_hz: u32) -> u64 {
        u64::from(base_sample_rate_hz).saturating_mul(u64::from(self.multiplier()))
    }
}

impl fmt::Display for OversamplingFactor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExecutionTrack {
    Realtime,
    OfflineBounce,
    FreezeTrack,
    DraftPreview,
}

impl ExecutionTrack {
    pub fn all() -> [Self; 4] {
        [
            Self::Realtime,
            Self::OfflineBounce,
            Self::FreezeTrack,
            Self::DraftPreview,
        ]
    }
    pub fn is_offline_like(self) -> bool {
        matches!(self, Self::OfflineBounce | Self::FreezeTrack)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Realtime => "实时轨道",
            Self::OfflineBounce => "离线并轨",
            Self::FreezeTrack => "冻结渲染",
            Self::DraftPreview => "草稿预览",
        }
    }
}

impl fmt::Display for ExecutionTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterPhaseMode {
    ZeroLatencyIir,
    MinimumPhase,
    HybridPhase,
    LinearPhase,
}

impl FilterPhaseMode {
    pub fn all() -> [Self; 4] {
        [
            Self::ZeroLatencyIir,
            Self::MinimumPhase,
            Self::HybridPhase,
            Self::LinearPhase,
        ]
    }
    pub fn cpu_overhead_bps(self) -> u32 {
        match self {
            Self::ZeroLatencyIir => 10_000,
            Self::MinimumPhase => 11_200,
            Self::HybridPhase => 12_500,
            Self::LinearPhase => 14_800,
        }
    }
    pub fn latency_weight_bps(self) -> u32 {
        match self {
            Self::ZeroLatencyIir => 0,
            Self::MinimumPhase => 3_500,
            Self::HybridPhase => 6_500,
            Self::LinearPhase => 10_000,
        }
    }
    pub fn is_linear(self) -> bool {
        matches!(self, Self::LinearPhase)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ZeroLatencyIir => "零延迟IIR",
            Self::MinimumPhase => "最小相位",
            Self::HybridPhase => "混合相位",
            Self::LinearPhase => "线性相位",
        }
    }
}

impl fmt::Display for FilterPhaseMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityTier {
    Eco,
    Standard,
    High,
    Mastering,
    Ultra,
}

impl QualityTier {
    pub fn default_offline_factor(self) -> OversamplingFactor {
        match self {
            Self::Eco => OversamplingFactor::X2,
            Self::Standard => OversamplingFactor::X4,
            Self::High => OversamplingFactor::X8,
            Self::Mastering => OversamplingFactor::X16,
            Self::Ultra => OversamplingFactor::X32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCategory {
    Dynamics,
    Saturation,
    Equalizer,
    Limiter,
    Reverb,
    Delay,
    PitchTime,
    Synthesizer,
    Metering,
    Utility,
}

impl PluginCategory {
    pub fn base_priority_weight(self) -> u32 {
        match self {
            Self::Limiter => 100,
            Self::Saturation => 92,
            Self::Dynamics => 82,
            Self::Synthesizer => 76,
            Self::Equalizer => 68,
            Self::PitchTime => 62,
            Self::Reverb => 48,
            Self::Delay => 40,
            Self::Metering => 20,
            Self::Utility => 10,
        }
    }
    pub fn is_nonlinear_sensitive(self) -> bool {
        matches!(
            self,
            Self::Saturation | Self::Dynamics | Self::Limiter | Self::Synthesizer
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThermalState {
    Nominal,
    Warm,
    Throttled,
    Critical,
}

impl ThermalState {
    pub fn all() -> [Self; 4] {
        [Self::Nominal, Self::Warm, Self::Throttled, Self::Critical]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Warm => "偏热",
            Self::Throttled => "降频",
            Self::Critical => "过热",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyDecisionKind {
    Approved,
    DowngradedForCpu,
    DowngradedForLatency,
    DowngradedForThermal,
    DowngradedForMemory,
    DowngradedForLinearCap,
    UpgradedForOffline,
    PinnedByUser,
    HeldByHysteresis,
    RejectedByConstraint,
}

impl PolicyDecisionKind {
    pub fn is_downgrade(self) -> bool {
        matches!(
            self,
            Self::DowngradedForCpu
                | Self::DowngradedForLatency
                | Self::DowngradedForThermal
                | Self::DowngradedForMemory
                | Self::DowngradedForLinearCap
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Approved => "按策略放行",
            Self::DowngradedForCpu => "因CPU预算降档",
            Self::DowngradedForLatency => "因延迟预算降档",
            Self::DowngradedForThermal => "因温控限制降档",
            Self::DowngradedForMemory => "因内存预算降档",
            Self::DowngradedForLinearCap => "因线性相位并发上限调整",
            Self::UpgradedForOffline => "离线轨道升档",
            Self::PinnedByUser => "用户策略锁定",
            Self::HeldByHysteresis => "迟滞防抖保持",
            Self::RejectedByConstraint => "受约束拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackStrategy {
    NoneNeeded,
    StepDownOne,
    DropToBaseRate,
    SwitchToMinimumPhase,
    FreezeRecommended,
    BypassSuggested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionMode {
    NoChange,
    Crossfade,
    MuteAndFlush,
    DeferToTransportStop,
    Immediate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OversamplingSpecError {
    InvalidFactorMultiplier(u32),
    InvalidSampleRate(u32),
    InvalidBlockSize(u32),
    InvalidChannelCount(u16),
    EmptyPluginId,
    EmptyDisplayName,
    MissingFactorProfile(OversamplingFactor),
    MissingTrackEnvelope(ExecutionTrack),
    MissingThermalCap(ThermalState),
    InvalidBudgetBasisPoints {
        field: String,
        value: u32,
    },
    InvalidEnvelopeFactorOrder {
        track: ExecutionTrack,
        default_factor: OversamplingFactor,
        hard_cap_factor: OversamplingFactor,
    },
    InvalidPluginCapabilities(String),
    UnsupportedFactorForPlugin {
        plugin_id: String,
        factor: OversamplingFactor,
    },
    UnsupportedPhaseModeForPlugin {
        plugin_id: String,
        phase_mode: FilterPhaseMode,
    },
    PluginNotRegistered(String),
    DuplicatePluginId(String),
    AuditCapacityZero,
}

impl fmt::Display for OversamplingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFactorMultiplier(v) => write!(f, "不支持的过采样倍率：{v}"),
            Self::InvalidSampleRate(sr) => write!(f, "无效的采样率：{sr} Hz"),
            Self::InvalidBlockSize(bs) => write!(f, "无效的处理块大小：{bs}"),
            Self::InvalidChannelCount(ch) => write!(f, "无效的声道数：{ch}"),
            Self::EmptyPluginId => f.write_str("插件标识不能为空"),
            Self::EmptyDisplayName => f.write_str("插件显示名称不能为空"),
            Self::MissingFactorProfile(v) => write!(f, "缺少倍率 {v} 的成本画像配置"),
            Self::MissingTrackEnvelope(t) => write!(f, "缺少轨道「{t}」的预算包络"),
            Self::MissingThermalCap(s) => write!(f, "缺少温控「{}」上限", s.label()),
            Self::InvalidBudgetBasisPoints { field, value } => {
                write!(f, "预算字段「{field}」基点值无效：{value}")
            }
            Self::InvalidEnvelopeFactorOrder {
                track,
                default_factor,
                hard_cap_factor,
            } => write!(
                f,
                "轨道「{track}」默认倍率 {default_factor} 高于硬上限 {hard_cap_factor}"
            ),
            Self::InvalidPluginCapabilities(m) => write!(f, "插件能力声明无效：{m}"),
            Self::UnsupportedFactorForPlugin { plugin_id, factor } => {
                write!(f, "插件「{plugin_id}」不支持倍率 {factor}")
            }
            Self::UnsupportedPhaseModeForPlugin {
                plugin_id,
                phase_mode,
            } => write!(f, "插件「{plugin_id}」不支持相位「{phase_mode}」"),
            Self::PluginNotRegistered(id) => write!(f, "插件「{id}」尚未注册"),
            Self::DuplicatePluginId(id) => write!(f, "插件标识「{id}」已存在"),
            Self::AuditCapacityZero => f.write_str("审计日志容量必须大于 0"),
        }
    }
}

impl std::error::Error for OversamplingSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactorCostProfile {
    pub factor: OversamplingFactor,
    pub cpu_multiplier_bps: u32,
    pub fir_base_latency_samples: u32,
    pub iir_base_latency_samples: u32,
    pub memory_bytes_per_channel: u64,
    pub passband_ripple_mdb: u32,
    pub stopband_attenuation_db: u16,
    pub alias_suppression_db: u16,
    pub supported_tracks: BTreeSet<ExecutionTrack>,
}

impl FactorCostProfile {
    pub fn supports_track(&self, track: ExecutionTrack) -> bool {
        self.supported_tracks.contains(&track)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackBudgetEnvelope {
    pub track: ExecutionTrack,
    pub max_plugin_cpu_share_bps: u32,
    pub max_total_cpu_share_bps: u32,
    pub max_added_latency_samples: u32,
    pub max_memory_bytes_per_instance: u64,
    pub default_factor: OversamplingFactor,
    pub hard_cap_factor: OversamplingFactor,
    pub preferred_phase_mode: FilterPhaseMode,
    pub allow_linear_phase: bool,
    pub allow_auto_downgrade: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginOversamplingCapability {
    pub plugin_id: String,
    pub display_name: String,
    pub category: PluginCategory,
    pub base_cpu_cost_us_per_block: u64,
    pub nonlinear_harmonic_order: u8,
    pub supported_factors: BTreeSet<OversamplingFactor>,
    pub supported_phase_modes: BTreeSet<FilterPhaseMode>,
    pub recommended_realtime_factor: OversamplingFactor,
    pub recommended_offline_factor: OversamplingFactor,
    pub fixed_internal_latency_samples: u32,
    pub base_memory_bytes: u64,
    pub bypass_allowed_when_over_budget: bool,
    pub supports_dynamic_switch: bool,
}

impl PluginOversamplingCapability {
    pub fn validate(&self) -> Result<(), OversamplingSpecError> {
        if self.plugin_id.trim().is_empty() {
            return Err(OversamplingSpecError::EmptyPluginId);
        }
        if self.display_name.trim().is_empty() {
            return Err(OversamplingSpecError::EmptyDisplayName);
        }
        if self.supported_factors.is_empty() || self.supported_phase_modes.is_empty() {
            return Err(OversamplingSpecError::InvalidPluginCapabilities(format!(
                "插件「{}」能力集合不能为空",
                self.plugin_id
            )));
        }
        for f in [
            self.recommended_realtime_factor,
            self.recommended_offline_factor,
        ] {
            if !self.supported_factors.contains(&f) {
                return Err(OversamplingSpecError::UnsupportedFactorForPlugin {
                    plugin_id: self.plugin_id.clone(),
                    factor: f,
                });
            }
        }
        Ok(())
    }

    pub fn highest_supported_at_or_below(&self, cap: OversamplingFactor) -> OversamplingFactor {
        let mut best = None;
        for f in self.supported_factors.iter().copied() {
            if f <= cap {
                best = Some(f);
            }
        }
        match best {
            Some(found) => found,
            None => match self.supported_factors.iter().copied().next() {
                Some(first) => first,
                None => OversamplingFactor::X1,
            },
        }
    }

    pub fn supports_phase(&self, mode: FilterPhaseMode) -> bool {
        self.supported_phase_modes.contains(&mode)
    }

    pub fn priority_score(&self) -> u32 {
        self.category
            .base_priority_weight()
            .saturating_add(u32::from(self.nonlinear_harmonic_order).saturating_mul(6))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPolicyOverride {
    pub plugin_id: String,
    pub pinned_realtime_factor: Option<OversamplingFactor>,
    pub pinned_offline_factor: Option<OversamplingFactor>,
    pub preferred_phase: Option<FilterPhaseMode>,
    pub lock_quality_even_over_budget: bool,
    pub max_latency_override_samples: Option<u32>,
}

impl UserPolicyOverride {
    pub fn pinned_factor_for(&self, track: ExecutionTrack) -> Option<OversamplingFactor> {
        if track.is_offline_like() {
            self.pinned_offline_factor
        } else {
            self.pinned_realtime_factor
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRuntimeContext {
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub channel_count: u16,
    pub active_track: ExecutionTrack,
    pub system_cpu_load_bps: u32,
    pub existing_daw_cpu_bps: u32,
    pub current_total_latency_samples: u32,
    pub max_session_latency_samples: u32,
    pub available_memory_bytes: u64,
    pub thermal_state: ThermalState,
    pub is_transport_playing: bool,
    pub is_low_latency_monitoring_active: bool,
    pub active_linear_phase_instances: usize,
    pub sequence_tick: u64,
}

impl SessionRuntimeContext {
    pub fn validate(&self) -> Result<(), OversamplingSpecError> {
        if !(8_000..=768_000).contains(&self.sample_rate_hz) {
            return Err(OversamplingSpecError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if !(16..=16_384).contains(&self.block_size_samples) {
            return Err(OversamplingSpecError::InvalidBlockSize(
                self.block_size_samples,
            ));
        }
        if !(1..=64).contains(&self.channel_count) {
            return Err(OversamplingSpecError::InvalidChannelCount(
                self.channel_count,
            ));
        }
        if self.system_cpu_load_bps > 10_000 {
            return Err(OversamplingSpecError::InvalidBudgetBasisPoints {
                field: "system_cpu_load_bps".to_string(),
                value: self.system_cpu_load_bps,
            });
        }
        if self.existing_daw_cpu_bps > 10_000 {
            return Err(OversamplingSpecError::InvalidBudgetBasisPoints {
                field: "existing_daw_cpu_bps".to_string(),
                value: self.existing_daw_cpu_bps,
            });
        }
        Ok(())
    }

    pub fn block_duration_us(&self) -> u64 {
        estimate_block_duration_us(self.sample_rate_hz, self.block_size_samples)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualTrackPolicyConfig {
    pub version: u32,
    pub global_default_realtime_factor: OversamplingFactor,
    pub global_default_offline_factor: OversamplingFactor,
    pub cpu_headroom_reserve_bps: u32,
    pub hysteresis_margin_bps: u32,
    pub min_switch_cooldown_ticks: u64,
    pub max_concurrent_linear_phase_instances: usize,
    pub low_latency_monitoring_cap_samples: u32,
    pub max_audit_events: usize,
    pub factor_profiles: BTreeMap<OversamplingFactor, FactorCostProfile>,
    pub track_envelopes: BTreeMap<ExecutionTrack, TrackBudgetEnvelope>,
    pub category_default_tiers: BTreeMap<PluginCategory, QualityTier>,
    pub thermal_factor_caps: BTreeMap<ThermalState, OversamplingFactor>,
}

impl DualTrackPolicyConfig {
    pub fn validate(&self) -> Result<(), OversamplingSpecError> {
        if self.cpu_headroom_reserve_bps > 10_000 {
            return Err(OversamplingSpecError::InvalidBudgetBasisPoints {
                field: "cpu_headroom_reserve_bps".to_string(),
                value: self.cpu_headroom_reserve_bps,
            });
        }
        if self.hysteresis_margin_bps > 10_000 {
            return Err(OversamplingSpecError::InvalidBudgetBasisPoints {
                field: "hysteresis_margin_bps".to_string(),
                value: self.hysteresis_margin_bps,
            });
        }
        if self.max_audit_events == 0 {
            return Err(OversamplingSpecError::AuditCapacityZero);
        }
        for factor in OversamplingFactor::all() {
            if !self.factor_profiles.contains_key(&factor) {
                return Err(OversamplingSpecError::MissingFactorProfile(factor));
            }
        }
        for track in ExecutionTrack::all() {
            let env = self
                .track_envelopes
                .get(&track)
                .ok_or(OversamplingSpecError::MissingTrackEnvelope(track))?;
            if env.max_plugin_cpu_share_bps > 10_000 || env.max_total_cpu_share_bps > 10_000 {
                return Err(OversamplingSpecError::InvalidBudgetBasisPoints {
                    field: format!("{track}.cpu_share_bps"),
                    value: env
                        .max_plugin_cpu_share_bps
                        .max(env.max_total_cpu_share_bps),
                });
            }
            if env.default_factor > env.hard_cap_factor {
                return Err(OversamplingSpecError::InvalidEnvelopeFactorOrder {
                    track,
                    default_factor: env.default_factor,
                    hard_cap_factor: env.hard_cap_factor,
                });
            }
        }
        for state in ThermalState::all() {
            if !self.thermal_factor_caps.contains_key(&state) {
                return Err(OversamplingSpecError::MissingThermalCap(state));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostEstimate {
    pub factor: OversamplingFactor,
    pub phase_mode: FilterPhaseMode,
    pub effective_sample_rate_hz: u64,
    pub estimated_cpu_us_per_block: u64,
    pub estimated_cpu_share_bps: u32,
    pub added_latency_samples: u32,
    pub total_latency_samples: u32,
    pub estimated_memory_bytes: u64,
    pub alias_suppression_db: u16,
    pub stopband_attenuation_db: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyDecision {
    pub plugin_id: String,
    pub track: ExecutionTrack,
    pub requested_factor: OversamplingFactor,
    pub selected_factor: OversamplingFactor,
    pub selected_phase_mode: FilterPhaseMode,
    pub decision_kind: PolicyDecisionKind,
    pub fallback_strategy: FallbackStrategy,
    pub transition_mode: TransitionMode,
    pub estimate: CostEstimate,
    pub reason_summary: String,
    pub violated_constraints: Vec<String>,
    pub degraded_from_preferred: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceRuntimeState {
    pub plugin_id: String,
    pub active_factor: OversamplingFactor,
    pub active_phase_mode: FilterPhaseMode,
    pub last_switch_tick: u64,
    pub last_cpu_share_bps: u32,
    pub last_latency_samples: u32,
    pub last_memory_bytes: u64,
    pub consecutive_over_budget_ticks: u32,
    pub consecutive_under_budget_ticks: u32,
    pub total_switches: u64,
    pub total_downgrades: u64,
    pub total_upgrades: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAllocationEntry {
    pub plugin_id: String,
    pub display_name: String,
    pub category: PluginCategory,
    pub assigned_factor: OversamplingFactor,
    pub assigned_phase_mode: FilterPhaseMode,
    pub cpu_share_bps: u32,
    pub latency_samples: u32,
    pub memory_bytes: u64,
    pub priority_score: u32,
    pub was_downgraded: bool,
    pub bypass_recommended: bool,
    pub reason_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionBudgetReport {
    pub track: ExecutionTrack,
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub total_cpu_budget_bps: u32,
    pub allocated_cpu_bps: u32,
    pub remaining_cpu_bps: u32,
    pub peak_added_latency_samples: u32,
    pub total_memory_bytes: u64,
    pub linear_phase_instance_count: usize,
    pub downgraded_plugin_count: usize,
    pub bypassed_recommendation_count: usize,
    pub entries: Vec<BudgetAllocationEntry>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditEvent {
    pub sequence_tick: u64,
    pub plugin_id: String,
    pub track: ExecutionTrack,
    pub previous_factor: OversamplingFactor,
    pub new_factor: OversamplingFactor,
    pub previous_phase: FilterPhaseMode,
    pub new_phase: FilterPhaseMode,
    pub decision_kind: PolicyDecisionKind,
    pub cpu_share_bps: u32,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicySummarySnapshot {
    pub total_registered_plugins: usize,
    pub total_active_instances: usize,
    pub total_switches: u64,
    pub total_downgrades: u64,
    pub total_upgrades: u64,
    pub active_by_factor: BTreeMap<OversamplingFactor, usize>,
    pub active_by_phase: BTreeMap<FilterPhaseMode, usize>,
    pub total_estimated_cpu_bps: u32,
    pub total_estimated_memory_bytes: u64,
    pub audit_event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualTrackPlanDiff {
    pub plugin_id: String,
    pub realtime_factor: OversamplingFactor,
    pub offline_factor: OversamplingFactor,
    pub realtime_phase: FilterPhaseMode,
    pub offline_phase: FilterPhaseMode,
    pub factor_ratio_num: u32,
    pub latency_delta_samples: i64,
    pub cpu_share_delta_bps: i64,
    pub memory_delta_bytes: i128,
}

#[derive(Debug, Clone)]
pub struct OversamplingPolicyEngine {
    config: DualTrackPolicyConfig,
    plugins: BTreeMap<String, PluginOversamplingCapability>,
    overrides: BTreeMap<String, UserPolicyOverride>,
    runtime_states: BTreeMap<String, InstanceRuntimeState>,
    audit_events: Vec<PolicyAuditEvent>,
}

impl OversamplingPolicyEngine {
    pub fn with_default_config() -> Self {
        Self {
            config: default_policy_config(),
            plugins: BTreeMap::new(),
            overrides: BTreeMap::new(),
            runtime_states: BTreeMap::new(),
            audit_events: Vec::new(),
        }
    }

    pub fn new(config: DualTrackPolicyConfig) -> Result<Self, OversamplingSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            plugins: BTreeMap::new(),
            overrides: BTreeMap::new(),
            runtime_states: BTreeMap::new(),
            audit_events: Vec::new(),
        })
    }

    pub fn config(&self) -> &DualTrackPolicyConfig {
        &self.config
    }

    pub fn register_plugin(
        &mut self,
        cap: PluginOversamplingCapability,
    ) -> Result<(), OversamplingSpecError> {
        cap.validate()?;
        if self.plugins.contains_key(&cap.plugin_id) {
            return Err(OversamplingSpecError::DuplicatePluginId(cap.plugin_id));
        }
        self.plugins.insert(cap.plugin_id.clone(), cap);
        Ok(())
    }

    pub fn upsert_plugin(
        &mut self,
        cap: PluginOversamplingCapability,
    ) -> Result<(), OversamplingSpecError> {
        cap.validate()?;
        self.plugins.insert(cap.plugin_id.clone(), cap);
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: &str) -> bool {
        let removed = self.plugins.remove(plugin_id).is_some();
        if removed {
            self.overrides.remove(plugin_id);
            self.runtime_states.remove(plugin_id);
        }
        removed
    }

    pub fn registered_plugin_ids(&self) -> Vec<String> {
        self.plugins.keys().cloned().collect()
    }

    pub fn set_user_override(
        &mut self,
        ov: UserPolicyOverride,
    ) -> Result<(), OversamplingSpecError> {
        let plugin = self.get_plugin_or_err(&ov.plugin_id)?;
        for factor in [ov.pinned_realtime_factor, ov.pinned_offline_factor]
            .into_iter()
            .flatten()
        {
            if !plugin.supported_factors.contains(&factor) {
                return Err(OversamplingSpecError::UnsupportedFactorForPlugin {
                    plugin_id: ov.plugin_id,
                    factor,
                });
            }
        }
        if let Some(phase_mode) = ov.preferred_phase {
            if !plugin.supported_phase_modes.contains(&phase_mode) {
                return Err(OversamplingSpecError::UnsupportedPhaseModeForPlugin {
                    plugin_id: ov.plugin_id,
                    phase_mode,
                });
            }
        }
        self.overrides.insert(ov.plugin_id.clone(), ov);
        Ok(())
    }

    pub fn clear_user_override(&mut self, plugin_id: &str) -> bool {
        self.overrides.remove(plugin_id).is_some()
    }

    pub fn user_override(&self, plugin_id: &str) -> Option<&UserPolicyOverride> {
        self.overrides.get(plugin_id)
    }

    pub fn audit_log(&self) -> &[PolicyAuditEvent] {
        &self.audit_events
    }

    fn get_plugin_or_err(
        &self,
        plugin_id: &str,
    ) -> Result<&PluginOversamplingCapability, OversamplingSpecError> {
        match self.plugins.get(plugin_id) {
            Some(p) => Ok(p),
            None => Err(OversamplingSpecError::PluginNotRegistered(
                plugin_id.to_string(),
            )),
        }
    }

    pub fn estimate_cost(
        &self,
        plugin_id: &str,
        factor: OversamplingFactor,
        phase_mode: FilterPhaseMode,
        ctx: &SessionRuntimeContext,
    ) -> Result<CostEstimate, OversamplingSpecError> {
        ctx.validate()?;
        let plugin = self.get_plugin_or_err(plugin_id)?;
        if !plugin.supported_factors.contains(&factor) {
            return Err(OversamplingSpecError::UnsupportedFactorForPlugin {
                plugin_id: plugin.plugin_id.clone(),
                factor,
            });
        }
        if !plugin.supported_phase_modes.contains(&phase_mode) {
            return Err(OversamplingSpecError::UnsupportedPhaseModeForPlugin {
                plugin_id: plugin.plugin_id.clone(),
                phase_mode,
            });
        }
        self.estimate_cost_inner(plugin, factor, phase_mode, ctx)
    }

    fn estimate_cost_inner(
        &self,
        plugin: &PluginOversamplingCapability,
        factor: OversamplingFactor,
        phase_mode: FilterPhaseMode,
        ctx: &SessionRuntimeContext,
    ) -> Result<CostEstimate, OversamplingSpecError> {
        let profile = self
            .config
            .factor_profiles
            .get(&factor)
            .ok_or(OversamplingSpecError::MissingFactorProfile(factor))?;
        let block_us = ctx.block_duration_us().max(1);
        let scaled = plugin
            .base_cpu_cost_us_per_block
            .saturating_mul(u64::from(profile.cpu_multiplier_bps))
            / 10_000;
        let phase_us = scaled.saturating_mul(u64::from(phase_mode.cpu_overhead_bps())) / 10_000;
        let ch = u64::from(ctx.channel_count.max(1));
        let cpu_us = (phase_us.saturating_mul(ch) / 2).max(1);
        let cpu_share = (cpu_us.saturating_mul(10_000) / block_us).min(10_000) as u32;
        let added_lat = if factor == OversamplingFactor::X1 {
            0
        } else if phase_mode == FilterPhaseMode::ZeroLatencyIir {
            profile.iir_base_latency_samples
        } else if phase_mode.is_linear() {
            profile.fir_base_latency_samples
        } else {
            profile
                .fir_base_latency_samples
                .saturating_mul(phase_mode.latency_weight_bps())
                / 10_000
        };
        Ok(CostEstimate {
            factor,
            phase_mode,
            effective_sample_rate_hz: factor.effective_rate_hz(ctx.sample_rate_hz),
            estimated_cpu_us_per_block: cpu_us,
            estimated_cpu_share_bps: cpu_share,
            added_latency_samples: added_lat,
            total_latency_samples: plugin
                .fixed_internal_latency_samples
                .saturating_add(added_lat),
            estimated_memory_bytes: plugin
                .base_memory_bytes
                .saturating_add(profile.memory_bytes_per_channel.saturating_mul(ch)),
            alias_suppression_db: profile.alias_suppression_db,
            stopband_attenuation_db: profile.stopband_attenuation_db,
        })
    }

    pub fn evaluate_plugin(
        &self,
        plugin_id: &str,
        ctx: &SessionRuntimeContext,
    ) -> Result<PolicyDecision, OversamplingSpecError> {
        ctx.validate()?;
        let plugin = self.get_plugin_or_err(plugin_id)?;
        let env = self.config.track_envelopes.get(&ctx.active_track).ok_or(
            OversamplingSpecError::MissingTrackEnvelope(ctx.active_track),
        )?;
        let user_ov = self.overrides.get(plugin_id);
        let prev = self.runtime_states.get(plugin_id);
        let tier = match self.config.category_default_tiers.get(&plugin.category) {
            Some(t) => *t,
            None => QualityTier::Standard,
        };
        let base_req = match user_ov.and_then(|ov| ov.pinned_factor_for(ctx.active_track)) {
            Some(pinned) => pinned,
            None if ctx.active_track.is_offline_like() => plugin
                .recommended_offline_factor
                .max(tier.default_offline_factor()),
            None if ctx.active_track == ExecutionTrack::DraftPreview => {
                plugin.recommended_realtime_factor.min(env.default_factor)
            }
            None => plugin.recommended_realtime_factor,
        };
        let req_f = plugin.highest_supported_at_or_below(base_req);
        let want_ph = match user_ov.and_then(|ov| ov.preferred_phase) {
            Some(p) => p,
            None => env.preferred_phase_mode,
        };
        let mut sel_ph = select_supported_phase(plugin, want_ph, env.allow_linear_phase);
        let mut sel_f = req_f;
        let mut violations = Vec::new();
        let mut kind =
            if ctx.active_track.is_offline_like() && req_f > plugin.recommended_realtime_factor {
                PolicyDecisionKind::UpgradedForOffline
            } else {
                PolicyDecisionKind::Approved
            };
        let mut fallback = FallbackStrategy::NoneNeeded;

        let locked = match user_ov {
            Some(ov) => {
                ov.lock_quality_even_over_budget && ov.pinned_factor_for(ctx.active_track).is_some()
            }
            None => false,
        };
        if locked {
            let estimate = self.estimate_cost_inner(plugin, sel_f, sel_ph, ctx)?;
            if estimate.estimated_cpu_share_bps > env.max_plugin_cpu_share_bps {
                violations.push(format!(
                    "CPU {}bps 超过单插件上限",
                    estimate.estimated_cpu_share_bps
                ));
            }
            let transition_mode = choose_transition_mode(
                prev,
                sel_f,
                sel_ph,
                ctx.is_transport_playing,
                plugin.supports_dynamic_switch,
            );
            return Ok(PolicyDecision {
                plugin_id: plugin.plugin_id.clone(),
                track: ctx.active_track,
                requested_factor: req_f,
                selected_factor: sel_f,
                selected_phase_mode: sel_ph,
                decision_kind: PolicyDecisionKind::PinnedByUser,
                fallback_strategy: FallbackStrategy::NoneNeeded,
                transition_mode,
                estimate,
                reason_summary: "已遵循用户锁定倍率策略".to_string(),
                violated_constraints: violations,
                degraded_from_preferred: false,
            });
        }

        if sel_f > env.hard_cap_factor {
            let capped = plugin.highest_supported_at_or_below(env.hard_cap_factor);
            if capped < sel_f {
                violations.push(format!("轨道硬上限限制为 {capped}"));
                sel_f = capped;
                kind = PolicyDecisionKind::DowngradedForCpu;
                fallback = FallbackStrategy::StepDownOne;
            }
        }
        if let Some(p) = self.config.factor_profiles.get(&sel_f) {
            if !p.supports_track(ctx.active_track) {
                while sel_f > OversamplingFactor::X1 {
                    let next = plugin.highest_supported_at_or_below(sel_f.step_down());
                    if next == sel_f {
                        break;
                    }
                    sel_f = next;
                    if let Some(np) = self.config.factor_profiles.get(&sel_f) {
                        if np.supports_track(ctx.active_track) {
                            break;
                        }
                    }
                }
                violations.push("目标倍率不支持当前轨道".to_string());
                kind = PolicyDecisionKind::DowngradedForCpu;
                fallback = FallbackStrategy::DropToBaseRate;
            }
        }
        if !ctx.active_track.is_offline_like() {
            if let Some(tcap) = self
                .config
                .thermal_factor_caps
                .get(&ctx.thermal_state)
                .copied()
            {
                if sel_f > tcap {
                    let capped = plugin.highest_supported_at_or_below(tcap);
                    if capped < sel_f {
                        violations.push(format!(
                            "温控「{}」限制为 {capped}",
                            ctx.thermal_state.label()
                        ));
                        sel_f = capped;
                        kind = PolicyDecisionKind::DowngradedForThermal;
                        fallback = FallbackStrategy::StepDownOne;
                    }
                }
            }
        }
        if sel_ph.is_linear()
            && !ctx.active_track.is_offline_like()
            && ctx.active_linear_phase_instances
                >= self.config.max_concurrent_linear_phase_instances
        {
            let alt = select_supported_phase(plugin, FilterPhaseMode::MinimumPhase, false);
            if alt != sel_ph {
                sel_ph = alt;
                violations.push("线性相位实例数达上限，切换为最小相位".to_string());
                if !kind.is_downgrade() {
                    kind = PolicyDecisionKind::DowngradedForLinearCap;
                    fallback = FallbackStrategy::SwitchToMinimumPhase;
                }
            }
        }

        let lat_cap = match user_ov.and_then(|ov| ov.max_latency_override_samples) {
            Some(v) => v,
            None => env.max_added_latency_samples,
        };
        let eff_lat_cap =
            if ctx.is_low_latency_monitoring_active && !ctx.active_track.is_offline_like() {
                lat_cap.min(self.config.low_latency_monitoring_cap_samples)
            } else {
                lat_cap
            };
        let mut estimate = self.estimate_cost_inner(plugin, sel_f, sel_ph, ctx)?;
        let cpu_ceiling = self.compute_available_cpu_ceiling_bps(env, ctx);

        if env.allow_auto_downgrade {
            for _ in 0..12u8 {
                let over_cpu = estimate.estimated_cpu_share_bps > env.max_plugin_cpu_share_bps
                    || estimate.estimated_cpu_share_bps > cpu_ceiling;
                let over_lat = estimate.added_latency_samples > eff_lat_cap
                    || (ctx.max_session_latency_samples > 0
                        && ctx
                            .current_total_latency_samples
                            .saturating_add(estimate.added_latency_samples)
                            > ctx.max_session_latency_samples);
                let over_mem = estimate.estimated_memory_bytes > env.max_memory_bytes_per_instance
                    || (ctx.available_memory_bytes > 0
                        && estimate.estimated_memory_bytes > ctx.available_memory_bytes);
                if !over_cpu && !over_lat && !over_mem {
                    break;
                }
                if over_lat && sel_ph.is_linear() {
                    let alt = select_supported_phase(plugin, FilterPhaseMode::MinimumPhase, false);
                    if alt != sel_ph {
                        sel_ph = alt;
                        violations.push("延迟超限，线性相位切换为最小相位".to_string());
                        kind = PolicyDecisionKind::DowngradedForLatency;
                        fallback = FallbackStrategy::SwitchToMinimumPhase;
                        estimate = self.estimate_cost_inner(plugin, sel_f, sel_ph, ctx)?;
                        continue;
                    }
                }
                let next = plugin.highest_supported_at_or_below(sel_f.step_down());
                if next == sel_f {
                    if over_cpu {
                        violations.push(format!("已达最低倍率 {sel_f}，CPU 仍超预算"));
                        fallback = if plugin.bypass_allowed_when_over_budget {
                            FallbackStrategy::BypassSuggested
                        } else {
                            FallbackStrategy::FreezeRecommended
                        };
                        kind = PolicyDecisionKind::RejectedByConstraint;
                    } else if over_lat {
                        violations.push(format!("已达最低倍率 {sel_f}，延迟仍超限"));
                        fallback = FallbackStrategy::FreezeRecommended;
                        kind = PolicyDecisionKind::DowngradedForLatency;
                    } else {
                        violations.push(format!("已达最低倍率 {sel_f}，内存仍超限"));
                        fallback = FallbackStrategy::FreezeRecommended;
                        kind = PolicyDecisionKind::DowngradedForMemory;
                    }
                    break;
                }
                sel_f = next;
                kind = if over_cpu {
                    violations.push("CPU 预算不足，自动降档".to_string());
                    PolicyDecisionKind::DowngradedForCpu
                } else if over_lat {
                    violations.push("延迟超限，自动降档".to_string());
                    PolicyDecisionKind::DowngradedForLatency
                } else {
                    violations.push("内存预算不足，自动降档".to_string());
                    PolicyDecisionKind::DowngradedForMemory
                };
                fallback = FallbackStrategy::StepDownOne;
                estimate = self.estimate_cost_inner(plugin, sel_f, sel_ph, ctx)?;
            }
        }

        if let Some(p) = prev {
            let cooldown = ctx.sequence_tick.saturating_sub(p.last_switch_tick)
                < self.config.min_switch_cooldown_ticks;
            if cooldown && sel_f > p.active_factor && !ctx.active_track.is_offline_like() {
                if estimate
                    .estimated_cpu_share_bps
                    .saturating_add(self.config.hysteresis_margin_bps)
                    > cpu_ceiling
                {
                    sel_f = p.active_factor;
                    sel_ph = p.active_phase_mode;
                    estimate = self.estimate_cost_inner(plugin, sel_f, sel_ph, ctx)?;
                    kind = PolicyDecisionKind::HeldByHysteresis;
                    fallback = FallbackStrategy::NoneNeeded;
                }
            }
        }

        let transition_mode = choose_transition_mode(
            prev,
            sel_f,
            sel_ph,
            ctx.is_transport_playing,
            plugin.supports_dynamic_switch,
        );
        let reason_summary = build_decision_reason(kind, req_f, sel_f, sel_ph, &violations);
        Ok(PolicyDecision {
            plugin_id: plugin.plugin_id.clone(),
            track: ctx.active_track,
            requested_factor: req_f,
            selected_factor: sel_f,
            selected_phase_mode: sel_ph,
            decision_kind: kind,
            fallback_strategy: fallback,
            transition_mode,
            estimate,
            reason_summary,
            violated_constraints: violations,
            degraded_from_preferred: sel_f < req_f,
        })
    }

    fn compute_available_cpu_ceiling_bps(
        &self,
        env: &TrackBudgetEnvelope,
        ctx: &SessionRuntimeContext,
    ) -> u32 {
        if ctx.active_track.is_offline_like() {
            return env.max_total_cpu_share_bps;
        }
        env.max_total_cpu_share_bps
            .saturating_sub(self.config.cpu_headroom_reserve_bps)
            .saturating_sub(ctx.existing_daw_cpu_bps)
            .min(env.max_plugin_cpu_share_bps)
    }

    pub fn apply_decision(&mut self, decision: &PolicyDecision, sequence_tick: u64) {
        let (pf, pp, mut sw, mut dg, mut ug, pt) =
            match self.runtime_states.get(&decision.plugin_id) {
                Some(s) => (
                    s.active_factor,
                    s.active_phase_mode,
                    s.total_switches,
                    s.total_downgrades,
                    s.total_upgrades,
                    s.last_switch_tick,
                ),
                None => (
                    decision.requested_factor,
                    decision.selected_phase_mode,
                    0,
                    0,
                    0,
                    sequence_tick,
                ),
            };
        let changed = pf != decision.selected_factor || pp != decision.selected_phase_mode;
        if changed {
            sw = sw.saturating_add(1);
            if decision.selected_factor < pf {
                dg = dg.saturating_add(1);
            } else if decision.selected_factor > pf {
                ug = ug.saturating_add(1);
            }
        }
        self.runtime_states.insert(
            decision.plugin_id.clone(),
            InstanceRuntimeState {
                plugin_id: decision.plugin_id.clone(),
                active_factor: decision.selected_factor,
                active_phase_mode: decision.selected_phase_mode,
                last_switch_tick: if changed { sequence_tick } else { pt },
                last_cpu_share_bps: decision.estimate.estimated_cpu_share_bps,
                last_latency_samples: decision.estimate.added_latency_samples,
                last_memory_bytes: decision.estimate.estimated_memory_bytes,
                consecutive_over_budget_ticks: 0,
                consecutive_under_budget_ticks: 0,
                total_switches: sw,
                total_downgrades: dg,
                total_upgrades: ug,
            },
        );
        self.push_audit_event(PolicyAuditEvent {
            sequence_tick,
            plugin_id: decision.plugin_id.clone(),
            track: decision.track,
            previous_factor: pf,
            new_factor: decision.selected_factor,
            previous_phase: pp,
            new_phase: decision.selected_phase_mode,
            decision_kind: decision.decision_kind,
            cpu_share_bps: decision.estimate.estimated_cpu_share_bps,
            reason: decision.reason_summary.clone(),
        });
    }

    pub fn record_runtime_observation(
        &mut self,
        plugin_id: &str,
        observed_cpu_share_bps: u32,
        track: ExecutionTrack,
    ) -> Result<FallbackStrategy, OversamplingSpecError> {
        let env = self
            .config
            .track_envelopes
            .get(&track)
            .ok_or(OversamplingSpecError::MissingTrackEnvelope(track))?;
        let state = match self.runtime_states.get_mut(plugin_id) {
            Some(s) => s,
            None => {
                return Err(OversamplingSpecError::PluginNotRegistered(
                    plugin_id.to_string(),
                ));
            }
        };
        state.last_cpu_share_bps = observed_cpu_share_bps;
        if observed_cpu_share_bps > env.max_plugin_cpu_share_bps {
            state.consecutive_over_budget_ticks =
                state.consecutive_over_budget_ticks.saturating_add(1);
            state.consecutive_under_budget_ticks = 0;
            if state.consecutive_over_budget_ticks >= 3 {
                return Ok(if state.active_factor > OversamplingFactor::X1 {
                    FallbackStrategy::StepDownOne
                } else {
                    FallbackStrategy::FreezeRecommended
                });
            }
        } else {
            state.consecutive_under_budget_ticks =
                state.consecutive_under_budget_ticks.saturating_add(1);
            state.consecutive_over_budget_ticks = 0;
        }
        Ok(FallbackStrategy::NoneNeeded)
    }

    pub fn plan_session_budget(
        &self,
        plugin_ids: &[String],
        ctx: &SessionRuntimeContext,
    ) -> Result<SessionBudgetReport, OversamplingSpecError> {
        ctx.validate()?;
        let env = self.config.track_envelopes.get(&ctx.active_track).ok_or(
            OversamplingSpecError::MissingTrackEnvelope(ctx.active_track),
        )?;
        let total_cpu_budget_bps = if ctx.active_track.is_offline_like() {
            env.max_total_cpu_share_bps
        } else {
            env.max_total_cpu_share_bps
                .saturating_sub(self.config.cpu_headroom_reserve_bps)
        };
        let mut work_ctx = ctx.clone();
        work_ctx.existing_daw_cpu_bps = 0;
        work_ctx.active_linear_phase_instances = 0;
        let mut entries = Vec::with_capacity(plugin_ids.len());
        let mut warnings = Vec::new();
        let (mut alloc_cpu, mut total_mem, mut lin_count) = (0u32, 0u64, 0usize);

        for id in plugin_ids {
            let plugin = self.get_plugin_or_err(id)?;
            let dec = self.evaluate_plugin(id, &work_ctx)?;
            if dec.selected_phase_mode.is_linear() {
                lin_count = lin_count.saturating_add(1);
                work_ctx.active_linear_phase_instances = lin_count;
            }
            alloc_cpu = alloc_cpu.saturating_add(dec.estimate.estimated_cpu_share_bps);
            total_mem = total_mem.saturating_add(dec.estimate.estimated_memory_bytes);
            entries.push(BudgetAllocationEntry {
                plugin_id: plugin.plugin_id.clone(),
                display_name: plugin.display_name.clone(),
                category: plugin.category,
                assigned_factor: dec.selected_factor,
                assigned_phase_mode: dec.selected_phase_mode,
                cpu_share_bps: dec.estimate.estimated_cpu_share_bps,
                latency_samples: dec.estimate.added_latency_samples,
                memory_bytes: dec.estimate.estimated_memory_bytes,
                priority_score: plugin.priority_score(),
                was_downgraded: dec.degraded_from_preferred,
                bypass_recommended: dec.fallback_strategy == FallbackStrategy::BypassSuggested,
                reason_summary: dec.reason_summary,
            });
        }

        for _ in 0..64usize {
            if alloc_cpu <= total_cpu_budget_bps {
                break;
            }
            let mut cand = None;
            let mut min_prio = u32::MAX;
            for (idx, e) in entries.iter().enumerate() {
                let locked = match self.overrides.get(&e.plugin_id) {
                    Some(ov) => ov.lock_quality_even_over_budget,
                    None => false,
                };
                if e.assigned_factor != OversamplingFactor::X1
                    && !locked
                    && e.priority_score < min_prio
                {
                    min_prio = e.priority_score;
                    cand = Some(idx);
                }
            }
            let Some(idx) = cand else {
                warnings.push(format!(
                    "会话 CPU 分配 {alloc_cpu}bps 超出预算 {total_cpu_budget_bps}bps"
                ));
                break;
            };
            let plugin = self.get_plugin_or_err(&entries[idx].plugin_id)?;
            let next_f =
                plugin.highest_supported_at_or_below(entries[idx].assigned_factor.step_down());
            if next_f == entries[idx].assigned_factor {
                break;
            }
            let est =
                self.estimate_cost_inner(plugin, next_f, entries[idx].assigned_phase_mode, ctx)?;
            alloc_cpu = alloc_cpu
                .saturating_sub(entries[idx].cpu_share_bps)
                .saturating_add(est.estimated_cpu_share_bps);
            total_mem = total_mem
                .saturating_sub(entries[idx].memory_bytes)
                .saturating_add(est.estimated_memory_bytes);
            entries[idx].assigned_factor = next_f;
            entries[idx].cpu_share_bps = est.estimated_cpu_share_bps;
            entries[idx].latency_samples = est.added_latency_samples;
            entries[idx].memory_bytes = est.estimated_memory_bytes;
            entries[idx].was_downgraded = true;
            entries[idx].reason_summary = format!("会话总预算仲裁降档至 {next_f}");
        }

        if alloc_cpu > total_cpu_budget_bps {
            for e in &mut entries {
                if let Some(p) = self.plugins.get(&e.plugin_id) {
                    if p.bypass_allowed_when_over_budget && !e.bypass_recommended {
                        e.bypass_recommended = true;
                        e.reason_summary = "总预算持续过载，建议临时旁通该插件".to_string();
                        break;
                    }
                }
            }
        }

        let mut peak_lat = 0u32;
        for e in &entries {
            if e.latency_samples > peak_lat {
                peak_lat = e.latency_samples;
            }
        }
        Ok(SessionBudgetReport {
            track: ctx.active_track,
            sample_rate_hz: ctx.sample_rate_hz,
            block_size_samples: ctx.block_size_samples,
            total_cpu_budget_bps,
            allocated_cpu_bps: alloc_cpu,
            remaining_cpu_bps: total_cpu_budget_bps.saturating_sub(alloc_cpu),
            peak_added_latency_samples: peak_lat,
            total_memory_bytes: total_mem,
            linear_phase_instance_count: lin_count,
            downgraded_plugin_count: entries.iter().filter(|e| e.was_downgraded).count(),
            bypassed_recommendation_count: entries.iter().filter(|e| e.bypass_recommended).count(),
            entries,
            warnings,
        })
    }

    pub fn compare_dual_track_plans(
        &self,
        plugin_id: &str,
        rt_ctx: &SessionRuntimeContext,
        off_ctx: &SessionRuntimeContext,
    ) -> Result<DualTrackPlanDiff, OversamplingSpecError> {
        let rt = self.evaluate_plugin(plugin_id, rt_ctx)?;
        let off = self.evaluate_plugin(plugin_id, off_ctx)?;
        Ok(DualTrackPlanDiff {
            plugin_id: plugin_id.to_string(),
            realtime_factor: rt.selected_factor,
            offline_factor: off.selected_factor,
            realtime_phase: rt.selected_phase_mode,
            offline_phase: off.selected_phase_mode,
            factor_ratio_num: off
                .selected_factor
                .multiplier()
                .saturating_div(rt.selected_factor.multiplier().max(1)),
            latency_delta_samples: i64::from(off.estimate.added_latency_samples)
                - i64::from(rt.estimate.added_latency_samples),
            cpu_share_delta_bps: i64::from(off.estimate.estimated_cpu_share_bps)
                - i64::from(rt.estimate.estimated_cpu_share_bps),
            memory_delta_bytes: i128::from(off.estimate.estimated_memory_bytes)
                - i128::from(rt.estimate.estimated_memory_bytes),
        })
    }

    pub fn summary_snapshot(&self) -> PolicySummarySnapshot {
        let mut active_by_factor = BTreeMap::new();
        let mut active_by_phase = BTreeMap::new();
        let (mut sw, mut dg, mut ug, mut cpu, mut mem) = (0u64, 0u64, 0u64, 0u32, 0u64);
        for s in self.runtime_states.values() {
            *active_by_factor.entry(s.active_factor).or_insert(0) += 1;
            *active_by_phase.entry(s.active_phase_mode).or_insert(0) += 1;
            sw = sw.saturating_add(s.total_switches);
            dg = dg.saturating_add(s.total_downgrades);
            ug = ug.saturating_add(s.total_upgrades);
            cpu = cpu.saturating_add(s.last_cpu_share_bps);
            mem = mem.saturating_add(s.last_memory_bytes);
        }
        PolicySummarySnapshot {
            total_registered_plugins: self.plugins.len(),
            total_active_instances: self.runtime_states.len(),
            total_switches: sw,
            total_downgrades: dg,
            total_upgrades: ug,
            active_by_factor,
            active_by_phase,
            total_estimated_cpu_bps: cpu,
            total_estimated_memory_bytes: mem,
            audit_event_count: self.audit_events.len(),
        }
    }

    pub fn export_policy_report_lines(&self, report: &SessionBudgetReport) -> Vec<String> {
        let mut lines = vec![
            format!(
                "双轨过采样预算报告 | 轨道={} | 采样率={}Hz | 块大小={}",
                report.track, report.sample_rate_hz, report.block_size_samples
            ),
            format!(
                "CPU预算={}bps | 已分配={}bps | 剩余={}bps | 峰值附加延迟={}采样点",
                report.total_cpu_budget_bps,
                report.allocated_cpu_bps,
                report.remaining_cpu_bps,
                report.peak_added_latency_samples
            ),
        ];
        for e in &report.entries {
            lines.push(format!(
                "- {} ({}) | 倍率={} | 相位={} | CPU={}bps | 延迟={} | {}",
                e.display_name,
                e.plugin_id,
                e.assigned_factor,
                e.assigned_phase_mode,
                e.cpu_share_bps,
                e.latency_samples,
                e.reason_summary
            ));
        }
        for w in &report.warnings {
            lines.push(format!("警告: {w}"));
        }
        lines
    }

    fn push_audit_event(&mut self, event: PolicyAuditEvent) {
        if self.audit_events.len() >= self.config.max_audit_events {
            let drop_n = self
                .audit_events
                .len()
                .saturating_sub(self.config.max_audit_events.saturating_sub(1));
            self.audit_events.drain(0..drop_n);
        }
        self.audit_events.push(event);
    }
}

pub fn estimate_block_duration_us(sample_rate_hz: u32, block_size_samples: u32) -> u64 {
    if sample_rate_hz == 0 {
        0
    } else {
        u64::from(block_size_samples).saturating_mul(1_000_000) / u64::from(sample_rate_hz)
    }
}

pub fn compute_latency_compensation_delta_samples(prev_lat: u32, new_lat: u32) -> i64 {
    i64::from(new_lat) - i64::from(prev_lat)
}

fn select_supported_phase(
    plugin: &PluginOversamplingCapability,
    preferred: FilterPhaseMode,
    allow_linear: bool,
) -> FilterPhaseMode {
    if plugin.supports_phase(preferred) && (allow_linear || !preferred.is_linear()) {
        return preferred;
    }
    for m in [
        FilterPhaseMode::MinimumPhase,
        FilterPhaseMode::HybridPhase,
        FilterPhaseMode::ZeroLatencyIir,
        FilterPhaseMode::LinearPhase,
    ] {
        if plugin.supports_phase(m) && (allow_linear || !m.is_linear()) {
            return m;
        }
    }
    match plugin.supported_phase_modes.iter().copied().next() {
        Some(m) => m,
        None => FilterPhaseMode::ZeroLatencyIir,
    }
}

fn choose_transition_mode(
    prev: Option<&InstanceRuntimeState>,
    new_factor: OversamplingFactor,
    new_phase: FilterPhaseMode,
    playing: bool,
    dynamic_ok: bool,
) -> TransitionMode {
    let Some(p) = prev else {
        return TransitionMode::Immediate;
    };
    if p.active_factor == new_factor && p.active_phase_mode == new_phase {
        return TransitionMode::NoChange;
    }
    if !playing {
        return TransitionMode::Immediate;
    }
    if !dynamic_ok {
        return TransitionMode::DeferToTransportStop;
    }
    if p.active_phase_mode != new_phase {
        return TransitionMode::MuteAndFlush;
    }
    TransitionMode::Crossfade
}

fn build_decision_reason(
    kind: PolicyDecisionKind,
    req: OversamplingFactor,
    sel: OversamplingFactor,
    phase: FilterPhaseMode,
    violations: &[String],
) -> String {
    match violations.first() {
        None => format!("{}（请求={req}，选定={sel}，相位={phase}）", kind.label()),
        Some(v) => format!(
            "{}（请求={req}，选定={sel}，相位={phase}，原因：{v}）",
            kind.label()
        ),
    }
}

pub fn default_factor_profiles() -> BTreeMap<OversamplingFactor, FactorCostProfile> {
    let all_t: BTreeSet<ExecutionTrack> = ExecutionTrack::all().into_iter().collect();
    let off_t: BTreeSet<ExecutionTrack> =
        [ExecutionTrack::OfflineBounce, ExecutionTrack::FreezeTrack]
            .into_iter()
            .collect();
    let mut map = BTreeMap::new();
    for (factor, cpu, fir, iir, mem, ripple, stop, alias, off_only) in [
        (
            OversamplingFactor::X1,
            10_000,
            0,
            0,
            4 * 1024,
            0,
            0,
            0,
            false,
        ),
        (
            OversamplingFactor::X2,
            22_000,
            24,
            2,
            32 * 1024,
            8,
            96,
            72,
            false,
        ),
        (
            OversamplingFactor::X4,
            46_000,
            56,
            4,
            64 * 1024,
            4,
            112,
            90,
            false,
        ),
        (
            OversamplingFactor::X8,
            92_000,
            112,
            8,
            128 * 1024,
            2,
            124,
            108,
            false,
        ),
        (
            OversamplingFactor::X16,
            185_000,
            224,
            12,
            256 * 1024,
            1,
            136,
            122,
            false,
        ),
        (
            OversamplingFactor::X32,
            370_000,
            448,
            16,
            512 * 1024,
            1,
            144,
            132,
            true,
        ),
    ] {
        map.insert(
            factor,
            FactorCostProfile {
                factor,
                cpu_multiplier_bps: cpu,
                fir_base_latency_samples: fir,
                iir_base_latency_samples: iir,
                memory_bytes_per_channel: mem,
                passband_ripple_mdb: ripple,
                stopband_attenuation_db: stop,
                alias_suppression_db: alias,
                supported_tracks: if off_only {
                    off_t.clone()
                } else {
                    all_t.clone()
                },
            },
        );
    }
    map
}

pub fn default_track_envelopes() -> BTreeMap<ExecutionTrack, TrackBudgetEnvelope> {
    let mut map = BTreeMap::new();
    for (track, mp, mt, ml, mm, df, cf, ph, al) in [
        (
            ExecutionTrack::Realtime,
            1_800,
            7_500,
            128,
            8 * 1024 * 1024,
            OversamplingFactor::X2,
            OversamplingFactor::X8,
            FilterPhaseMode::MinimumPhase,
            true,
        ),
        (
            ExecutionTrack::OfflineBounce,
            10_000,
            10_000,
            4_096,
            64 * 1024 * 1024,
            OversamplingFactor::X8,
            OversamplingFactor::X32,
            FilterPhaseMode::LinearPhase,
            true,
        ),
        (
            ExecutionTrack::FreezeTrack,
            10_000,
            10_000,
            2_048,
            32 * 1024 * 1024,
            OversamplingFactor::X4,
            OversamplingFactor::X16,
            FilterPhaseMode::LinearPhase,
            true,
        ),
        (
            ExecutionTrack::DraftPreview,
            900,
            4_500,
            64,
            4 * 1024 * 1024,
            OversamplingFactor::X1,
            OversamplingFactor::X2,
            FilterPhaseMode::ZeroLatencyIir,
            false,
        ),
    ] {
        map.insert(
            track,
            TrackBudgetEnvelope {
                track,
                max_plugin_cpu_share_bps: mp,
                max_total_cpu_share_bps: mt,
                max_added_latency_samples: ml,
                max_memory_bytes_per_instance: mm,
                default_factor: df,
                hard_cap_factor: cf,
                preferred_phase_mode: ph,
                allow_linear_phase: al,
                allow_auto_downgrade: true,
            },
        );
    }
    map
}

pub fn default_category_tiers() -> BTreeMap<PluginCategory, QualityTier> {
    [
        (PluginCategory::Dynamics, QualityTier::High),
        (PluginCategory::Saturation, QualityTier::Mastering),
        (PluginCategory::Equalizer, QualityTier::Standard),
        (PluginCategory::Limiter, QualityTier::Mastering),
        (PluginCategory::Reverb, QualityTier::Eco),
        (PluginCategory::Delay, QualityTier::Eco),
        (PluginCategory::PitchTime, QualityTier::Standard),
        (PluginCategory::Synthesizer, QualityTier::High),
        (PluginCategory::Metering, QualityTier::Eco),
        (PluginCategory::Utility, QualityTier::Eco),
    ]
    .into_iter()
    .collect()
}

pub fn default_thermal_caps() -> BTreeMap<ThermalState, OversamplingFactor> {
    [
        (ThermalState::Nominal, OversamplingFactor::X16),
        (ThermalState::Warm, OversamplingFactor::X8),
        (ThermalState::Throttled, OversamplingFactor::X2),
        (ThermalState::Critical, OversamplingFactor::X1),
    ]
    .into_iter()
    .collect()
}

pub fn default_policy_config() -> DualTrackPolicyConfig {
    DualTrackPolicyConfig {
        version: 1,
        global_default_realtime_factor: OversamplingFactor::X2,
        global_default_offline_factor: OversamplingFactor::X8,
        cpu_headroom_reserve_bps: 1_000,
        hysteresis_margin_bps: 250,
        min_switch_cooldown_ticks: 4,
        max_concurrent_linear_phase_instances: 4,
        low_latency_monitoring_cap_samples: 32,
        max_audit_events: 256,
        factor_profiles: default_factor_profiles(),
        track_envelopes: default_track_envelopes(),
        category_default_tiers: default_category_tiers(),
        thermal_factor_caps: default_thermal_caps(),
    }
}

pub fn build_default_plugin_capability(
    plugin_id: &str,
    display_name: &str,
    category: PluginCategory,
    base_cpu_cost_us_per_block: u64,
) -> PluginOversamplingCapability {
    let (rt, off, harmonic) = match category {
        PluginCategory::Limiter => (OversamplingFactor::X4, OversamplingFactor::X16, 7),
        PluginCategory::Saturation => (OversamplingFactor::X4, OversamplingFactor::X16, 8),
        PluginCategory::Dynamics => (OversamplingFactor::X2, OversamplingFactor::X8, 5),
        PluginCategory::Synthesizer => (OversamplingFactor::X2, OversamplingFactor::X8, 6),
        PluginCategory::Equalizer | PluginCategory::PitchTime => {
            (OversamplingFactor::X2, OversamplingFactor::X4, 2)
        }
        PluginCategory::Reverb | PluginCategory::Delay => {
            (OversamplingFactor::X1, OversamplingFactor::X2, 1)
        }
        PluginCategory::Metering | PluginCategory::Utility => {
            (OversamplingFactor::X1, OversamplingFactor::X1, 0)
        }
    };
    PluginOversamplingCapability {
        plugin_id: plugin_id.to_string(),
        display_name: display_name.to_string(),
        category,
        base_cpu_cost_us_per_block,
        nonlinear_harmonic_order: harmonic,
        supported_factors: OversamplingFactor::all().into_iter().collect(),
        supported_phase_modes: FilterPhaseMode::all().into_iter().collect(),
        recommended_realtime_factor: rt,
        recommended_offline_factor: off,
        fixed_internal_latency_samples: 0,
        base_memory_bytes: 256 * 1024,
        bypass_allowed_when_over_budget: !category.is_nonlinear_sensitive(),
        supports_dynamic_switch: true,
    }
}
