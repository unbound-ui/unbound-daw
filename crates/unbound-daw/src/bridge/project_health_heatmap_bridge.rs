use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use unbound_daw_core::disk_stream_cache::WatermarkLevel;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::track_freeze_orchestrator::{
    FreezeScopeMode, FreezeTargetSpec, MAX_FREEZE_SAMPLE_RATE_HZ, MIN_FREEZE_SAMPLE_RATE_HZ,
};
use unbound_daw_dsp::realtime_load_shedder::{
    LoadShedderSnapshot, MAX_PROFILER_TRACKS, ShedTier, TrackCpuHotspot, sanitize_f32,
};

use crate::views::project_health_heatmap_ui::{
    DoctorHealthBadge, HeatmapLayoutMode, HeatmapSortMode, HeatmapTrackCell,
    ProjectHealthHeatmapAction, ProjectHealthHeatmapState,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const HEATMAP_MAX_TRACKS: usize = MAX_PROFILER_TRACKS;
pub const HEATMAP_MATRIX_ROWS: usize = 8;
pub const HEATMAP_MATRIX_COLS: usize = 16;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_STREAM_CACHE_HARD_MB: f32 = 256.0;
pub const DEFAULT_STREAM_CACHE_SOFT_MB: f32 = 192.0;
pub const DEFAULT_FREEZE_RECOMMENDATION_LIMIT: usize = 5;
pub const DEFAULT_MIN_HOTSPOT_CPU_PCT: f32 = 1.5;
pub const DEFAULT_MIN_FREEZE_SCORE: f32 = 18.0;

pub const UI_COPY_CATALOG: &[&str] = &[
    "工程健康正常",
    "负载偏高关注",
    "高负载预警",
    "严重过载风险",
    "运行正常",
    "建议冻结热点轨",
    "暂停非听觉分析",
    "旁路非关键尾音",
    "紧急保护模式",
    "流式缓存正常",
    "流式缓存偏高",
    "流式缓存紧张",
    "冻结单条热点轨",
    "批量冻结前排热点轨",
    "无损解冻全部轨道",
    "暂停非听觉频谱分析",
    "旁路非关键混响尾音",
    "收紧流式缓存并驱逐冷区块",
    "执行工程健康自检修复",
    "保持当前实时监听状态",
    "按处理器热点",
    "按内存占用",
    "按延迟补偿",
    "按轨道序号",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectHealthHeatmapBridgeError {
    InvalidSampleRate { sample_rate_hz: u32 },
    TrackSlotOutOfRange { slot: usize },
    ControlRoomOfflineBypassRequired,
    NoHotspotCandidates,
    EmptySnapshot,
}

impl fmt::Display for ProjectHealthHeatmapBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {sample_rate_hz} 赫兹超出支持范围（{MIN_FREEZE_SAMPLE_RATE_HZ}–{MAX_FREEZE_SAMPLE_RATE_HZ} 赫兹）"
            ),
            Self::TrackSlotOutOfRange { slot } => {
                write!(
                    f,
                    "轨道槽位 {slot} 超出百轨热力矩阵上限（0–{}）",
                    HEATMAP_MAX_TRACKS - 1
                )
            }
            Self::ControlRoomOfflineBypassRequired => {
                write!(f, "签发冻结计划前必须先开启控制室离线旁路，避免监听染色")
            }
            Self::NoHotspotCandidates => {
                write!(f, "当前没有符合冻结建议阈值的高负载轨道")
            }
            Self::EmptySnapshot => {
                write!(f, "当前尚未采集到任何轨道的负载采样快照")
            }
        }
    }
}

impl std::error::Error for ProjectHealthHeatmapBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotspotSeverity {
    Normal,
    Elevated,
    High,
    Critical,
}

impl HotspotSeverity {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "工程健康正常",
            Self::Elevated => "负载偏高关注",
            Self::High => "高负载预警",
            Self::Critical => "严重过载风险",
        }
    }

    #[must_use]
    pub fn classify(cpu_share_pct: f32, p99_block_us: f32, budget_us: f32) -> Self {
        let cpu = sanitize_non_negative(cpu_share_pct);
        let p99 = sanitize_non_negative(p99_block_us);
        let budget = sanitize_non_negative(budget_us);
        let p99_ratio = if budget > 0.0 { p99 / budget } else { 0.0 };
        if cpu >= 12.0 || p99_ratio >= 0.45 {
            Self::Critical
        } else if cpu >= 6.0 || p99_ratio >= 0.25 {
            Self::High
        } else if cpu >= DEFAULT_MIN_HOTSPOT_CPU_PCT || p99_ratio >= 0.12 {
            Self::Elevated
        } else {
            Self::Normal
        }
    }
}

#[must_use]
pub const fn shed_tier_label_zh(tier: ShedTier) -> &'static str {
    match tier {
        ShedTier::Nominal => "运行正常",
        ShedTier::AdvisoryFreeze => "建议冻结热点轨",
        ShedTier::SuspendNonAudibleAnalysis => "暂停非听觉分析",
        ShedTier::BypassNonEssentialTails => "旁路非关键尾音",
        ShedTier::EmergencyAutoFreezeCandidate => "紧急保护模式",
    }
}

