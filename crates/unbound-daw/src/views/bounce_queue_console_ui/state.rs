use unbound_daw_core::disk_stream_cache::WatermarkLevel;
use unbound_daw_core::offline_bounce_queue::{
    BounceJobPriority, BounceJobStatus, MAX_RT_OFFLINE_ABS_DIFF, ProjectLoadStage,
};

use crate::views::studio_theme::ssot::DawThemeId;

pub const BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES: usize = 950;

pub const UI_COPY_CATALOG: &[&str] = &[
    "后台离线并轨队列与百轨极速加载诊断",
    "工程骨架与轨道",
    "视口波形金字塔",
    "后台流式预读",
    "已进入可交互就绪",
    "内存水位正常",
    "软水位预警：降低并发度",
    "高水位节流：暂停低优并轨",
    "紧急冻结",
    "分轨并轨",
    "批量混音",
    "排队中",
    "并轨中",
    "已完成",
    "失败待重试",
    "已取消",
    "控制室旁路安全已校验",
    "实时与离线一致性通过",
    "取消",
    "重试",
    "当前暂无后台并轨作业",
];

#[must_use]
pub const fn priority_label_zh(priority: BounceJobPriority) -> &'static str {
    match priority {
        BounceJobPriority::FreezeUrgent => "紧急冻结",
        BounceJobPriority::StemBounce => "分轨并轨",
        BounceJobPriority::MixdownBatch => "批量混音",
    }
}

#[must_use]
pub const fn status_label_zh(status: BounceJobStatus) -> &'static str {
    match status {
        BounceJobStatus::Queued => "排队中",
        BounceJobStatus::Running => "并轨中",
        BounceJobStatus::Completed => "已完成",
        BounceJobStatus::Failed => "失败待重试",
        BounceJobStatus::Cancelled => "已取消",
    }
}

