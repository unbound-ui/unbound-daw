use std::cmp::Ordering;

use unbound_daw_dsp::realtime_load_shedder::ShedTier;

use crate::views::studio_theme::ssot::DawThemeId;

pub const PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES: usize = 1050;

pub const UI_COPY_CATALOG: &[&str] = &[
    "工程健康诊断与百轨热点热力图",
    "总负载",
    "流式缓存水位",
    "总延迟补偿",
    "降载护栏等级",
    "运行正常",
    "建议冻结热点轨",
    "暂停非听觉分析",
    "旁路非关键尾音",
    "紧急保护模式",
    "工程健康正常",
    "建议优化检查",
    "发现待修复项",
    "按处理器热点",
    "按内存占用",
    "按延迟补偿",
    "按轨道序号",
    "冻结选中轨道",
    "一键冻结前五热点",
    "全部无损解冻",
    "低负载",
    "中等负载",
    "高负载预警",
    "已冻结省算力",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeatmapLayoutMode {
    SingleColumnTabbed,
    SplitDualColumn,
    ExpandedWideThreeColumn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeatmapSortMode {
    CpuHotspot,
    MemoryUsage,
    PdcLatency,
    TrackOrder,
}

impl HeatmapSortMode {
    pub const ALL: [Self; 4] = [
        Self::CpuHotspot,
        Self::MemoryUsage,
        Self::PdcLatency,
        Self::TrackOrder,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::CpuHotspot => "按处理器热点",
            Self::MemoryUsage => "按内存占用",
            Self::PdcLatency => "按延迟补偿",
            Self::TrackOrder => "按轨道序号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoctorHealthBadge {
    Healthy,
    Advisory,
    NeedsRepair,
}

impl DoctorHealthBadge {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "工程健康正常",
            Self::Advisory => "建议优化检查",
            Self::NeedsRepair => "发现待修复项",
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

#[derive(Debug, Clone, PartialEq)]
pub struct HeatmapTrackCell {
    pub track_id: u64,
    pub track_name_zh: String,
    pub cpu_share_pct: f32,
    pub memory_mb: f32,
    pub pdc_samples: u32,
    pub frozen: bool,
    pub freeze_priority_score: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectHealthHeatmapAction {
    SelectTrack(u64),
    SetSortMode(HeatmapSortMode),
    FreezeSelectedTrack,
    FreezeTopFiveHotspots,
    UnfreezeAllTracks,
    SetLayoutMode(HeatmapLayoutMode),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectHealthHeatmapState {
    pub theme_id: DawThemeId,
    pub layout_mode: HeatmapLayoutMode,
    pub sort_mode: HeatmapSortMode,
    pub total_cpu_pct: f32,
    pub stream_cache_used_mb: f32,
    pub stream_cache_hard_mb: f32,
    pub total_pdc_ms: f32,
    pub shed_tier: ShedTier,
    pub doctor_badge: DoctorHealthBadge,
    pub tracks: Vec<HeatmapTrackCell>,
    pub selected_track_id: Option<u64>,
    pub status_message_zh: String,
}

impl ProjectHealthHeatmapState {
    #[must_use]
    pub fn showcase_128_tracks(theme_id: DawThemeId) -> Self {
        let mut tracks = Vec::with_capacity(128);
        for idx in 1..=128u64 {
            let frozen = idx % 11 == 0;
            let base_cpu = if frozen {
                0.15
            } else if idx <= 8 {
                4.2 - (idx as f32) * 0.25
            } else if idx <= 32 {
                1.0 + ((idx % 5) as f32) * 0.15
            } else {
                0.12 + ((idx % 7) as f32) * 0.04
            };
            let mem = 1.2 + ((idx % 13) as f32) * 0.45;
            let pdc = if frozen { 0 } else { ((idx % 16) as u32) * 32 };
            let score = if frozen {
                0.0
            } else {
                base_cpu * 14.0 + mem * 1.5 + (pdc as f32) * 0.02
            };
            tracks.push(HeatmapTrackCell {
                track_id: idx,
                track_name_zh: format!("第 {idx:03} 轨"),
                cpu_share_pct: base_cpu,
                memory_mb: mem,
                pdc_samples: pdc,
                frozen,
                freeze_priority_score: score,
            });
        }
        let mut state = Self {
            theme_id,
            layout_mode: HeatmapLayoutMode::SplitDualColumn,
            sort_mode: HeatmapSortMode::CpuHotspot,
            total_cpu_pct: 74.2,
            stream_cache_used_mb: 168.5,
            stream_cache_hard_mb: 256.0,
            total_pdc_ms: 14.6,
            shed_tier: ShedTier::AdvisoryFreeze,
            doctor_badge: DoctorHealthBadge::Healthy,
            tracks,
            selected_track_id: Some(1),
            status_message_zh: "点击任意轨道查看热点明细，支持一键冻结热点轨释放算力".to_string(),
        };
        state.recompute_aggregates();
        state
    }

    #[must_use]
    pub fn sorted_tracks(&self) -> Vec<&HeatmapTrackCell> {
        let mut list: Vec<&HeatmapTrackCell> = self.tracks.iter().collect();
        match self.sort_mode {
            HeatmapSortMode::CpuHotspot => {
                list.sort_by(|a, b| {
                    b.cpu_share_pct
                        .total_cmp(&a.cpu_share_pct)
                        .then_with(|| a.track_id.cmp(&b.track_id))
                });
            }
            HeatmapSortMode::MemoryUsage => {
                list.sort_by(|a, b| {
                    b.memory_mb
                        .total_cmp(&a.memory_mb)
                        .then_with(|| a.track_id.cmp(&b.track_id))
                });
            }
            HeatmapSortMode::PdcLatency => {
                list.sort_by(|a, b| {
                    b.pdc_samples
                        .cmp(&a.pdc_samples)
                        .then_with(|| a.track_id.cmp(&b.track_id))
                });
            }
            HeatmapSortMode::TrackOrder => {
                list.sort_by_key(|cell| cell.track_id);
            }
        }
        list
    }

    #[must_use]
    pub fn selected_cell(&self) -> Option<&HeatmapTrackCell> {
        let target = self.selected_track_id?;
        self.tracks.iter().find(|cell| cell.track_id == target)
    }

    pub fn apply_action(&mut self, action: ProjectHealthHeatmapAction) -> bool {
        match action {
            ProjectHealthHeatmapAction::SelectTrack(track_id) => {
                if self.tracks.iter().any(|t| t.track_id == track_id) {
                    self.selected_track_id = Some(track_id);
                    return true;
                }
                false
            }
            ProjectHealthHeatmapAction::SetSortMode(mode) => {
                if self.sort_mode != mode {
                    self.sort_mode = mode;
                    self.status_message_zh = format!("已切换排序方式：{}", mode.label_zh());
                    return true;
                }
                false
            }
            ProjectHealthHeatmapAction::FreezeSelectedTrack => {
                let Some(target) = self.selected_track_id else {
                    return false;
                };
                if let Some(cell) = self.tracks.iter_mut().find(|t| t.track_id == target)
                    && !cell.frozen
                {
                    cell.frozen = true;
                    cell.cpu_share_pct = 0.2;
                    cell.pdc_samples = 0;
                    cell.freeze_priority_score = 0.0;
                    self.status_message_zh = format!("已提交冻结：{}", cell.track_name_zh);
                    self.recompute_aggregates();
                    return true;
                }
                false
            }
            ProjectHealthHeatmapAction::FreezeTopFiveHotspots => {
                let mut indices: Vec<usize> = self
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| !c.frozen)
                    .map(|(i, _)| i)
                    .collect();
                indices.sort_by(|&a, &b| {
                    self.tracks[b]
                        .freeze_priority_score
                        .total_cmp(&self.tracks[a].freeze_priority_score)
                        .then_with(|| self.tracks[a].track_id.cmp(&self.tracks[b].track_id))
                });
                let mut frozen_now = 0usize;
                for idx in indices.into_iter().take(5) {
                    let cell = &mut self.tracks[idx];
                    cell.frozen = true;
                    cell.cpu_share_pct = 0.2;
                    cell.pdc_samples = 0;
                    cell.freeze_priority_score = 0.0;
                    frozen_now += 1;
                }
                if frozen_now > 0 {
                    self.status_message_zh = format!("已一键冻结前 {frozen_now} 条热点轨");
                    self.recompute_aggregates();
                    return true;
                }
                false
            }
            ProjectHealthHeatmapAction::UnfreezeAllTracks => {
                let mut restored = 0usize;
                for cell in &mut self.tracks {
                    if cell.frozen {
                        cell.frozen = false;
                        cell.cpu_share_pct = 1.6;
                        cell.pdc_samples = 64;
                        cell.freeze_priority_score = 24.0;
                        restored += 1;
                    }
                }
                if restored > 0 {
                    self.status_message_zh = format!("已无损解冻 {restored} 条轨道");
                    self.recompute_aggregates();
                    return true;
                }
                false
            }
            ProjectHealthHeatmapAction::SetLayoutMode(mode) => {
                if self.layout_mode != mode {
                    self.layout_mode = mode;
                    return true;
                }
                false
            }
        }
    }

    pub fn recompute_aggregates(&mut self) {
        let mut cpu_sum = 0.0_f32;
        let mut max_pdc = 0u32;
        for cell in &self.tracks {
            cpu_sum += cell.cpu_share_pct.max(0.0);
            if cell.pdc_samples > max_pdc {
                max_pdc = cell.pdc_samples;
            }
        }
        self.total_cpu_pct = cpu_sum.min(100.0);
        self.total_pdc_ms = (max_pdc as f32) / 48.0;
        self.shed_tier = match self.total_cpu_pct.total_cmp(&95.0) {
            Ordering::Greater | Ordering::Equal => ShedTier::EmergencyAutoFreezeCandidate,
            Ordering::Less => {
                if self.total_cpu_pct >= 85.0 {
                    ShedTier::BypassNonEssentialTails
                } else if self.total_cpu_pct >= 75.0 {
                    ShedTier::SuspendNonAudibleAnalysis
                } else if self.total_cpu_pct >= 60.0 {
                    ShedTier::AdvisoryFreeze
                } else {
                    ShedTier::Nominal
                }
            }
        };
    }
}
