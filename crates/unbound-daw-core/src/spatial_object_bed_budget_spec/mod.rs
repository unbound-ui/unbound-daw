#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const MAX_TOTAL_SPATIAL_CHANNELS: usize = 128;
pub const MAX_OBJECT_TRACK_LIMIT: usize = 128;
pub const MAX_SPEAKER_BED_CHANNELS: usize = 16;
pub const DEFAULT_DEGRADATION_THRESHOLD_PERCENT: u8 = 85;
pub const DEFAULT_RT_SUBSYSTEM_BUDGET_PERCENT: u8 = 35;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayoutKind {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    pub const fn max_dynamic_objects(self) -> usize {
        let bed = self.channel_count();
        if bed >= MAX_TOTAL_SPATIAL_CHANNELS {
            0
        } else {
            MAX_TOTAL_SPATIAL_CHANNELS - bed
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Stereo20 => 1,
            Self::Surround51 => 2,
            Self::Atmos712 => 3,
            Self::Atmos714 => 4,
            Self::Atmos914 => 5,
            Self::Atmos916 => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObjectPriority {
    Background,
    Normal,
    High,
    Critical,
}

impl ObjectPriority {
    pub const fn rank(self) -> u8 {
        match self {
            Self::Background => 0,
            Self::Normal => 1,
            Self::High => 2,
            Self::Critical => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Background => "背景",
            Self::Normal => "普通",
            Self::High => "高优",
            Self::Critical => "关键",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackPolicy {
    RejectOverflow,
    DropLowestPriority,
    FoldToNearestBed,
    FoldToCenterBed,
    PreemptByPriority,
}

impl FallbackPolicy {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RejectOverflow => "拒绝超限对象",
            Self::DropLowestPriority => "丢弃低优先级对象",
            Self::FoldToNearestBed => "回落至最近床声道",
            Self::FoldToCenterBed => "回落至中置床声道",
            Self::PreemptByPriority => "按优先级抢占并回落床声道",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::RejectOverflow => 1,
            Self::DropLowestPriority => 2,
            Self::FoldToNearestBed => 3,
            Self::FoldToCenterBed => 4,
            Self::PreemptByPriority => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralDistanceMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralDistanceMode {
    pub const fn reflection_cost_micros(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::Near => 1,
            Self::Mid => 2,
            Self::Far => 3,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Near => 1,
            Self::Mid => 2,
            Self::Far => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpatialRenderMode {
    Vbap3d,
    HoaOrder1,
    HoaOrder3,
    BinauralHrtf,
}

impl SpatialRenderMode {
    pub const fn base_cost_micros_48k_128(self) -> u32 {
        match self {
            Self::Vbap3d => 2,
            Self::HoaOrder1 => 3,
            Self::HoaOrder3 => 5,
            Self::BinauralHrtf => 4,
        }
    }

    pub const fn memory_bytes_per_object(self) -> usize {
        match self {
            Self::Vbap3d => 4096,
            Self::HoaOrder1 => 6144,
            Self::HoaOrder3 => 16384,
            Self::BinauralHrtf => 12288,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Vbap3d => "三维 VBAP 声像",
            Self::HoaOrder1 => "一阶 Ambisonics",
            Self::HoaOrder3 => "三阶 Ambisonics",
            Self::BinauralHrtf => "双耳 HRTF 渲染",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Vbap3d => 1,
            Self::HoaOrder1 => 2,
            Self::HoaOrder3 => 3,
            Self::BinauralHrtf => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtProfileTier {
    Rate48kFrames128,
    Rate48kFrames64,
    Rate96kFrames128,
    Rate96kFrames64,
}

impl RtProfileTier {
    pub const fn sample_rate_hz(self) -> u32 {
        match self {
            Self::Rate48kFrames128 | Self::Rate48kFrames64 => 48_000,
            Self::Rate96kFrames128 | Self::Rate96kFrames64 => 96_000,
        }
    }

    pub const fn block_frames(self) -> u32 {
        match self {
            Self::Rate48kFrames128 | Self::Rate96kFrames128 => 128,
            Self::Rate48kFrames64 | Self::Rate96kFrames64 => 64,
        }
    }

    pub const fn callback_period_micros(self) -> u32 {
        match self {
            Self::Rate48kFrames128 => 2_667,
            Self::Rate48kFrames64 | Self::Rate96kFrames128 => 1_333,
            Self::Rate96kFrames64 => 667,
        }
    }

    pub const fn spatial_budget_micros(self) -> u32 {
        match self {
            Self::Rate48kFrames128 => 933,
            Self::Rate48kFrames64 | Self::Rate96kFrames128 => 466,
            Self::Rate96kFrames64 => 233,
        }
    }

    pub const fn cost_scale_percent(self) -> u32 {
        match self {
            Self::Rate48kFrames128 => 100,
            Self::Rate48kFrames64 | Self::Rate96kFrames128 => 100,
            Self::Rate96kFrames64 => 115,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Rate48kFrames128 => "48 kHz / 128 帧",
            Self::Rate48kFrames64 => "48 kHz / 64 帧",
            Self::Rate96kFrames128 => "96 kHz / 128 帧",
            Self::Rate96kFrames64 => "96 kHz / 64 帧",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Rate48kFrames128 => 1,
            Self::Rate48kFrames64 => 2,
            Self::Rate96kFrames128 => 3,
            Self::Rate96kFrames64 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedTargetGroup {
    FrontLeftRight,
    Center,
    SurroundSide,
    SurroundRear,
    TopOverhead,
    Lfe,
}

impl BedTargetGroup {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FrontLeftRight => "前方左右床声道",
            Self::Center => "中置床声道",
            Self::SurroundSide => "侧环绕床声道",
            Self::SurroundRear => "后环绕床声道",
            Self::TopOverhead => "顶置天空床声道",
            Self::Lfe => "低频效果床声道",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::FrontLeftRight => 1,
            Self::Center => 2,
            Self::SurroundSide => 3,
            Self::SurroundRear => 4,
            Self::TopOverhead => 5,
            Self::Lfe => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationDisposition {
    ActiveObject,
    FallbackToBed { target: BedTargetGroup },
    Dropped,
    PreemptedBy { preemptor_id: u32 },
}

impl AllocationDisposition {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ActiveObject => "分配为动态对象",
            Self::FallbackToBed { .. } => "回落至床声道",
            Self::Dropped => "已丢弃",
            Self::PreemptedBy { .. } => "被高优对象抢占",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::ActiveObject => 1,
            Self::FallbackToBed { .. } => 2,
            Self::Dropped => 3,
            Self::PreemptedBy { .. } => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Ok,
    Degraded,
    OverBudget,
}

impl AuditSeverity {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Ok => "预算正常",
            Self::Degraded => "触发降阶告警",
            Self::OverBudget => "超出资源预算",
        }
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Ok => 1,
            Self::Degraded => 2,
            Self::OverBudget => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetSpecError {
    DuplicateObjectId {
        object_id: u32,
    },
    InvalidObjectLimit {
        requested: usize,
        max_allowed: usize,
    },
    InvalidDegradationThreshold {
        percent: u8,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    CoordinateOutOfRange {
        field: &'static str,
    },
    ObjectLimitExceeded {
        active_count: usize,
        max_allowed: usize,
    },
    InvalidBudgetMicros {
        value: u32,
    },
    InvalidMemoryBudget {
        bytes: usize,
    },
    AuditHashMismatch {
        expected: u64,
        actual: u64,
    },
}

impl BudgetSpecError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::DuplicateObjectId { .. } => "检测到重复的空间对象标识",
            Self::InvalidObjectLimit { .. } => "对象轨上限超出当前床声道允许的最大容量",
            Self::InvalidDegradationThreshold { .. } => "降阶告警阈值必须位于 1% 到 100% 之间",
            Self::NonFiniteParameter { .. } => "空间参数包含非法非有限数值",
            Self::CoordinateOutOfRange { .. } => "空间坐标或扩散参数超出归一化范围",
            Self::ObjectLimitExceeded { .. } => "活跃动态对象数量超出策略上限",
            Self::InvalidBudgetMicros { .. } => "自定义实时预算耗时必须大于零",
            Self::InvalidMemoryBudget { .. } => "内存预算上限必须大于零",
            Self::AuditHashMismatch { .. } => "审计哈希校验失败，报告内容与指纹不一致",
        }
    }
}

impl fmt::Display for BudgetSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateObjectId { object_id } => {
                write!(f, "检测到重复的空间对象标识：{}", object_id)
            }
            Self::InvalidObjectLimit {
                requested,
                max_allowed,
            } => write!(
                f,
                "对象轨上限无效：请求 {} 路，当前最多允许 {} 路",
                requested, max_allowed
            ),
            Self::InvalidDegradationThreshold { percent } => {
                write!(f, "降阶告警阈值无效：{}%，必须在 1% 到 100% 之间", percent)
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "空间参数「{}」包含非法非有限数值", field)
            }
            Self::CoordinateOutOfRange { field } => {
                write!(f, "空间参数「{}」超出允许的归一化范围", field)
            }
            Self::ObjectLimitExceeded {
                active_count,
                max_allowed,
            } => write!(
                f,
                "活跃动态对象数量超出上限：当前 {} 路，最多允许 {} 路",
                active_count, max_allowed
            ),
            Self::InvalidBudgetMicros { value } => {
                write!(f, "自定义实时预算耗时无效：{} 微秒，必须大于 0", value)
            }
            Self::InvalidMemoryBudget { bytes } => {
                write!(f, "内存预算上限无效：{} 字节，必须大于 0", bytes)
            }
            Self::AuditHashMismatch { expected, actual } => write!(
                f,
                "审计哈希校验失败：预期 0x{:016x}，实际 0x{:016x}",
                expected, actual
            ),
        }
    }
}

impl Error for BudgetSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetPolicy {
    pub bed_layout: BedLayoutKind,
    pub max_object_tracks: usize,
    pub fallback_policy: FallbackPolicy,
    pub render_mode: SpatialRenderMode,
    pub rt_tier: RtProfileTier,
    pub custom_budget_micros: Option<u32>,
    pub max_memory_bytes: usize,
    pub degradation_threshold_percent: u8,
    pub allow_preempt_same_priority: bool,
}

impl BudgetPolicy {
    pub const fn default_for(bed_layout: BedLayoutKind, rt_tier: RtProfileTier) -> Self {
        Self {
            bed_layout,
            max_object_tracks: bed_layout.max_dynamic_objects(),
            fallback_policy: FallbackPolicy::PreemptByPriority,
            render_mode: SpatialRenderMode::BinauralHrtf,
            rt_tier,
            custom_budget_micros: None,
            max_memory_bytes: 8 * 1024 * 1024,
            degradation_threshold_percent: DEFAULT_DEGRADATION_THRESHOLD_PERCENT,
            allow_preempt_same_priority: false,
        }
    }

    pub const fn effective_budget_micros(&self) -> u32 {
        match self.custom_budget_micros {
            Some(v) => v,
            None => self.rt_tier.spatial_budget_micros(),
        }
    }

    pub fn validate(&self) -> Result<(), BudgetSpecError> {
        let layout_cap = self.bed_layout.max_dynamic_objects();
        let hard_cap = if layout_cap < MAX_OBJECT_TRACK_LIMIT {
            layout_cap
        } else {
            MAX_OBJECT_TRACK_LIMIT
        };
        if self.max_object_tracks == 0 || self.max_object_tracks > hard_cap {
            return Err(BudgetSpecError::InvalidObjectLimit {
                requested: self.max_object_tracks,
                max_allowed: hard_cap,
            });
        }
        if self.degradation_threshold_percent == 0 || self.degradation_threshold_percent > 100 {
            return Err(BudgetSpecError::InvalidDegradationThreshold {
                percent: self.degradation_threshold_percent,
            });
        }
        if let Some(custom) = self.custom_budget_micros
            && custom == 0
        {
            return Err(BudgetSpecError::InvalidBudgetMicros { value: custom });
        }
        if self.max_memory_bytes == 0 {
            return Err(BudgetSpecError::InvalidMemoryBudget { bytes: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialObjectRequest {
    pub object_id: u32,
    pub priority: ObjectPriority,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub spread: f64,
    pub activity_level: f64,
    pub binaural_mode: BinauralDistanceMode,
    pub pinned_to_object: bool,
    pub muted: bool,
}

impl SpatialObjectRequest {
    pub fn validate(&self) -> Result<(), BudgetSpecError> {
        let _ = sanitize_unit_f64(self.x, -1.0, 1.0, "x")?;
        let _ = sanitize_unit_f64(self.y, -1.0, 1.0, "y")?;
        let _ = sanitize_unit_f64(self.z, 0.0, 1.0, "z")?;
        let _ = sanitize_unit_f64(self.spread, 0.0, 1.0, "spread")?;
        let _ = sanitize_unit_f64(self.activity_level, 0.0, 1.0, "activity_level")?;
        Ok(())
    }

    pub fn nearest_bed_group(&self) -> BedTargetGroup {
        if self.z >= 0.6 {
            return BedTargetGroup::TopOverhead;
        }
        if self.y >= 0.35 && self.x.abs() <= 0.25 {
            return BedTargetGroup::Center;
        }
        if self.y >= 0.0 {
            return BedTargetGroup::FrontLeftRight;
        }
        if self.y <= -0.45 {
            return BedTargetGroup::SurroundRear;
        }
        BedTargetGroup::SurroundSide
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectAllocationRecord {
    pub object_id: u32,
    pub priority: ObjectPriority,
    pub disposition: AllocationDisposition,
    pub estimated_cost_micros: u32,
    pub estimated_memory_bytes: usize,
    pub binaural_mode: BinauralDistanceMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderCostBreakdown {
    pub bed_base_cost_micros: u32,
    pub object_render_cost_micros: u32,
    pub binaural_reflection_cost_micros: u32,
    pub total_cost_micros: u32,
    pub total_memory_bytes: usize,
    pub budget_micros: u32,
    pub utilization_per_mille: u32,
    pub early_reflections_simplified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAuditReport {
    pub policy: BudgetPolicy,
    pub total_requests: usize,
    pub active_object_count: usize,
    pub fallback_bed_count: usize,
    pub dropped_count: usize,
    pub preempted_count: usize,
    pub muted_count: usize,
    pub bed_channel_count: usize,
    pub total_used_channels: usize,
    pub bed_fallback_counts: BTreeMap<BedTargetGroup, usize>,
    pub allocations: BTreeMap<u32, ObjectAllocationRecord>,
    pub cost: RenderCostBreakdown,
    pub severity: AuditSeverity,
    pub audit_hash_fnv1a_64: u64,
    pub warnings_zh: Vec<&'static str>,
}

impl BudgetAuditReport {
    pub fn verify_hash(&self) -> Result<(), BudgetSpecError> {
        let computed = compute_audit_hash(
            &self.policy,
            self.bed_channel_count,
            &self.allocations,
            &self.cost,
            self.severity,
        );
        if computed != self.audit_hash_fnv1a_64 {
            return Err(BudgetSpecError::AuditHashMismatch {
                expected: self.audit_hash_fnv1a_64,
                actual: computed,
            });
        }
        Ok(())
    }
}

pub fn sanitize_unit_f64(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, BudgetSpecError> {
    if !value.is_finite() {
        return Err(BudgetSpecError::NonFiniteParameter { field });
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    if normalized < min || normalized > max {
        return Err(BudgetSpecError::CoordinateOutOfRange { field });
    }
    Ok(normalized)
}

pub fn fnv1a_64_update(state: u64, bytes: &[u8]) -> u64 {
    let mut hash = state;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_64_update(FNV1A_OFFSET_BASIS, bytes)
}

pub fn estimate_single_object_cost_micros(
    mode: SpatialRenderMode,
    binaural: BinauralDistanceMode,
    spread: f64,
    rt_tier: RtProfileTier,
) -> u32 {
    let base = mode.base_cost_micros_48k_128();
    let refl = binaural.reflection_cost_micros();
    let spread_bonus = if spread >= 0.5 { 1 } else { 0 };
    let raw = base.saturating_add(refl).saturating_add(spread_bonus);
    let scale = rt_tier.cost_scale_percent();
    raw.saturating_mul(scale).div_ceil(100)
}

pub const fn estimate_single_object_memory_bytes(
    mode: SpatialRenderMode,
    binaural: BinauralDistanceMode,
) -> usize {
    let base = mode.memory_bytes_per_object();
    let refl_mem = match binaural {
        BinauralDistanceMode::Off => 0,
        BinauralDistanceMode::Near => 2048,
        BinauralDistanceMode::Mid => 4096,
        BinauralDistanceMode::Far => 6144,
    };
    base.saturating_add(refl_mem)
}

pub fn compute_audit_hash(
    policy: &BudgetPolicy,
    bed_channel_count: usize,
    allocations: &BTreeMap<u32, ObjectAllocationRecord>,
    cost: &RenderCostBreakdown,
    severity: AuditSeverity,
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_64_update(h, b"SPATIAL_OBJECT_BED_BUDGET_V1");
    h = fnv1a_64_update(h, &[policy.bed_layout.code()]);
    h = fnv1a_64_update(h, &(policy.max_object_tracks as u64).to_le_bytes());
    h = fnv1a_64_update(h, &[policy.fallback_policy.code()]);
    h = fnv1a_64_update(h, &[policy.render_mode.code()]);
    h = fnv1a_64_update(h, &[policy.rt_tier.code()]);
    h = fnv1a_64_update(h, &policy.effective_budget_micros().to_le_bytes());
    h = fnv1a_64_update(h, &(policy.max_memory_bytes as u64).to_le_bytes());
    h = fnv1a_64_update(h, &[policy.degradation_threshold_percent]);
    h = fnv1a_64_update(h, &[u8::from(policy.allow_preempt_same_priority)]);
    h = fnv1a_64_update(h, &(bed_channel_count as u64).to_le_bytes());
    h = fnv1a_64_update(h, &cost.bed_base_cost_micros.to_le_bytes());
    h = fnv1a_64_update(h, &cost.object_render_cost_micros.to_le_bytes());
    h = fnv1a_64_update(h, &cost.binaural_reflection_cost_micros.to_le_bytes());
    h = fnv1a_64_update(h, &cost.total_cost_micros.to_le_bytes());
    h = fnv1a_64_update(h, &(cost.total_memory_bytes as u64).to_le_bytes());
    h = fnv1a_64_update(h, &cost.utilization_per_mille.to_le_bytes());
    h = fnv1a_64_update(h, &[u8::from(cost.early_reflections_simplified)]);
    h = fnv1a_64_update(h, &[severity.code()]);
    for record in allocations.values() {
        h = fnv1a_64_update(h, &record.object_id.to_le_bytes());
        h = fnv1a_64_update(h, &[record.priority.rank()]);
        h = fnv1a_64_update(h, &[record.disposition.code()]);
        match record.disposition {
            AllocationDisposition::ActiveObject | AllocationDisposition::Dropped => {}
            AllocationDisposition::FallbackToBed { target } => {
                h = fnv1a_64_update(h, &[target.code()]);
            }
            AllocationDisposition::PreemptedBy { preemptor_id } => {
                h = fnv1a_64_update(h, &preemptor_id.to_le_bytes());
            }
        }
        h = fnv1a_64_update(h, &record.estimated_cost_micros.to_le_bytes());
        h = fnv1a_64_update(h, &(record.estimated_memory_bytes as u64).to_le_bytes());
        h = fnv1a_64_update(h, &[record.binaural_mode.code()]);
    }
    h
}

fn activity_quantized(value: f64) -> u32 {
    let scaled = (value.clamp(0.0, 1.0) * 1_000_000.0).round();
    if scaled >= 1_000_000.0 {
        1_000_000
    } else if scaled <= 0.0 {
        0
    } else {
        scaled as u32
    }
}

fn compare_priority_desc(a: &SpatialObjectRequest, b: &SpatialObjectRequest) -> std::cmp::Ordering {
    b.pinned_to_object
        .cmp(&a.pinned_to_object)
        .then_with(|| b.priority.rank().cmp(&a.priority.rank()))
        .then_with(|| {
            activity_quantized(b.activity_level).cmp(&activity_quantized(a.activity_level))
        })
        .then_with(|| a.object_id.cmp(&b.object_id))
}

pub fn audit_spatial_budget(
    policy: &BudgetPolicy,
    requests: &[SpatialObjectRequest],
) -> Result<BudgetAuditReport, BudgetSpecError> {
    policy.validate()?;

    let mut validated: BTreeMap<u32, SpatialObjectRequest> = BTreeMap::new();
    for req in requests {
        req.validate()?;
        if validated.contains_key(&req.object_id) {
            return Err(BudgetSpecError::DuplicateObjectId {
                object_id: req.object_id,
            });
        }
        validated.insert(req.object_id, *req);
    }

    let mut muted_items: Vec<SpatialObjectRequest> = Vec::new();
    let mut live_items: Vec<SpatialObjectRequest> = Vec::new();
    for req in validated.values() {
        if req.muted {
            muted_items.push(*req);
        } else {
            live_items.push(*req);
        }
    }

    live_items.sort_by(compare_priority_desc);

    let limit = policy.max_object_tracks;
    if policy.fallback_policy == FallbackPolicy::RejectOverflow && live_items.len() > limit {
        return Err(BudgetSpecError::ObjectLimitExceeded {
            active_count: live_items.len(),
            max_allowed: limit,
        });
    }

    let mut allocations: BTreeMap<u32, ObjectAllocationRecord> = BTreeMap::new();
    let mut bed_fallback_counts: BTreeMap<BedTargetGroup, usize> = BTreeMap::new();
    let mut warnings_zh: Vec<&'static str> = Vec::new();

    let mut active_object_count: usize = 0;
    let mut fallback_bed_count: usize = 0;
    let mut dropped_count: usize = 0;
    let mut preempted_count: usize = 0;
    let muted_count = muted_items.len();

    let mut object_render_cost_micros: u32 = 0;
    let mut binaural_reflection_cost_micros: u32 = 0;
    let mut total_memory_bytes: usize = 0;

    let highest_active_id = live_items.first().map(|r| r.object_id);

    for (index, req) in live_items.iter().enumerate() {
        if index < limit {
            let obj_total = estimate_single_object_cost_micros(
                policy.render_mode,
                req.binaural_mode,
                req.spread,
                policy.rt_tier,
            );
            let refl_only = req.binaural_mode.reflection_cost_micros();
            let obj_core = obj_total.saturating_sub(refl_only);
            let obj_mem =
                estimate_single_object_memory_bytes(policy.render_mode, req.binaural_mode);

            object_render_cost_micros = object_render_cost_micros.saturating_add(obj_core);
            binaural_reflection_cost_micros =
                binaural_reflection_cost_micros.saturating_add(refl_only);
            total_memory_bytes = total_memory_bytes.saturating_add(obj_mem);
            active_object_count = active_object_count.saturating_add(1);

            allocations.insert(
                req.object_id,
                ObjectAllocationRecord {
                    object_id: req.object_id,
                    priority: req.priority,
                    disposition: AllocationDisposition::ActiveObject,
                    estimated_cost_micros: obj_total,
                    estimated_memory_bytes: obj_mem,
                    binaural_mode: req.binaural_mode,
                },
            );
            continue;
        }

        let disposition = match policy.fallback_policy {
            FallbackPolicy::RejectOverflow => AllocationDisposition::Dropped,
            FallbackPolicy::DropLowestPriority => {
                dropped_count = dropped_count.saturating_add(1);
                AllocationDisposition::Dropped
            }
            FallbackPolicy::FoldToNearestBed => {
                let target = req.nearest_bed_group();
                let count = bed_fallback_counts.entry(target).or_insert(0);
                *count = count.saturating_add(1);
                fallback_bed_count = fallback_bed_count.saturating_add(1);
                AllocationDisposition::FallbackToBed { target }
            }
            FallbackPolicy::FoldToCenterBed => {
                let target = BedTargetGroup::Center;
                let count = bed_fallback_counts.entry(target).or_insert(0);
                *count = count.saturating_add(1);
                fallback_bed_count = fallback_bed_count.saturating_add(1);
                AllocationDisposition::FallbackToBed { target }
            }
            FallbackPolicy::PreemptByPriority => {
                let preemptor = match highest_active_id {
                    Some(id) => id,
                    None => req.object_id,
                };
                let lowest_active = live_items.get(limit.saturating_sub(1));
                let can_preempt = match lowest_active {
                    Some(winner) => {
                        winner.priority.rank() > req.priority.rank()
                            || (policy.allow_preempt_same_priority
                                && winner.priority.rank() == req.priority.rank())
                    }
                    None => false,
                };
                if can_preempt {
                    let target = req.nearest_bed_group();
                    let count = bed_fallback_counts.entry(target).or_insert(0);
                    *count = count.saturating_add(1);
                    preempted_count = preempted_count.saturating_add(1);
                    fallback_bed_count = fallback_bed_count.saturating_add(1);
                    AllocationDisposition::PreemptedBy {
                        preemptor_id: preemptor,
                    }
                } else {
                    let target = req.nearest_bed_group();
                    let count = bed_fallback_counts.entry(target).or_insert(0);
                    *count = count.saturating_add(1);
                    fallback_bed_count = fallback_bed_count.saturating_add(1);
                    AllocationDisposition::FallbackToBed { target }
                }
            }
        };

        let bed_fallback_cost = match disposition {
            AllocationDisposition::Dropped => 0,
            AllocationDisposition::FallbackToBed { .. }
            | AllocationDisposition::PreemptedBy { .. } => 1,
            AllocationDisposition::ActiveObject => 0,
        };
        object_render_cost_micros = object_render_cost_micros.saturating_add(bed_fallback_cost);

        allocations.insert(
            req.object_id,
            ObjectAllocationRecord {
                object_id: req.object_id,
                priority: req.priority,
                disposition,
                estimated_cost_micros: bed_fallback_cost,
                estimated_memory_bytes: 0,
                binaural_mode: req.binaural_mode,
            },
        );
    }

    for req in muted_items {
        allocations.insert(
            req.object_id,
            ObjectAllocationRecord {
                object_id: req.object_id,
                priority: req.priority,
                disposition: AllocationDisposition::Dropped,
                estimated_cost_micros: 0,
                estimated_memory_bytes: 0,
                binaural_mode: req.binaural_mode,
            },
        );
    }

    let bed_channel_count = policy.bed_layout.channel_count();
    let bed_base_cost_micros = (bed_channel_count as u32).saturating_mul(2);
    let total_cost_micros = bed_base_cost_micros
        .saturating_add(object_render_cost_micros)
        .saturating_add(binaural_reflection_cost_micros);

    let budget_micros = policy.effective_budget_micros();
    let utilization_per_mille = if budget_micros == 0 {
        u32::MAX
    } else {
        match total_cost_micros
            .saturating_mul(1000)
            .checked_div(budget_micros)
        {
            Some(v) => v,
            None => u32::MAX,
        }
    };

    let threshold_per_mille = u32::from(policy.degradation_threshold_percent).saturating_mul(10);
    let early_reflections_simplified = utilization_per_mille >= threshold_per_mille;

    if fallback_bed_count > 0 {
        warnings_zh.push("部分动态对象超出上限，已回落至床声道混音");
    }
    if dropped_count > 0 {
        warnings_zh.push("部分低优先级对象超出上限，已按策略丢弃");
    }
    if early_reflections_simplified {
        warnings_zh.push("渲染负载达到降阶阈值，建议将早期反射切换为简化双侧反射");
    }
    if total_memory_bytes > policy.max_memory_bytes {
        warnings_zh.push("预分配内存估算超出策略预算上限");
    }

    let severity =
        if total_cost_micros > budget_micros || total_memory_bytes > policy.max_memory_bytes {
            AuditSeverity::OverBudget
        } else if early_reflections_simplified || fallback_bed_count > 0 || dropped_count > 0 {
            AuditSeverity::Degraded
        } else {
            AuditSeverity::Ok
        };

    let total_used_channels = bed_channel_count.saturating_add(active_object_count);
    let cost = RenderCostBreakdown {
        bed_base_cost_micros,
        object_render_cost_micros,
        binaural_reflection_cost_micros,
        total_cost_micros,
        total_memory_bytes,
        budget_micros,
        utilization_per_mille,
        early_reflections_simplified,
    };

    let audit_hash_fnv1a_64 =
        compute_audit_hash(policy, bed_channel_count, &allocations, &cost, severity);

    Ok(BudgetAuditReport {
        policy: policy.clone(),
        total_requests: requests.len(),
        active_object_count,
        fallback_bed_count,
        dropped_count,
        preempted_count,
        muted_count,
        bed_channel_count,
        total_used_channels,
        bed_fallback_counts,
        allocations,
        cost,
        severity,
        audit_hash_fnv1a_64,
        warnings_zh,
    })
}
