pub mod allocator;
pub mod config;
pub mod guard;
pub mod timing_ring;

#[cfg(test)]
mod tests;

pub use allocator::{
    CanvasAllocation, CanvasAllocationPlan, CanvasBudgetAllocator, CanvasDemand, CanvasRole,
    ProtectedElement, ProtectedQuota,
};
pub use config::{
    DEFAULT_DEGRADE_TRIGGER_FRAMES, DEFAULT_HARD_PRIMITIVE_LIMIT, DEFAULT_RECOVERY_BUDGET_RATIO,
    DEFAULT_RECOVERY_HYSTERESIS_FRAMES, DEFAULT_SOFT_PRIMITIVE_LIMIT, FRAME_BUDGET_60FPS_MS,
    FRAME_BUDGET_120FPS_MS, FrameBudgetConfig, FrameBudgetConfigError, TargetFrameRate,
};
pub use guard::{DegradationReason, DegradationTier, FrameBudgetGuard, FrameGuardDecision};
pub use timing_ring::{FRAME_TIMING_RING_CAPACITY, FrameSample, FrameTimingRing, FrameTimingStats};

pub const UI_COPY_CATALOG: &[&str] = &[
    "全画质",
    "精简装饰",
    "简化细节",
    "交互优先",
    "画面细节完整呈现，交互与视觉保持最佳平衡",
    "已自动隐藏次要装饰元素，确保操作流畅响应",
    "已自动合并密集波形与网格细节，优先保持高帧率",
    "已进入交互优先保护模式，完整保留播放头、选区、拖拽预览与标尺主刻度",
    "运行流畅",
    "画面元素数量超出安全上限，已自动精简显示",
    "连续多帧渲染耗时偏高，已自动降低画面复杂度",
    "画面元素与耗时同时超限，已切换至流畅保护模式",
    "渲染负载已持续回落，画面质量已自动恢复",
    "时间轴",
    "钢琴卷帘",
    "频谱仪",
    "电平表",
    "缩略图",
    "播放头",
    "选区框",
    "拖拽预览",
    "标尺主刻度",
    "标准流畅（每秒 60 帧）",
    "高刷顺滑（每秒 120 帧）",
];