#[must_use]
pub const fn watermark_label_zh(level: WatermarkLevel) -> &'static str {
    match level {
        WatermarkLevel::Normal => "流式缓存正常",
        WatermarkLevel::SoftExceeded => "流式缓存偏高",
        WatermarkLevel::HardLimitReached => "流式缓存紧张",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatmapMatrixCell {
    pub slot_index: usize,
    pub row: usize,
    pub col: usize,
    pub track_id: u64,
    pub track_name_zh: String,
    pub static_weight: f32,
    pub ema_block_us: f32,
    pub p99_block_us: f32,
    pub cpu_share_pct: f32,
    pub memory_mb: f32,
    pub pdc_samples: u32,
    pub frozen: bool,
    pub freeze_priority_score: f32,
    pub severity: HotspotSeverity,
}

impl HeatmapMatrixCell {
    #[must_use]
    pub fn default_for_slot(slot_index: usize) -> Self {
        let track_id = (slot_index as u64).saturating_add(1);
        Self {
            slot_index,
            row: slot_index / HEATMAP_MATRIX_COLS,
            col: slot_index % HEATMAP_MATRIX_COLS,
            track_id,
            track_name_zh: format!("第 {track_id:03} 轨"),
            static_weight: 0.0,
            ema_block_us: 0.0,
            p99_block_us: 0.0,
            cpu_share_pct: 0.0,
            memory_mb: 0.0,
            pdc_samples: 0,
            frozen: false,
            freeze_priority_score: 0.0,
            severity: HotspotSeverity::Normal,
        }
    }

    #[must_use]
    pub fn to_view_cell(&self) -> HeatmapTrackCell {
        HeatmapTrackCell {
            track_id: self.track_id,
            track_name_zh: self.track_name_zh.clone(),
            cpu_share_pct: self.cpu_share_pct,
            memory_mb: self.memory_mb,
            pdc_samples: self.pdc_samples,
            frozen: self.frozen,
            freeze_priority_score: self.freeze_priority_score,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "DoctorHealthBadge")]
enum DoctorHealthBadgeDef {
    Healthy,
    Advisory,
    NeedsRepair,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatmapMatrixSnapshot {
    pub sequence: u64,
    pub sample_rate_hz: u32,
    pub total_budget_us: f32,
    pub total_used_us: f32,
    pub total_cpu_pct: f32,
    pub xrun_risk_score: f32,
    pub active_tier: ShedTier,
    pub active_tier_label_zh: String,
    pub active_track_count: u16,
    pub frozen_track_count: u16,
    pub abnormal_track_count: u16,
    pub stream_cache_used_mb: f32,
    pub stream_cache_soft_mb: f32,
    pub stream_cache_hard_mb: f32,
    pub watermark_level: WatermarkLevel,
    pub watermark_label_zh: String,
    pub total_pdc_samples: u32,
    pub total_pdc_ms: f32,
    #[serde(with = "DoctorHealthBadgeDef")]
    pub doctor_badge: DoctorHealthBadge,
    pub cells: Vec<HeatmapMatrixCell>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotspotLocatorResult {
    pub slot_index: usize,
    pub row: usize,
    pub col: usize,
    pub track_id: u64,
    pub track_name_zh: String,
    pub cpu_share_pct: f32,
    pub p99_block_us: f32,
    pub memory_mb: f32,
    pub pdc_samples: u32,
    pub freeze_priority_score: f32,
    pub severity: HotspotSeverity,
    pub severity_label_zh: String,
    pub location_label_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FreezeRecommendationPolicy {
    pub min_cpu_share_pct: f32,
    pub min_freeze_priority_score: f32,
    pub max_recommendations: usize,
    pub preferred_scope: FreezeScopeMode,
    pub exclude_frozen: bool,
}

impl Default for FreezeRecommendationPolicy {
    fn default() -> Self {
        Self {
            min_cpu_share_pct: DEFAULT_MIN_HOTSPOT_CPU_PCT,
            min_freeze_priority_score: DEFAULT_MIN_FREEZE_SCORE,
            max_recommendations: DEFAULT_FREEZE_RECOMMENDATION_LIMIT,
            preferred_scope: FreezeScopeMode::FullTrackPreFader,
            exclude_frozen: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreezeRecommendation {
    pub track_id: u64,
    pub slot_index: usize,
    pub track_name_zh: String,
    pub cpu_share_pct: f32,
    pub pdc_samples: u32,
    pub estimated_saved_cpu_pct: f32,
    pub freeze_priority_score: f32,
    pub scope: FreezeScopeMode,
    pub severity: HotspotSeverity,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthRecoveryActionKind {
    NoActionNeeded,
    FreezeSingleTrack { track_id: u64 },
    FreezeTopHotspots { count: usize },
    UnfreezeAllTracks,
    SuspendNonAudibleAnalysis,
    BypassNonEssentialTails,
    EvictColdStreamBlocks,
    RunProjectHealthRepair,
}

impl HealthRecoveryActionKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::NoActionNeeded => "保持当前实时监听状态",
            Self::FreezeSingleTrack { .. } => "冻结单条热点轨",
            Self::FreezeTopHotspots { .. } => "批量冻结前排热点轨",
            Self::UnfreezeAllTracks => "无损解冻全部轨道",
            Self::SuspendNonAudibleAnalysis => "暂停非听觉频谱分析",
            Self::BypassNonEssentialTails => "旁路非关键混响尾音",
            Self::EvictColdStreamBlocks => "收紧流式缓存并驱逐冷区块",
            Self::RunProjectHealthRepair => "执行工程健康自检修复",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthRecoveryAction {
    pub priority_rank: u8,
    pub kind: HealthRecoveryActionKind,
    pub title_zh: String,
    pub detail_zh: String,
    pub estimated_cpu_relief_pct: f32,
    pub requires_control_room_bypass: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectHealthHeatmapBridge {
    sample_rate_hz: u32,
    total_budget_us: f32,
    total_used_us: f32,
    xrun_risk_score: f32,
    active_tier: ShedTier,
    active_track_count: u16,
    stream_cache_used_mb: f32,
    stream_cache_soft_mb: f32,
    stream_cache_hard_mb: f32,
    doctor_badge: DoctorHealthBadge,
    control_room_offline_bypass: bool,
    selected_track_id: Option<u64>,
    sort_mode: HeatmapSortMode,
    layout_mode: HeatmapLayoutMode,
    theme_id: DawThemeId,
    sequence: u64,
    cells: Vec<HeatmapMatrixCell>,
    track_slot_index: BTreeMap<u64, usize>,
    status_message_zh: String,
}

impl Default for ProjectHealthHeatmapBridge {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ).unwrap_or_else(|_| Self::with_fallback_sample_rate())
    }
}

impl ProjectHealthHeatmapBridge {
    pub fn new(sample_rate_hz: u32) -> Result<Self, ProjectHealthHeatmapBridgeError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut cells = Vec::with_capacity(HEATMAP_MAX_TRACKS);
        let mut track_slot_index = BTreeMap::new();
        for slot in 0..HEATMAP_MAX_TRACKS {
            let cell = HeatmapMatrixCell::default_for_slot(slot);
            track_slot_index.insert(cell.track_id, slot);
            cells.push(cell);
        }
        Ok(Self {
            sample_rate_hz,
            total_budget_us: 2_666.7,
            total_used_us: 0.0,
            xrun_risk_score: 0.0,
            active_tier: ShedTier::Nominal,
            active_track_count: 0,
            stream_cache_used_mb: 0.0,
            stream_cache_soft_mb: DEFAULT_STREAM_CACHE_SOFT_MB,
            stream_cache_hard_mb: DEFAULT_STREAM_CACHE_HARD_MB,
            doctor_badge: DoctorHealthBadge::Healthy,
            control_room_offline_bypass: true,
            selected_track_id: Some(1),
            sort_mode: HeatmapSortMode::CpuHotspot,
            layout_mode: HeatmapLayoutMode::SplitDualColumn,
            theme_id: DawThemeId::Dark,
            sequence: 0,
            cells,
            track_slot_index,
            status_message_zh: "百轨健康热力矩阵已就绪，等待实时负载采样".to_owned(),
        })
    }

    fn with_fallback_sample_rate() -> Self {
        let mut cells = Vec::with_capacity(HEATMAP_MAX_TRACKS);
        let mut track_slot_index = BTreeMap::new();
        for slot in 0..HEATMAP_MAX_TRACKS {
            let cell = HeatmapMatrixCell::default_for_slot(slot);
            track_slot_index.insert(cell.track_id, slot);
            cells.push(cell);
        }
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            total_budget_us: 2_666.7,
            total_used_us: 0.0,
            xrun_risk_score: 0.0,
            active_tier: ShedTier::Nominal,
            active_track_count: 0,
            stream_cache_used_mb: 0.0,
            stream_cache_soft_mb: DEFAULT_STREAM_CACHE_SOFT_MB,
            stream_cache_hard_mb: DEFAULT_STREAM_CACHE_HARD_MB,
            doctor_badge: DoctorHealthBadge::Healthy,
            control_room_offline_bypass: true,
            selected_track_id: Some(1),
            sort_mode: HeatmapSortMode::CpuHotspot,
            layout_mode: HeatmapLayoutMode::SplitDualColumn,
            theme_id: DawThemeId::Dark,
            sequence: 0,
            cells,
            track_slot_index,
            status_message_zh: "百轨健康热力矩阵已就绪，等待实时负载采样".to_owned(),
        }
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn sequence(&self) -> u64 {
        self.sequence
    }

    #[must_use]
    pub const fn control_room_offline_bypass(&self) -> bool {
        self.control_room_offline_bypass
    }

    #[must_use]
    pub fn status_message_zh(&self) -> &str {
        &self.status_message_zh
    }

    #[must_use]
    pub const fn selected_track_id(&self) -> Option<u64> {
        self.selected_track_id
    }

    pub fn set_control_room_offline_bypass(&mut self, enabled: bool) {
        self.control_room_offline_bypass = enabled;
        self.status_message_zh = if enabled {
            "已开启控制室离线旁路，可安全签发冻结计划".to_owned()
        } else {
            "当前关闭控制室离线旁路，冻结计划签发将被安全阻断".to_owned()
        };
    }

    pub fn set_doctor_badge(&mut self, badge: DoctorHealthBadge) {
        self.doctor_badge = badge;
    }

    pub fn set_stream_cache_watermark(&mut self, used_mb: f32, soft_mb: f32, hard_mb: f32) {
        let safe_soft = sanitize_non_negative(soft_mb).max(1.0);
        let safe_hard = sanitize_non_negative(hard_mb).max(safe_soft);
        self.stream_cache_soft_mb = safe_soft;
        self.stream_cache_hard_mb = safe_hard;
        self.stream_cache_used_mb = sanitize_non_negative(used_mb).min(safe_hard * 1.5);
    }

    #[must_use]
    pub fn current_watermark_level(&self) -> WatermarkLevel {
        if self.stream_cache_used_mb >= self.stream_cache_hard_mb {
            WatermarkLevel::HardLimitReached
        } else if self.stream_cache_used_mb >= self.stream_cache_soft_mb {
            WatermarkLevel::SoftExceeded
        } else {
            WatermarkLevel::Normal
        }
    }

    pub fn record_track_name_zh(
        &mut self,
        slot: usize,
        track_id: u64,
        name_zh: impl Into<String>,
    ) -> Result<(), ProjectHealthHeatmapBridgeError> {
        let cell = self
            .cells
            .get_mut(slot)
            .ok_or(ProjectHealthHeatmapBridgeError::TrackSlotOutOfRange { slot })?;
        let old_id = cell.track_id;
        if old_id != track_id {
            self.track_slot_index.remove(&old_id);
            cell.track_id = track_id;
            self.track_slot_index.insert(track_id, slot);
        }
        let candidate = name_zh.into();
        if !candidate.trim().is_empty() {
            cell.track_name_zh = candidate;
        }
        Ok(())
    }

    pub fn record_track_memory_mb(
        &mut self,
        slot: usize,
        memory_mb: f32,
    ) -> Result<(), ProjectHealthHeatmapBridgeError> {
        let cell = self
            .cells
            .get_mut(slot)
            .ok_or(ProjectHealthHeatmapBridgeError::TrackSlotOutOfRange { slot })?;
        cell.memory_mb = sanitize_non_negative(memory_mb);
        cell.freeze_priority_score = compute_freeze_priority_score(
            cell.cpu_share_pct,
            cell.memory_mb,
            cell.pdc_samples,
            cell.frozen,
        );
        Ok(())
    }

    pub fn set_track_frozen(
        &mut self,
        track_id: u64,
        frozen: bool,
    ) -> Result<(), ProjectHealthHeatmapBridgeError> {
        let Some(&slot) = self.track_slot_index.get(&track_id) else {
            return Err(ProjectHealthHeatmapBridgeError::TrackSlotOutOfRange {
                slot: HEATMAP_MAX_TRACKS,
            });
        };
        if let Some(cell) = self.cells.get_mut(slot) {
            cell.frozen = frozen;
            if frozen {
                cell.cpu_share_pct = 0.0;
                cell.ema_block_us = 0.0;
                cell.p99_block_us = 0.0;
                cell.pdc_samples = 0;
                cell.freeze_priority_score = 0.0;
                cell.severity = HotspotSeverity::Normal;
            }
            self.status_message_zh = if frozen {
                format!("已标记冻结：{}", cell.track_name_zh)
            } else {
                format!("已恢复实时处理：{}", cell.track_name_zh)
            };
        }
        Ok(())
    }

    pub fn ingest_load_shedder_snapshot(&mut self, snapshot: &LoadShedderSnapshot) {
        self.total_budget_us = sanitize_non_negative(snapshot.total_budget_us).max(1.0);
        self.total_used_us = sanitize_non_negative(snapshot.total_used_us);
        self.xrun_risk_score = sanitize_f32(snapshot.xrun_risk_score).clamp(0.0, 1.0);
        self.active_tier = snapshot.active_tier;
        self.active_track_count = snapshot.active_track_count.min(HEATMAP_MAX_TRACKS as u16);

        for hotspot in &snapshot.top_hotspots {
            if hotspot.track_id == 0 {
                continue;
            }
            self.apply_hotspot_record(hotspot);
        }

        self.sequence = self.sequence.saturating_add(1);
        let abnormal_count = self.count_abnormal_tracks();
        self.status_message_zh = format!(
            "已采集第 {} 帧负载快照：{}，异常热点轨 {} 条",
            self.sequence,
            shed_tier_label_zh(self.active_tier),
            abnormal_count
        );
    }

    pub fn ingest_track_hotspot(
        &mut self,
        slot: usize,
        hotspot: &TrackCpuHotspot,
        memory_mb: f32,
    ) -> Result<(), ProjectHealthHeatmapBridgeError> {
        let cell = self
            .cells
            .get_mut(slot)
            .ok_or(ProjectHealthHeatmapBridgeError::TrackSlotOutOfRange { slot })?;
        let old_id = cell.track_id;
        let next_id = if hotspot.track_id == 0 {
            old_id
        } else {
            hotspot.track_id
        };
        if old_id != next_id {
            self.track_slot_index.remove(&old_id);
            cell.track_id = next_id;
            self.track_slot_index.insert(next_id, slot);
        }
        let cpu = sanitize_non_negative(hotspot.cpu_share_pct).min(100.0);
        let ema = sanitize_non_negative(hotspot.ema_block_us);
        let p99 = sanitize_non_negative(hotspot.p99_block_us);
        let mem = sanitize_non_negative(memory_mb);
        cell.static_weight = sanitize_non_negative(hotspot.static_weight);
        cell.ema_block_us = ema;
        cell.p99_block_us = p99;
        cell.cpu_share_pct = cpu;
        cell.memory_mb = mem;
        cell.pdc_samples = hotspot.pdc_samples;
        cell.frozen = hotspot.frozen;
        let raw_score = sanitize_non_negative(hotspot.freeze_priority_score);
        cell.freeze_priority_score = if hotspot.frozen {
            0.0
        } else if raw_score > 0.0 {
            raw_score
        } else {
            compute_freeze_priority_score(cpu, mem, hotspot.pdc_samples, false)
        };
        cell.severity = if hotspot.frozen {
            HotspotSeverity::Normal
        } else {
            HotspotSeverity::classify(cpu, p99, self.total_budget_us)
        };
        Ok(())
    }

    #[must_use]
    pub fn build_matrix_snapshot(&self) -> HeatmapMatrixSnapshot {
        let mut cpu_sum = 0.0_f32;
        let mut max_pdc = 0_u32;
        let mut frozen_count = 0_u16;
        let mut abnormal_count = 0_u16;
        for cell in &self.cells {
            cpu_sum += cell.cpu_share_pct;
            if cell.pdc_samples > max_pdc {
                max_pdc = cell.pdc_samples;
            }
            if cell.frozen {
                frozen_count = frozen_count.saturating_add(1);
            }
            if cell.severity != HotspotSeverity::Normal && !cell.frozen {
                abnormal_count = abnormal_count.saturating_add(1);
            }
        }
        let watermark = self.current_watermark_level();
        let total_pdc_ms = (max_pdc as f32) * 1_000.0 / (self.sample_rate_hz.max(1) as f32);
        HeatmapMatrixSnapshot {
            sequence: self.sequence,
            sample_rate_hz: self.sample_rate_hz,
            total_budget_us: self.total_budget_us,
            total_used_us: self.total_used_us,
            total_cpu_pct: cpu_sum.clamp(0.0, 100.0),
            xrun_risk_score: self.xrun_risk_score,
            active_tier: self.active_tier,
            active_tier_label_zh: shed_tier_label_zh(self.active_tier).to_owned(),
            active_track_count: self.active_track_count,
            frozen_track_count: frozen_count,
            abnormal_track_count: abnormal_count,
            stream_cache_used_mb: self.stream_cache_used_mb,
            stream_cache_soft_mb: self.stream_cache_soft_mb,
            stream_cache_hard_mb: self.stream_cache_hard_mb,
            watermark_level: watermark,
            watermark_label_zh: watermark_label_zh(watermark).to_owned(),
            total_pdc_samples: max_pdc,
            total_pdc_ms,
            doctor_badge: self.doctor_badge,
            cells: self.cells.clone(),
        }
    }

    #[must_use]
    pub fn locate_abnormal_hotspots(
        &self,
        min_severity: HotspotSeverity,
    ) -> Vec<HotspotLocatorResult> {
        let mut results: Vec<HotspotLocatorResult> = self
            .cells
            .iter()
            .filter(|cell| !cell.frozen && cell.severity >= min_severity)
            .map(cell_to_locator)
            .collect();
        results.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| b.cpu_share_pct.total_cmp(&a.cpu_share_pct))
                .then_with(|| b.p99_block_us.total_cmp(&a.p99_block_us))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });
        results
    }

    #[must_use]
    pub fn locate_top_hotspots(&self, limit: usize) -> Vec<HotspotLocatorResult> {
        if limit == 0 {
            return Vec::new();
        }
        let mut results: Vec<HotspotLocatorResult> = self
            .cells
            .iter()
            .filter(|cell| !cell.frozen && (cell.cpu_share_pct > 0.0 || cell.p99_block_us > 0.0))
            .map(cell_to_locator)
            .collect();
        results.sort_by(|a, b| {
            b.freeze_priority_score
                .total_cmp(&a.freeze_priority_score)
                .then_with(|| b.cpu_share_pct.total_cmp(&a.cpu_share_pct))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });
        results.truncate(limit);
        results
    }

    #[must_use]
    pub fn select_and_locate_track(&mut self, track_id: u64) -> Option<HotspotLocatorResult> {
        let &slot = self.track_slot_index.get(&track_id)?;
        let cell = self.cells.get(slot)?;
        self.selected_track_id = Some(track_id);
        let located = cell_to_locator(cell);
        self.status_message_zh = format!(
            "已定位{}（{}），负载 {:.1}%，状态：{}",
            located.track_name_zh,
            located.location_label_zh,
            located.cpu_share_pct,
            located.severity_label_zh
        );
        Some(located)
    }

    #[must_use]
    pub fn filter_freeze_recommendations(
        &self,
        policy: FreezeRecommendationPolicy,
    ) -> Vec<FreezeRecommendation> {
        if policy.max_recommendations == 0 {
            return Vec::new();
        }
        let min_cpu = sanitize_non_negative(policy.min_cpu_share_pct);
        let min_score = sanitize_non_negative(policy.min_freeze_priority_score);
        let mut candidates: Vec<&HeatmapMatrixCell> = self
            .cells
            .iter()
            .filter(|cell| {
                if policy.exclude_frozen && cell.frozen {
                    return false;
                }
                cell.cpu_share_pct >= min_cpu && cell.freeze_priority_score >= min_score
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.freeze_priority_score
                .total_cmp(&a.freeze_priority_score)
                .then_with(|| b.cpu_share_pct.total_cmp(&a.cpu_share_pct))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });
        candidates
            .into_iter()
            .take(policy.max_recommendations)
            .map(|cell| {
                let estimated_saved = (cell.cpu_share_pct * 0.88).clamp(0.0, cell.cpu_share_pct);
                FreezeRecommendation {
                    track_id: cell.track_id,
                    slot_index: cell.slot_index,
                    track_name_zh: cell.track_name_zh.clone(),
                    cpu_share_pct: cell.cpu_share_pct,
                    pdc_samples: cell.pdc_samples,
                    estimated_saved_cpu_pct: estimated_saved,
                    freeze_priority_score: cell.freeze_priority_score,
                    scope: policy.preferred_scope,
                    severity: cell.severity,
                    reason_zh: format!(
                        "负载 {:.1}%（{}），预计冻结后可释放 {:.1}% 算力",
                        cell.cpu_share_pct,
                        cell.severity.label_zh(),
                        estimated_saved
                    ),
                }
            })
            .collect()
    }

    pub fn build_freeze_target_specs(
        &self,
        policy: FreezeRecommendationPolicy,
    ) -> Result<Vec<FreezeTargetSpec>, ProjectHealthHeatmapBridgeError> {
        if !self.control_room_offline_bypass {
            return Err(ProjectHealthHeatmapBridgeError::ControlRoomOfflineBypassRequired);
        }
        let recommendations = self.filter_freeze_recommendations(policy);
        if recommendations.is_empty() {
            return Err(ProjectHealthHeatmapBridgeError::NoHotspotCandidates);
        }
        Ok(recommendations
            .into_iter()
            .map(|item| FreezeTargetSpec {
                track_id: TrackId::new(item.track_id),
                scope: item.scope,
                sample_rate_hz: self.sample_rate_hz,
                pdc_samples: item.pdc_samples,
                control_room_offline_bypass: true,
            })
            .collect())
    }

    #[must_use]
    pub fn map_recovery_actions(
        &self,
        policy: FreezeRecommendationPolicy,
    ) -> Vec<HealthRecoveryAction> {
        let mut actions = Vec::new();
        let mut rank = 1_u8;
        let recs = self.filter_freeze_recommendations(policy);
        let watermark = self.current_watermark_level();

        if self.doctor_badge == DoctorHealthBadge::NeedsRepair {
            actions.push(HealthRecoveryAction {
                priority_rank: rank,
                kind: HealthRecoveryActionKind::RunProjectHealthRepair,
                title_zh: HealthRecoveryActionKind::RunProjectHealthRepair
                    .label_zh()
                    .to_owned(),
                detail_zh: "检测到工程健康异常，建议先运行自检修复再批量冻结".to_owned(),
                estimated_cpu_relief_pct: 0.0,
                requires_control_room_bypass: false,
            });
            rank = rank.saturating_add(1);
        }

        if watermark == WatermarkLevel::HardLimitReached {
            actions.push(HealthRecoveryAction {
                priority_rank: rank,
                kind: HealthRecoveryActionKind::EvictColdStreamBlocks,
                title_zh: HealthRecoveryActionKind::EvictColdStreamBlocks
                    .label_zh()
                    .to_owned(),
                detail_zh: format!(
                    "流式缓存已达 {:.1} 兆字节（硬上限 {:.1} 兆字节），建议立即驱逐冷区块",
                    self.stream_cache_used_mb, self.stream_cache_hard_mb
                ),
                estimated_cpu_relief_pct: 2.0,
                requires_control_room_bypass: false,
            });
            rank = rank.saturating_add(1);
        }

        match self.active_tier {
            ShedTier::EmergencyAutoFreezeCandidate => {
                if !recs.is_empty() {
                    let count = recs.len();
                    let relief: f32 = recs.iter().map(|r| r.estimated_saved_cpu_pct).sum();
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::FreezeTopHotspots { count },
                        title_zh: format!("一键冻结前 {count} 条热点轨"),
                        detail_zh: format!(
                            "当前处于紧急保护模式，优先冻结高负载轨道可预计释放 {:.1}% 算力",
                            relief
                        ),
                        estimated_cpu_relief_pct: relief,
                        requires_control_room_bypass: true,
                    });
                    rank = rank.saturating_add(1);
                }
                actions.push(HealthRecoveryAction {
                    priority_rank: rank,
                    kind: HealthRecoveryActionKind::BypassNonEssentialTails,
                    title_zh: HealthRecoveryActionKind::BypassNonEssentialTails
                        .label_zh()
                        .to_owned(),
                    detail_zh: "临时旁路非关键混响与延迟尾音，降低爆音风险".to_owned(),
                    estimated_cpu_relief_pct: 6.5,
                    requires_control_room_bypass: false,
                });
                rank = rank.saturating_add(1);
                actions.push(HealthRecoveryAction {
                    priority_rank: rank,
                    kind: HealthRecoveryActionKind::SuspendNonAudibleAnalysis,
                    title_zh: HealthRecoveryActionKind::SuspendNonAudibleAnalysis
                        .label_zh()
                        .to_owned(),
                    detail_zh: "暂停频谱与响度可视化后台分析，为实时音频腾出余量".to_owned(),
                    estimated_cpu_relief_pct: 3.0,
                    requires_control_room_bypass: false,
                });
            }
            ShedTier::BypassNonEssentialTails => {
                actions.push(HealthRecoveryAction {
                    priority_rank: rank,
                    kind: HealthRecoveryActionKind::BypassNonEssentialTails,
                    title_zh: HealthRecoveryActionKind::BypassNonEssentialTails
                        .label_zh()
                        .to_owned(),
                    detail_zh: "接近音频缓冲死线，建议先旁路非关键尾音处理".to_owned(),
                    estimated_cpu_relief_pct: 6.0,
                    requires_control_room_bypass: false,
                });
                rank = rank.saturating_add(1);
                if !recs.is_empty() {
                    let count = recs.len();
                    let relief: f32 = recs.iter().map(|r| r.estimated_saved_cpu_pct).sum();
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::FreezeTopHotspots { count },
                        title_zh: format!("一键冻结前 {count} 条热点轨"),
                        detail_zh: format!("预计释放 {:.1}% 算力，恢复稳定实时余量", relief),
                        estimated_cpu_relief_pct: relief,
                        requires_control_room_bypass: true,
                    });
                }
            }
            ShedTier::SuspendNonAudibleAnalysis => {
                actions.push(HealthRecoveryAction {
                    priority_rank: rank,
                    kind: HealthRecoveryActionKind::SuspendNonAudibleAnalysis,
                    title_zh: HealthRecoveryActionKind::SuspendNonAudibleAnalysis
                        .label_zh()
                        .to_owned(),
                    detail_zh: "暂停非听觉分析任务可快速降低界面线程与采样抢占".to_owned(),
                    estimated_cpu_relief_pct: 3.0,
                    requires_control_room_bypass: false,
                });
                rank = rank.saturating_add(1);
                if let Some(top) = recs.first() {
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::FreezeSingleTrack {
                            track_id: top.track_id,
                        },
                        title_zh: format!("冻结{}", top.track_name_zh),
                        detail_zh: top.reason_zh.clone(),
                        estimated_cpu_relief_pct: top.estimated_saved_cpu_pct,
                        requires_control_room_bypass: true,
                    });
                }
            }
            ShedTier::AdvisoryFreeze => {
                if !recs.is_empty() {
                    let count = recs.len();
                    let relief: f32 = recs.iter().map(|r| r.estimated_saved_cpu_pct).sum();
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::FreezeTopHotspots { count },
                        title_zh: format!("建议冻结前 {count} 条热点轨"),
                        detail_zh: format!("当前出现轻度热点集中，预计可释放 {:.1}% 算力", relief),
                        estimated_cpu_relief_pct: relief,
                        requires_control_room_bypass: true,
                    });
                }
            }
            ShedTier::Nominal => {
                if watermark == WatermarkLevel::SoftExceeded {
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::EvictColdStreamBlocks,
                        title_zh: HealthRecoveryActionKind::EvictColdStreamBlocks
                            .label_zh()
                            .to_owned(),
                        detail_zh: "处理器余量充足，但流式缓存接近软上限，建议清理冷区块"
                            .to_owned(),
                        estimated_cpu_relief_pct: 0.5,
                        requires_control_room_bypass: false,
                    });
                } else if actions.is_empty() {
                    actions.push(HealthRecoveryAction {
                        priority_rank: rank,
                        kind: HealthRecoveryActionKind::NoActionNeeded,
                        title_zh: HealthRecoveryActionKind::NoActionNeeded
                            .label_zh()
                            .to_owned(),
                        detail_zh: "当前百轨实时负载与缓存水位均处于安全区间".to_owned(),
                        estimated_cpu_relief_pct: 0.0,
                        requires_control_room_bypass: false,
                    });
                }
            }
        }

        actions
    }

    pub fn map_view_action_to_recovery(
        &mut self,
        action: ProjectHealthHeatmapAction,
    ) -> Option<HealthRecoveryActionKind> {
        match action {
            ProjectHealthHeatmapAction::SelectTrack(track_id) => {
                let _ = self.select_and_locate_track(track_id);
                None
            }
            ProjectHealthHeatmapAction::SetSortMode(mode) => {
                self.sort_mode = mode;
                self.status_message_zh = format!("已切换排序方式：{}", mode.label_zh());
                None
            }
            ProjectHealthHeatmapAction::SetLayoutMode(mode) => {
                self.layout_mode = mode;
                None
            }
            ProjectHealthHeatmapAction::FreezeSelectedTrack => {
                let track_id = self.selected_track_id?;
                Some(HealthRecoveryActionKind::FreezeSingleTrack { track_id })
            }
            ProjectHealthHeatmapAction::FreezeTopFiveHotspots => {
                Some(HealthRecoveryActionKind::FreezeTopHotspots {
                    count: DEFAULT_FREEZE_RECOMMENDATION_LIMIT,
                })
            }
            ProjectHealthHeatmapAction::UnfreezeAllTracks => {
                Some(HealthRecoveryActionKind::UnfreezeAllTracks)
            }
        }
    }

    pub fn apply_recovery_action(
        &mut self,
        kind: HealthRecoveryActionKind,
        policy: FreezeRecommendationPolicy,
    ) -> Result<usize, ProjectHealthHeatmapBridgeError> {
        match kind {
            HealthRecoveryActionKind::NoActionNeeded => {
                self.status_message_zh = "当前系统运行健康，无需执行降载动作".to_owned();
                Ok(0)
            }
            HealthRecoveryActionKind::FreezeSingleTrack { track_id } => {
                if !self.control_room_offline_bypass {
                    return Err(ProjectHealthHeatmapBridgeError::ControlRoomOfflineBypassRequired);
                }
                self.set_track_frozen(track_id, true)?;
                self.recompute_shed_tier();
                Ok(1)
            }
            HealthRecoveryActionKind::FreezeTopHotspots { count } => {
                if !self.control_room_offline_bypass {
                    return Err(ProjectHealthHeatmapBridgeError::ControlRoomOfflineBypassRequired);
                }
                let mut effective = policy;
                effective.max_recommendations = count;
                let recs = self.filter_freeze_recommendations(effective);
                if recs.is_empty() {
                    return Err(ProjectHealthHeatmapBridgeError::NoHotspotCandidates);
                }
                let frozen_count = recs.len();
                for item in recs {
                    let _ = self.set_track_frozen(item.track_id, true);
                }
                self.recompute_shed_tier();
                self.status_message_zh = format!("已一键冻结前 {frozen_count} 条热点轨");
                Ok(frozen_count)
            }
            HealthRecoveryActionKind::UnfreezeAllTracks => {
                let mut restored = 0_usize;
                for cell in &mut self.cells {
                    if cell.frozen {
                        cell.frozen = false;
                        restored = restored.saturating_add(1);
                    }
                }
                self.recompute_shed_tier();
                self.status_message_zh = format!("已无损解冻 {restored} 条轨道");
                Ok(restored)
            }
            HealthRecoveryActionKind::SuspendNonAudibleAnalysis => {
                self.status_message_zh = "已下发指令：暂停非听觉频谱分析任务".to_owned();
                Ok(1)
            }
            HealthRecoveryActionKind::BypassNonEssentialTails => {
                self.status_message_zh = "已下发指令：临时旁路非关键混响与延迟尾音".to_owned();
                Ok(1)
            }
            HealthRecoveryActionKind::EvictColdStreamBlocks => {
                self.stream_cache_used_mb =
                    (self.stream_cache_used_mb * 0.72).min(self.stream_cache_soft_mb * 0.9);
                self.status_message_zh = format!(
                    "已驱逐流式缓存冷区块，当前水位 {:.1} 兆字节",
                    self.stream_cache_used_mb
                );
                Ok(1)
            }
            HealthRecoveryActionKind::RunProjectHealthRepair => {
                self.doctor_badge = DoctorHealthBadge::Healthy;
                self.status_message_zh = "已完成工程健康自检修复，状态恢复正常".to_owned();
                Ok(1)
            }
        }
    }

    #[must_use]
    pub fn build_view_state(&self) -> ProjectHealthHeatmapState {
        let snap = self.build_matrix_snapshot();
        ProjectHealthHeatmapState {
            theme_id: self.theme_id,
            layout_mode: self.layout_mode,
            sort_mode: self.sort_mode,
            total_cpu_pct: snap.total_cpu_pct,
            stream_cache_used_mb: snap.stream_cache_used_mb,
            stream_cache_hard_mb: snap.stream_cache_hard_mb,
            total_pdc_ms: snap.total_pdc_ms,
            shed_tier: snap.active_tier,
            doctor_badge: snap.doctor_badge,
            tracks: snap
                .cells
                .iter()
                .map(HeatmapMatrixCell::to_view_cell)
                .collect(),
            selected_track_id: self.selected_track_id,
            status_message_zh: self.status_message_zh.clone(),
        }
    }

    pub fn sync_to_view_state(&self, view_state: &mut ProjectHealthHeatmapState) {
        let snap = self.build_matrix_snapshot();
        view_state.theme_id = self.theme_id;
        view_state.layout_mode = self.layout_mode;
        view_state.sort_mode = self.sort_mode;
        view_state.total_cpu_pct = snap.total_cpu_pct;
        view_state.stream_cache_used_mb = snap.stream_cache_used_mb;
        view_state.stream_cache_hard_mb = snap.stream_cache_hard_mb;
        view_state.total_pdc_ms = snap.total_pdc_ms;
        view_state.shed_tier = snap.active_tier;
        view_state.doctor_badge = snap.doctor_badge;
        view_state.tracks = snap
            .cells
            .iter()
            .map(HeatmapMatrixCell::to_view_cell)
            .collect();
        view_state.selected_track_id = self.selected_track_id;
        view_state.status_message_zh = self.status_message_zh.clone();
    }

    fn apply_hotspot_record(&mut self, hotspot: &TrackCpuHotspot) {
        let slot = if let Some(&existing) = self.track_slot_index.get(&hotspot.track_id) {
            existing
        } else if let Some(free) = self.find_reusable_slot() {
            let old_id = self.cells[free].track_id;
            self.track_slot_index.remove(&old_id);
            self.cells[free].track_id = hotspot.track_id;
            self.cells[free].track_name_zh = format!("第 {:03} 轨", hotspot.track_id);
            self.track_slot_index.insert(hotspot.track_id, free);
            free
        } else {
            return;
        };
        let memory_mb = self.cells[slot].memory_mb;
        let _ = self.ingest_track_hotspot(slot, hotspot, memory_mb);
    }

    fn find_reusable_slot(&self) -> Option<usize> {
        self.cells
            .iter()
            .position(|cell| cell.cpu_share_pct <= 0.0 && cell.p99_block_us <= 0.0 && !cell.frozen)
    }

    fn count_abnormal_tracks(&self) -> usize {
        self.cells
            .iter()
            .filter(|cell| !cell.frozen && cell.severity != HotspotSeverity::Normal)
            .count()
    }

    fn recompute_shed_tier(&mut self) {
        let total_cpu: f32 = self
            .cells
            .iter()
            .map(|c| c.cpu_share_pct)
            .sum::<f32>()
            .min(100.0);
        self.active_tier = match total_cpu.total_cmp(&95.0) {
            Ordering::Greater | Ordering::Equal => ShedTier::EmergencyAutoFreezeCandidate,
            Ordering::Less => {
                if total_cpu >= 85.0 {
                    ShedTier::BypassNonEssentialTails
                } else if total_cpu >= 75.0 {
                    ShedTier::SuspendNonAudibleAnalysis
                } else if total_cpu >= 60.0 {
                    ShedTier::AdvisoryFreeze
                } else {
                    ShedTier::Nominal
                }
            }
        };
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ProjectHealthHeatmapBridgeError> {
    if !(MIN_FREEZE_SAMPLE_RATE_HZ..=MAX_FREEZE_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ProjectHealthHeatmapBridgeError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn sanitize_non_negative(value: f32) -> f32 {
    let clean = sanitize_f32(value);
    if clean > 0.0 { clean } else { 0.0 }
}

fn compute_freeze_priority_score(
    cpu_share_pct: f32,
    memory_mb: f32,
    pdc_samples: u32,
    frozen: bool,
) -> f32 {
    if frozen {
        return 0.0;
    }
    sanitize_non_negative(cpu_share_pct) * 14.0
        + sanitize_non_negative(memory_mb) * 1.5
        + (pdc_samples as f32) * 0.02
}

fn cell_to_locator(cell: &HeatmapMatrixCell) -> HotspotLocatorResult {
    HotspotLocatorResult {
        slot_index: cell.slot_index,
        row: cell.row,
        col: cell.col,
        track_id: cell.track_id,
        track_name_zh: cell.track_name_zh.clone(),
        cpu_share_pct: cell.cpu_share_pct,
        p99_block_us: cell.p99_block_us,
        memory_mb: cell.memory_mb,
        pdc_samples: cell.pdc_samples,
        freeze_priority_score: cell.freeze_priority_score,
        severity: cell.severity,
        severity_label_zh: cell.severity.label_zh().to_owned(),
        location_label_zh: format!("第 {} 行第 {} 列", cell.row + 1, cell.col + 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_hotspot(track_id: u64, cpu_share_pct: f32, p99_us: f32, pdc: u32) -> TrackCpuHotspot {
        TrackCpuHotspot {
            track_id,
            static_weight: 2.0,
            ema_block_us: p99_us * 0.7,
            p99_block_us: p99_us,
            cpu_share_pct,
            pdc_samples: pdc,
            frozen: false,
            freeze_priority_score: cpu_share_pct * 15.0,
        }
    }

    #[test]
    fn default_bridge_initializes_128_track_8x16_matrix() {
        let Ok(bridge) = ProjectHealthHeatmapBridge::new(48_000) else {
            assert!(false, "48000 Hz 应成功初始化桥接模块");
            return;
        };
        let snap = bridge.build_matrix_snapshot();
        assert_eq!(snap.cells.len(), HEATMAP_MAX_TRACKS);
        assert_eq!(
            HEATMAP_MATRIX_ROWS * HEATMAP_MATRIX_COLS,
            HEATMAP_MAX_TRACKS
        );
        assert_eq!(snap.cells[0].row, 0);
        assert_eq!(snap.cells[0].col, 0);
        assert_eq!(snap.cells[17].row, 1);
        assert_eq!(snap.cells[17].col, 1);
        assert_eq!(snap.cells[127].row, 7);
        assert_eq!(snap.cells[127].col, 15);
        assert_eq!(snap.active_tier, ShedTier::Nominal);
        assert_eq!(snap.watermark_level, WatermarkLevel::Normal);
    }

    #[test]
    fn invalid_sample_rate_and_slot_return_chinese_errors() {
        let err = ProjectHealthHeatmapBridge::new(1_000);
        assert!(matches!(
            err,
            Err(ProjectHealthHeatmapBridgeError::InvalidSampleRate {
                sample_rate_hz: 1_000
            })
        ));
        if let Err(error) = err {
            assert!(error.to_string().contains("赫兹"));
        }

        let mut bridge = ProjectHealthHeatmapBridge::default();
        let slot_err = bridge.record_track_memory_mb(HEATMAP_MAX_TRACKS, 12.0);
        assert!(matches!(
            slot_err,
            Err(ProjectHealthHeatmapBridgeError::TrackSlotOutOfRange { slot: 128 })
        ));
        if let Err(error) = slot_err {
            assert!(error.to_string().contains("轨道槽位"));
        }
    }

    #[test]
    fn ingest_load_shedder_snapshot_sanitizes_non_finite_values() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let mut snapshot = LoadShedderSnapshot {
            total_budget_us: f32::NAN,
            total_used_us: f32::INFINITY,
            xrun_risk_score: 2.5,
            active_tier: ShedTier::AdvisoryFreeze,
            active_track_count: 130,
            top_hotspots: [TrackCpuHotspot::EMPTY; 16],
        };
        snapshot.top_hotspots[0] = TrackCpuHotspot {
            track_id: 5,
            static_weight: f32::NEG_INFINITY,
            ema_block_us: -10.0,
            p99_block_us: f32::NAN,
            cpu_share_pct: 9.5,
            pdc_samples: 256,
            frozen: false,
            freeze_priority_score: f32::NAN,
        };
        bridge.ingest_load_shedder_snapshot(&snapshot);
        let built = bridge.build_matrix_snapshot();
        assert_eq!(built.sequence, 1);
        assert_eq!(built.active_track_count, 128);
        assert!(built.total_budget_us.is_finite() && built.total_budget_us >= 1.0);
        assert!(built.total_used_us.is_finite());
        assert_eq!(built.xrun_risk_score, 1.0);
        assert_eq!(built.cells[4].track_id, 5);
        assert_eq!(built.cells[4].ema_block_us, 0.0);
        assert_eq!(built.cells[4].p99_block_us, 0.0);
        assert!(built.cells[4].freeze_priority_score > 0.0);
    }

    #[test]
    fn locate_abnormal_hotspots_orders_by_severity_then_cpu() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.ingest_track_hotspot(0, &sample_hotspot(1, 2.5, 220.0, 64), 4.0);
        let _ = bridge.ingest_track_hotspot(1, &sample_hotspot(2, 14.0, 1400.0, 512), 16.0);
        let _ = bridge.ingest_track_hotspot(2, &sample_hotspot(3, 7.2, 620.0, 128), 8.0);
        let _ = bridge.ingest_track_hotspot(3, &sample_hotspot(4, 0.4, 20.0, 0), 1.0);

        let all_abnormal = bridge.locate_abnormal_hotspots(HotspotSeverity::Elevated);
        assert_eq!(all_abnormal.len(), 3);
        assert_eq!(all_abnormal[0].track_id, 2);
        assert_eq!(all_abnormal[0].severity, HotspotSeverity::Critical);
        assert_eq!(all_abnormal[1].track_id, 3);
        assert_eq!(all_abnormal[1].severity, HotspotSeverity::High);
        assert_eq!(all_abnormal[2].track_id, 1);
        assert_eq!(all_abnormal[2].severity, HotspotSeverity::Elevated);
        assert!(all_abnormal[0].location_label_zh.contains("第 1 行第 2 列"));

        let critical_only = bridge.locate_abnormal_hotspots(HotspotSeverity::Critical);
        assert_eq!(critical_only.len(), 1);
        assert_eq!(critical_only[0].track_id, 2);
    }

    #[test]
    fn select_and_locate_track_updates_selection_and_notice() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.record_track_name_zh(18, 19, "主唱卷积混响");
        let _ = bridge.ingest_track_hotspot(18, &sample_hotspot(19, 8.8, 700.0, 256), 12.0);

        let located = bridge.select_and_locate_track(19);
        assert!(located.is_some());
        if let Some(info) = located {
            assert_eq!(info.row, 1);
            assert_eq!(info.col, 2);
            assert_eq!(info.track_name_zh, "主唱卷积混响");
            assert_eq!(bridge.selected_track_id(), Some(19));
            assert!(bridge.status_message_zh().contains("主唱卷积混响"));
        }
        assert!(bridge.select_and_locate_track(999).is_none());
    }

    #[test]
    fn freeze_recommendation_filtering_respects_thresholds_and_frozen_flag() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.ingest_track_hotspot(0, &sample_hotspot(1, 12.0, 900.0, 128), 10.0);
        let _ = bridge.ingest_track_hotspot(1, &sample_hotspot(2, 9.0, 700.0, 128), 8.0);
        let _ = bridge.ingest_track_hotspot(2, &sample_hotspot(3, 5.0, 400.0, 64), 6.0);
        let _ = bridge.ingest_track_hotspot(3, &sample_hotspot(4, 1.0, 50.0, 0), 2.0);
        let _ = bridge.set_track_frozen(1, true);

        let policy = FreezeRecommendationPolicy {
            min_cpu_share_pct: 4.0,
            min_freeze_priority_score: 50.0,
            max_recommendations: 1,
            preferred_scope: FreezeScopeMode::InstrumentOnly,
            exclude_frozen: true,
        };
        let recs = bridge.filter_freeze_recommendations(policy);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].track_id, 2);
        assert_eq!(recs[0].scope, FreezeScopeMode::InstrumentOnly);
        assert!(recs[0].estimated_saved_cpu_pct > 0.0);
        assert!(recs[0].reason_zh.contains("预计冻结后可释放"));
    }

    #[test]
    fn build_freeze_target_specs_enforces_control_room_bypass_guard() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.ingest_track_hotspot(0, &sample_hotspot(1, 10.0, 800.0, 256), 12.0);
        bridge.set_control_room_offline_bypass(false);

        let blocked = bridge.build_freeze_target_specs(FreezeRecommendationPolicy::default());
        assert!(matches!(
            blocked,
            Err(ProjectHealthHeatmapBridgeError::ControlRoomOfflineBypassRequired)
        ));

        bridge.set_control_room_offline_bypass(true);
        let allowed = bridge.build_freeze_target_specs(FreezeRecommendationPolicy::default());
        assert!(allowed.is_ok());
        if let Ok(specs) = allowed {
            assert_eq!(specs.len(), 1);
            assert_eq!(specs[0].track_id, TrackId::new(1));
            assert_eq!(specs[0].sample_rate_hz, 48_000);
            assert!(specs[0].control_room_offline_bypass);
        }
    }

    #[test]
    fn recovery_actions_map_across_shed_tiers_and_watermarks() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let policy = FreezeRecommendationPolicy::default();

        let nominal = bridge.map_recovery_actions(policy);
        assert_eq!(nominal.len(), 1);
        assert_eq!(nominal[0].kind, HealthRecoveryActionKind::NoActionNeeded);

        let mut snap = LoadShedderSnapshot {
            total_budget_us: 2_600.0,
            total_used_us: 2_550.0,
            xrun_risk_score: 0.96,
            active_tier: ShedTier::EmergencyAutoFreezeCandidate,
            active_track_count: 64,
            top_hotspots: [TrackCpuHotspot::EMPTY; 16],
        };
        snap.top_hotspots[0] = sample_hotspot(7, 15.0, 1300.0, 512);
        bridge.ingest_load_shedder_snapshot(&snap);
        bridge.set_stream_cache_watermark(260.0, 192.0, 256.0);
        bridge.set_doctor_badge(DoctorHealthBadge::NeedsRepair);

        let urgent = bridge.map_recovery_actions(policy);
        assert!(
            urgent
                .iter()
                .any(|a| a.kind == HealthRecoveryActionKind::RunProjectHealthRepair)
        );
        assert!(
            urgent
                .iter()
                .any(|a| a.kind == HealthRecoveryActionKind::EvictColdStreamBlocks)
        );
        assert!(
            urgent
                .iter()
                .any(|a| matches!(a.kind, HealthRecoveryActionKind::FreezeTopHotspots { .. }))
        );
        assert!(
            urgent
                .iter()
                .any(|a| a.kind == HealthRecoveryActionKind::BypassNonEssentialTails)
        );
        assert!(
            urgent
                .iter()
                .any(|a| a.kind == HealthRecoveryActionKind::SuspendNonAudibleAnalysis)
        );
    }

    #[test]
    fn view_action_mapping_and_recovery_execution_roundtrip() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.ingest_track_hotspot(0, &sample_hotspot(1, 11.0, 900.0, 128), 10.0);
        let _ = bridge.ingest_track_hotspot(1, &sample_hotspot(2, 9.5, 760.0, 128), 9.0);
        let _ = bridge.ingest_track_hotspot(2, &sample_hotspot(3, 8.0, 620.0, 64), 7.0);

        assert!(
            bridge
                .map_view_action_to_recovery(ProjectHealthHeatmapAction::SelectTrack(2))
                .is_none()
        );
        let freeze_one =
            bridge.map_view_action_to_recovery(ProjectHealthHeatmapAction::FreezeSelectedTrack);
        assert_eq!(
            freeze_one,
            Some(HealthRecoveryActionKind::FreezeSingleTrack { track_id: 2 })
        );

        let freeze_batch =
            bridge.map_view_action_to_recovery(ProjectHealthHeatmapAction::FreezeTopFiveHotspots);
        assert_eq!(
            freeze_batch,
            Some(HealthRecoveryActionKind::FreezeTopHotspots { count: 5 })
        );

        let applied = bridge.apply_recovery_action(
            HealthRecoveryActionKind::FreezeTopHotspots { count: 2 },
            FreezeRecommendationPolicy::default(),
        );
        assert_eq!(applied, Ok(2));
        assert_eq!(bridge.build_matrix_snapshot().frozen_track_count, 2);

        let unfrozen = bridge.apply_recovery_action(
            HealthRecoveryActionKind::UnfreezeAllTracks,
            FreezeRecommendationPolicy::default(),
        );
        assert_eq!(unfrozen, Ok(2));
        assert_eq!(bridge.build_matrix_snapshot().frozen_track_count, 0);
    }

    #[test]
    fn evict_cold_stream_blocks_reduces_watermark_pressure() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        bridge.set_stream_cache_watermark(258.0, 192.0, 256.0);
        assert_eq!(
            bridge.current_watermark_level(),
            WatermarkLevel::HardLimitReached
        );

        let result = bridge.apply_recovery_action(
            HealthRecoveryActionKind::EvictColdStreamBlocks,
            FreezeRecommendationPolicy::default(),
        );
        assert_eq!(result, Ok(1));
        assert_eq!(bridge.current_watermark_level(), WatermarkLevel::Normal);
        assert!(bridge.status_message_zh().contains("已驱逐流式缓存冷区块"));
    }

    #[test]
    fn sync_to_view_state_propagates_all_aggregates_and_tracks() {
        let mut bridge = ProjectHealthHeatmapBridge::default();
        let _ = bridge.ingest_track_hotspot(5, &sample_hotspot(6, 13.5, 1100.0, 480), 14.2);
        bridge.set_stream_cache_watermark(200.0, 192.0, 256.0);
        bridge.set_doctor_badge(DoctorHealthBadge::Advisory);
        let _ = bridge.select_and_locate_track(6);

        let mut view = ProjectHealthHeatmapState::showcase_128_tracks(DawThemeId::Dark);
        bridge.sync_to_view_state(&mut view);
        assert_eq!(view.tracks.len(), HEATMAP_MAX_TRACKS);
        assert_eq!(view.selected_track_id, Some(6));
        assert_eq!(view.doctor_badge, DoctorHealthBadge::Advisory);
        assert!((view.stream_cache_used_mb - 200.0).abs() < 0.01);
        assert!((view.total_pdc_ms - 10.0).abs() < 0.05);
        assert!((view.tracks[5].cpu_share_pct - 13.5).abs() < 0.01);
    }

    #[test]
    fn chinese_copy_catalog_and_labels_are_non_empty() {
        assert!(UI_COPY_CATALOG.len() >= 20);
        for item in UI_COPY_CATALOG {
            assert!(!item.trim().is_empty());
            assert!(item.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
        assert!(shed_tier_label_zh(ShedTier::EmergencyAutoFreezeCandidate).contains("紧急"));
        assert!(watermark_label_zh(WatermarkLevel::HardLimitReached).contains("紧张"));
        assert!(HotspotSeverity::High.label_zh().contains("预警"));
    }
}
