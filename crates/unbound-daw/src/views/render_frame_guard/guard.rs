use super::allocator::{CanvasAllocationPlan, CanvasBudgetAllocator, CanvasDemand};
use super::config::{FrameBudgetConfig, FrameBudgetConfigError};
use super::timing_ring::{FrameTimingRing, FrameTimingStats};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum DegradationTier {
    #[default]
    Full,
    TrimDecor,
    CoarseLod,
    InteractiveSafe,
}

impl DegradationTier {
    pub const fn degrade_one_step(self) -> Self {
        match self {
            Self::Full => Self::TrimDecor,
            Self::TrimDecor => Self::CoarseLod,
            Self::CoarseLod | Self::InteractiveSafe => Self::InteractiveSafe,
        }
    }

    pub const fn upgrade_one_step(self) -> Self {
        match self {
            Self::Full | Self::TrimDecor => Self::Full,
            Self::CoarseLod => Self::TrimDecor,
            Self::InteractiveSafe => Self::CoarseLod,
        }
    }

    pub const fn primitive_cap_for(self, soft_limit: u32) -> u32 {
        match self {
            Self::Full => soft_limit,
            Self::TrimDecor => (soft_limit.saturating_mul(85)) / 100,
            Self::CoarseLod => (soft_limit.saturating_mul(65)) / 100,
            Self::InteractiveSafe => (soft_limit.saturating_mul(45)) / 100,
        }
    }

    pub const fn scale_content_budget(self, raw_content_pool: u32) -> u32 {
        match self {
            Self::Full => raw_content_pool,
            Self::TrimDecor => (raw_content_pool.saturating_mul(90)) / 100,
            Self::CoarseLod => (raw_content_pool.saturating_mul(75)) / 100,
            Self::InteractiveSafe => (raw_content_pool.saturating_mul(55)) / 100,
        }
    }

    pub const fn allows_decorations(self) -> bool {
        matches!(self, Self::Full)
    }

    pub const fn allows_fine_details(self) -> bool {
        matches!(self, Self::Full | Self::TrimDecor)
    }