#[must_use]
pub const fn watermark_label_zh(watermark: WatermarkLevel) -> &'static str {
    match watermark {
        WatermarkLevel::Normal => "内存水位正常",
        WatermarkLevel::SoftExceeded => "软水位预警：降低并发度",
        WatermarkLevel::HardLimitReached => "高水位节流：暂停低优并轨",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceQueueRowItem {
    pub job_id: u64,
    pub title_zh: String,
    pub priority: BounceJobPriority,
    pub status: BounceJobStatus,
    pub progress_ratio: f32,
    pub control_room_bypass_verified: bool,
    pub rt_offline_max_abs_diff: Option<f32>,
    pub retry_count: u16,
    pub failure_reason_zh: Option<String>,
}

impl BounceQueueRowItem {
    #[must_use]
    pub fn parity_passed(&self) -> bool {
        self.rt_offline_max_abs_diff
            .is_some_and(|diff| diff.is_finite() && (0.0..=MAX_RT_OFFLINE_ABS_DIFF).contains(&diff))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BounceQueueConsoleAction {
    SelectJob(u64),
    CancelJob(u64),
    RetryJob(u64),
    SetWatermark(WatermarkLevel),
    AdvanceLoadStage,
    ClearCompleted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceQueueConsoleState {
    pub theme_id: DawThemeId,
    pub load_stage: ProjectLoadStage,
    pub total_tracks: u16,
    pub l0_elapsed_ms: u32,
    pub l1_elapsed_ms: u32,
    pub l2_elapsed_ms: u32,
    pub watermark: WatermarkLevel,
    pub stream_cache_used_mb: f32,
    pub stream_cache_hard_mb: f32,
    pub jobs: Vec<BounceQueueRowItem>,
    pub selected_job_id: Option<u64>,
}

impl BounceQueueConsoleState {
    #[must_use]
    pub fn empty(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            load_stage: ProjectLoadStage::ReadyInteractive,
            total_tracks: 128,
            l0_elapsed_ms: 82,
            l1_elapsed_ms: 176,
            l2_elapsed_ms: 410,
            watermark: WatermarkLevel::Normal,
            stream_cache_used_mb: 92.0,
            stream_cache_hard_mb: 256.0,
            jobs: Vec::new(),
            selected_job_id: None,
        }
    }

    #[must_use]
    pub fn showcase_active_queue(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            load_stage: ProjectLoadStage::L2BackgroundStreamPrefetch,
            total_tracks: 128,
            l0_elapsed_ms: 94,
            l1_elapsed_ms: 198,
            l2_elapsed_ms: 340,
            watermark: WatermarkLevel::SoftExceeded,
            stream_cache_used_mb: 204.0,
            stream_cache_hard_mb: 256.0,
            jobs: vec![
                BounceQueueRowItem {
                    job_id: 101,
                    title_zh: "第 001 轨 · 物理建模弦乐群全链冻结".to_string(),
                    priority: BounceJobPriority::FreezeUrgent,
                    status: BounceJobStatus::Completed,
                    progress_ratio: 1.0,
                    control_room_bypass_verified: true,
                    rt_offline_max_abs_diff: Some(1.8e-7),
                    retry_count: 0,
                    failure_reason_zh: None,
                },
                BounceQueueRowItem {
                    job_id: 102,
                    title_zh: "第 002 轨 · 卷积大厅混响总线冻结".to_string(),
                    priority: BounceJobPriority::FreezeUrgent,
                    status: BounceJobStatus::Running,
                    progress_ratio: 0.68,
                    control_room_bypass_verified: true,
                    rt_offline_max_abs_diff: None,
                    retry_count: 0,
                    failure_reason_zh: None,
                },
                BounceQueueRowItem {
                    job_id: 103,
                    title_zh: "第 005 轨 · 主唱和声八声部分轨并轨".to_string(),
                    priority: BounceJobPriority::StemBounce,
                    status: BounceJobStatus::Queued,
                    progress_ratio: 0.0,
                    control_room_bypass_verified: true,
                    rt_offline_max_abs_diff: None,
                    retry_count: 0,
                    failure_reason_zh: None,
                },
                BounceQueueRowItem {
                    job_id: 104,
                    title_zh: "第 012 轨 · 鼓组总轨离线母带渲染".to_string(),
                    priority: BounceJobPriority::MixdownBatch,
                    status: BounceJobStatus::Failed,
                    progress_ratio: 0.42,
                    control_room_bypass_verified: true,
                    rt_offline_max_abs_diff: None,
                    retry_count: 1,
                    failure_reason_zh: Some("临时磁盘吞吐抖动，可一键重试".to_string()),
                },
            ],
            selected_job_id: Some(102),
        }
    }

    pub fn apply_action(&mut self, action: BounceQueueConsoleAction) -> bool {
        match action {
            BounceQueueConsoleAction::SelectJob(job_id) => {
                if self.jobs.iter().any(|j| j.job_id == job_id) {
                    self.selected_job_id = Some(job_id);
                    return true;
                }
                false
            }
            BounceQueueConsoleAction::CancelJob(job_id) => {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id)
                    && matches!(
                        job.status,
                        BounceJobStatus::Queued | BounceJobStatus::Running
                    )
                {
                    job.status = BounceJobStatus::Cancelled;
                    return true;
                }
                false
            }
            BounceQueueConsoleAction::RetryJob(job_id) => {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.job_id == job_id)
                    && matches!(
                        job.status,
                        BounceJobStatus::Failed | BounceJobStatus::Cancelled
                    )
                {
                    job.status = BounceJobStatus::Queued;
                    job.progress_ratio = 0.0;
                    job.retry_count = job.retry_count.saturating_add(1);
                    job.failure_reason_zh = None;
                    return true;
                }
                false
            }
            BounceQueueConsoleAction::SetWatermark(level) => {
                if self.watermark != level {
                    self.watermark = level;
                    return true;
                }
                false
            }
            BounceQueueConsoleAction::AdvanceLoadStage => {
                let next = match self.load_stage {
                    ProjectLoadStage::L0SkeletonMetadata => {
                        ProjectLoadStage::L1ViewportPeakPyramids
                    }
                    ProjectLoadStage::L1ViewportPeakPyramids => {
                        ProjectLoadStage::L2BackgroundStreamPrefetch
                    }
                    ProjectLoadStage::L2BackgroundStreamPrefetch
                    | ProjectLoadStage::ReadyInteractive => ProjectLoadStage::ReadyInteractive,
                };
                if next != self.load_stage {
                    self.load_stage = next;
                    return true;
                }
                false
            }
            BounceQueueConsoleAction::ClearCompleted => {
                let before = self.jobs.len();
                self.jobs.retain(|j| j.status != BounceJobStatus::Completed);
                self.jobs.len() != before
            }
        }
    }
}
