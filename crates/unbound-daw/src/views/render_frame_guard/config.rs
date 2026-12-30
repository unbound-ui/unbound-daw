use std::fmt;

pub const FRAME_BUDGET_60FPS_MS: f32 = 16.67;
pub const FRAME_BUDGET_120FPS_MS: f32 = 8.33;
pub const DEFAULT_SOFT_PRIMITIVE_LIMIT: u32 = 2400;
pub const DEFAULT_HARD_PRIMITIVE_LIMIT: u32 = 3200;
pub const DEFAULT_DEGRADE_TRIGGER_FRAMES: u32 = 3;
pub const DEFAULT_RECOVERY_HYSTERESIS_FRAMES: u32 = 30;
pub const DEFAULT_RECOVERY_BUDGET_RATIO: f32 = 0.70;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TargetFrameRate {
    #[default]
    Fps60,
    Fps120,
}

impl TargetFrameRate {
    pub const fn target_fps(self) -> f32 {
        match self {
            Self::Fps60 => 60.0,
            Self::Fps120 => 120.0,
        }
    }

    pub const fn budget_ms(self) -> f32 {
        match self {
            Self::Fps60 => FRAME_BUDGET_60FPS_MS,
            Self::Fps120 => FRAME_BUDGET_120FPS_MS,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Fps60 => "标准流畅（每秒 60 帧）",
            Self::Fps120 => "高刷顺滑（每秒 120 帧）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameBudgetConfigError {
    ZeroSoftPrimitiveLimit,
    HardLimitBelowSoftLimit,
    ZeroDegradeTriggerFrames,
    ZeroRecoveryHysteresisFrames,
    InvalidRecoveryBudgetRatio,
}

impl fmt::Display for FrameBudgetConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSoftPrimitiveLimit => f.write_str("软图元上限必须大于零"),
            Self::HardLimitBelowSoftLimit => f.write_str("硬图元上限不得低于软图元上限"),
            Self::ZeroDegradeTriggerFrames => f.write_str("连续超限触发帧数必须大于零"),
            Self::ZeroRecoveryHysteresisFrames => f.write_str("恢复滞回帧数必须大于零"),
            Self::InvalidRecoveryBudgetRatio => f.write_str("恢复阈值比例必须位于有效区间内"),
        }
    }
}

impl std::error::Error for FrameBudgetConfigError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameBudgetConfig {
    pub target_frame_rate: TargetFrameRate,
    pub soft_primitive_limit: u32,
    pub hard_primitive_limit: u32,
    pub degrade_trigger_frames: u32,
    pub recovery_hysteresis_frames: u32,
    pub recovery_budget_ratio: f32,
}

impl Default for FrameBudgetConfig {
    fn default() -> Self {
        Self::for_60fps()
    }
}

impl FrameBudgetConfig {
    pub const fn for_60fps() -> Self {
        Self {
            target_frame_rate: TargetFrameRate::Fps60,
            soft_primitive_limit: DEFAULT_SOFT_PRIMITIVE_LIMIT,
            hard_primitive_limit: DEFAULT_HARD_PRIMITIVE_LIMIT,
            degrade_trigger_frames: DEFAULT_DEGRADE_TRIGGER_FRAMES,
            recovery_hysteresis_frames: DEFAULT_RECOVERY_HYSTERESIS_FRAMES,
            recovery_budget_ratio: DEFAULT_RECOVERY_BUDGET_RATIO,
        }
    }

    pub const fn for_120fps() -> Self {
        Self {
            target_frame_rate: TargetFrameRate::Fps120,
            soft_primitive_limit: DEFAULT_SOFT_PRIMITIVE_LIMIT,
            hard_primitive_limit: DEFAULT_HARD_PRIMITIVE_LIMIT,
            degrade_trigger_frames: DEFAULT_DEGRADE_TRIGGER_FRAMES,
            recovery_hysteresis_frames: DEFAULT_RECOVERY_HYSTERESIS_FRAMES,
            recovery_budget_ratio: DEFAULT_RECOVERY_BUDGET_RATIO,
        }
    }

    pub fn new(
        target_frame_rate: TargetFrameRate,
        soft_primitive_limit: u32,
        hard_primitive_limit: u32,
        degrade_trigger_frames: u32,
        recovery_hysteresis_frames: u32,
        recovery_budget_ratio: f32,
    ) -> Result<Self, FrameBudgetConfigError> {
        let cfg = Self {
            target_frame_rate,
            soft_primitive_limit,
            hard_primitive_limit,
            degrade_trigger_frames,
            recovery_hysteresis_frames,
            recovery_budget_ratio,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), FrameBudgetConfigError> {
        if self.soft_primitive_limit == 0 {
            return Err(FrameBudgetConfigError::ZeroSoftPrimitiveLimit);
        }
        if self.hard_primitive_limit < self.soft_primitive_limit {
            return Err(FrameBudgetConfigError::HardLimitBelowSoftLimit);
        }
        if self.degrade_trigger_frames == 0 {
            return Err(FrameBudgetConfigError::ZeroDegradeTriggerFrames);
        }
        if self.recovery_hysteresis_frames == 0 {
            return Err(FrameBudgetConfigError::ZeroRecoveryHysteresisFrames);
        }
        if !self.recovery_budget_ratio.is_finite()
            || self.recovery_budget_ratio <= 0.0
            || self.recovery_budget_ratio >= 1.0
        {
            return Err(FrameBudgetConfigError::InvalidRecoveryBudgetRatio);
        }
        Ok(())
    }

    pub const fn frame_budget_ms(&self) -> f32 {
        self.target_frame_rate.budget_ms()
    }

    pub fn recovery_threshold_ms(&self) -> f32 {
        self.frame_budget_ms() * self.recovery_budget_ratio
    }

    pub fn recovery_primitive_threshold(&self) -> u32 {
        let scaled = (self.soft_primitive_limit as f32) * self.recovery_budget_ratio;
        if scaled.is_finite() && scaled >= 0.0 {
            scaled.floor() as u32
        } else {
            0
        }
    }
}