    pub const fn preserves_interactive_essentials(self) -> bool {
        true
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Full => "全画质",
            Self::TrimDecor => "精简装饰",
            Self::CoarseLod => "简化细节",
            Self::InteractiveSafe => "交互优先",
        }
    }

    pub const fn status_summary(self) -> &'static str {
        match self {
            Self::Full => "画面细节完整呈现，交互与视觉保持最佳平衡",
            Self::TrimDecor => "已自动隐藏次要装饰元素，确保操作流畅响应",
            Self::CoarseLod => "已自动合并密集波形与网格细节，优先保持高帧率",
            Self::InteractiveSafe => {
                "已进入交互优先保护模式，完整保留播放头、选区、拖拽预览与标尺主刻度"
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DegradationReason {
    #[default]
    None,
    PrimitiveOverflow,
    SustainedFrameOverrun,
    CombinedPressure,
    Recovered,
}

impl DegradationReason {
    pub const fn display_message(self) -> &'static str {
        match self {
            Self::None => "运行流畅",
            Self::PrimitiveOverflow => "画面元素数量超出安全上限，已自动精简显示",
            Self::SustainedFrameOverrun => "连续多帧渲染耗时偏高，已自动降低画面复杂度",
            Self::CombinedPressure => "画面元素与耗时同时超限，已切换至流畅保护模式",
            Self::Recovered => "渲染负载已持续回落，画面质量已自动恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameGuardDecision {
    pub previous_tier: DegradationTier,
    pub current_tier: DegradationTier,
    pub tier_changed: bool,
    pub reason: DegradationReason,
    pub effective_primitive_budget: u32,
    pub consecutive_overrun_frames: u32,
    pub consecutive_recovery_frames: u32,
    pub preserves_playhead: bool,
    pub preserves_selection_box: bool,
    pub preserves_drag_preview: bool,
    pub preserves_ruler_major_ticks: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameBudgetGuard {
    config: FrameBudgetConfig,
    ring: FrameTimingRing,
    allocator: CanvasBudgetAllocator,
    tier: DegradationTier,
    consecutive_overrun_frames: u32,
    consecutive_recovery_frames: u32,
    last_reason: DegradationReason,
}

impl Default for FrameBudgetGuard {
    fn default() -> Self {
        Self::for_60fps()
    }
}

impl FrameBudgetGuard {
    pub fn for_60fps() -> Self {
        Self {
            config: FrameBudgetConfig::for_60fps(),
            ring: FrameTimingRing::new(),
            allocator: CanvasBudgetAllocator::new(),
            tier: DegradationTier::Full,
            consecutive_overrun_frames: 0,
            consecutive_recovery_frames: 0,
            last_reason: DegradationReason::None,
        }
    }

    pub fn for_120fps() -> Self {
        Self {
            config: FrameBudgetConfig::for_120fps(),
            ring: FrameTimingRing::new(),
            allocator: CanvasBudgetAllocator::new(),
            tier: DegradationTier::Full,
            consecutive_overrun_frames: 0,
            consecutive_recovery_frames: 0,
            last_reason: DegradationReason::None,
        }
    }

    pub fn new(config: FrameBudgetConfig) -> Result<Self, FrameBudgetConfigError> {
        Self::with_allocator(config, CanvasBudgetAllocator::new())
    }

    pub fn with_allocator(
        config: FrameBudgetConfig,
        allocator: CanvasBudgetAllocator,
    ) -> Result<Self, FrameBudgetConfigError> {
        config.validate()?;
        Ok(Self {
            config,
            ring: FrameTimingRing::new(),
            allocator,
            tier: DegradationTier::Full,
            consecutive_overrun_frames: 0,
            consecutive_recovery_frames: 0,
            last_reason: DegradationReason::None,
        })
    }

    pub const fn config(&self) -> &FrameBudgetConfig {
        &self.config
    }

    pub const fn tier(&self) -> DegradationTier {
        self.tier
    }

    pub const fn last_reason(&self) -> DegradationReason {
        self.last_reason
    }

    pub const fn timing_ring(&self) -> &FrameTimingRing {
        &self.ring
    }

    pub fn timing_stats(&self) -> FrameTimingStats {
        self.ring.stats()
    }

    pub const fn allocator(&self) -> &CanvasBudgetAllocator {
        &self.allocator
    }

    pub const fn consecutive_overrun_frames(&self) -> u32 {
        self.consecutive_overrun_frames
    }

    pub const fn consecutive_recovery_frames(&self) -> u32 {
        self.consecutive_recovery_frames
    }

    pub const fn effective_primitive_budget(&self) -> u32 {
        self.tier
            .primitive_cap_for(self.config.soft_primitive_limit)
    }

    pub fn record_frame(&mut self, frame_time_ms: f32, primitive_count: u32) -> FrameGuardDecision {
        self.ring.record_frame(frame_time_ms, primitive_count);

        let sanitized_ms = if frame_time_ms.is_finite() && frame_time_ms >= 0.0 {
            frame_time_ms
        } else {
            0.0
        };

        let previous_tier = self.tier;
        let primitive_overflow = primitive_count > self.config.soft_primitive_limit;
        let time_overrun = sanitized_ms > self.config.frame_budget_ms();

        if time_overrun {
            self.consecutive_overrun_frames = self.consecutive_overrun_frames.saturating_add(1);
        } else {
            self.consecutive_overrun_frames = 0;
        }

        let sustained_overrun =
            self.consecutive_overrun_frames >= self.config.degrade_trigger_frames;

        let mut reason = DegradationReason::None;

        if primitive_overflow || sustained_overrun {
            self.consecutive_recovery_frames = 0;
            self.tier = self.tier.degrade_one_step();
            if sustained_overrun {
                self.consecutive_overrun_frames = 0;
            }
            reason = match (primitive_overflow, sustained_overrun) {
                (true, true) => DegradationReason::CombinedPressure,
                (true, false) => DegradationReason::PrimitiveOverflow,
                (false, true) => DegradationReason::SustainedFrameOverrun,
                (false, false) => DegradationReason::None,
            };
            self.last_reason = reason;
        } else if self.tier != DegradationTier::Full {
            let below_time_threshold = sanitized_ms <= self.config.recovery_threshold_ms();
            let below_primitive_threshold =
                primitive_count <= self.config.recovery_primitive_threshold();
            if below_time_threshold && below_primitive_threshold {
                self.consecutive_recovery_frames =
                    self.consecutive_recovery_frames.saturating_add(1);
                if self.consecutive_recovery_frames >= self.config.recovery_hysteresis_frames {
                    self.tier = self.tier.upgrade_one_step();
                    self.consecutive_recovery_frames = 0;
                    reason = DegradationReason::Recovered;
                    self.last_reason = reason;
                }
            } else {
                self.consecutive_recovery_frames = 0;
            }
        } else {
            self.consecutive_recovery_frames = 0;
            self.last_reason = DegradationReason::None;
        }

        FrameGuardDecision {
            previous_tier,
            current_tier: self.tier,
            tier_changed: self.tier != previous_tier,
            reason,
            effective_primitive_budget: self.effective_primitive_budget(),
            consecutive_overrun_frames: self.consecutive_overrun_frames,
            consecutive_recovery_frames: self.consecutive_recovery_frames,
            preserves_playhead: self.tier.preserves_interactive_essentials(),
            preserves_selection_box: self.tier.preserves_interactive_essentials(),
            preserves_drag_preview: self.tier.preserves_interactive_essentials(),
            preserves_ruler_major_ticks: self.tier.preserves_interactive_essentials(),
        }
    }

    pub fn allocate_canvases(&self, demands: &[CanvasDemand]) -> CanvasAllocationPlan {
        self.allocator
            .allocate(self.effective_primitive_budget(), self.tier, demands)
    }

    pub fn reset(&mut self) {
        self.ring.reset();
        self.tier = DegradationTier::Full;
        self.consecutive_overrun_frames = 0;
        self.consecutive_recovery_frames = 0;
        self.last_reason = DegradationReason::None;
    }
}
