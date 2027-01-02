use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const BASE_SCALE_BPS: u32 = 10_000;
const MIN_ALLOWED_SCALE_BPS: u32 = 5_000;
const MAX_ALLOWED_SCALE_BPS: u32 = 40_000;
const MIN_REFRESH_MILLIHZ: u32 = 10_000;
const MAX_REFRESH_MILLIHZ: u32 = 500_000;
const MIN_ALLOWED_FPS: u32 = 1;
const MAX_ALLOWED_FPS: u32 = 240;
const MICROS_PER_SECOND: u64 = 1_000_000;
const MILLIS_PER_SECOND: u64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiScaleThrottleError {
    InvalidLogicalSize {
        width: u32,
        height: u32,
    },
    InvalidScaleFactor {
        scale_bps: u32,
    },
    ScaleFactorOutOfRange {
        scale_bps: u32,
        min_bps: u32,
        max_bps: u32,
    },
    InvalidDisplayRefreshRate {
        millihz: u32,
    },
    InvalidFrameBudget {
        target_fps: u32,
    },
    InvalidDprStep {
        step_bps: u32,
    },
    InvalidHysteresisWindow {
        frames: u32,
    },
    InvalidBackpressureThreshold {
        dropped_frames: u32,
    },
    InvalidMinMaxSizeOrder {
        min_width: u32,
        max_width: u32,
        min_height: u32,
        max_height: u32,
    },
    InvalidThermalBudget {
        budget_us: u64,
    },
    InvalidScaleRange {
        min_bps: u32,
        max_bps: u32,
    },
    DisplayNotRegistered {
        display_id: u32,
    },
    DuplicateDisplay {
        display_id: u32,
    },
    PluginNotRegistered {
        plugin_id: String,
    },
    DuplicatePlugin {
        plugin_id: String,
    },
    InvalidPluginId,
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
}

impl fmt::Display for GuiScaleThrottleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLogicalSize { width, height } => {
                write!(f, "无效的逻辑窗口尺寸：{width}x{height}，宽高必须大于 0")
            }
            Self::InvalidScaleFactor { scale_bps } => {
                write!(f, "无效的缩放比例基点值：{scale_bps}，必须大于 0")
            }
            Self::ScaleFactorOutOfRange {
                scale_bps,
                min_bps,
                max_bps,
            } => write!(
                f,
                "缩放比例 {scale_bps}bps 超出允许范围 [{min_bps}, {max_bps}]"
            ),
            Self::InvalidDisplayRefreshRate { millihz } => {
                write!(
                    f,
                    "无效的显示器刷新率：{millihz}mHz，必须在 [{MIN_REFRESH_MILLIHZ}, {MAX_REFRESH_MILLIHZ}] 范围内"
                )
            }
            Self::InvalidFrameBudget { target_fps } => {
                write!(
                    f,
                    "无效的目标帧率：{target_fps}fps，必须在 [{MIN_ALLOWED_FPS}, {MAX_ALLOWED_FPS}] 范围内"
                )
            }
            Self::InvalidDprStep { step_bps } => {
                write!(f, "无效的缩放步进基点值：{step_bps}，必须大于 0")
            }
            Self::InvalidHysteresisWindow { frames } => {
                write!(f, "无效的迟滞切换帧窗口：{frames}，必须大于 0")
            }
            Self::InvalidBackpressureThreshold { dropped_frames } => {
                write!(f, "无效的背压丢帧阈值：{dropped_frames}，必须大于 0")
            }
            Self::InvalidMinMaxSizeOrder {
                min_width,
                max_width,
                min_height,
                max_height,
            } => write!(
                f,
                "窗口最小尺寸 {min_width}x{min_height} 不得大于最大尺寸 {max_width}x{max_height}"
            ),
            Self::InvalidThermalBudget { budget_us } => {
                write!(f, "无效的渲染时间预算：{budget_us}us，必须大于 0")
            }
            Self::InvalidScaleRange { min_bps, max_bps } => {
                write!(f, "无效的缩放比例范围：[{min_bps}, {max_bps}]")
            }
            Self::DisplayNotRegistered { display_id } => {
                write!(f, "显示器标识 {display_id} 尚未注册")
            }
            Self::DuplicateDisplay { display_id } => {
                write!(f, "显示器标识 {display_id} 已重复注册")
            }
            Self::PluginNotRegistered { plugin_id } => {
                write!(f, "插件窗口 {plugin_id} 尚未注册")
            }
            Self::DuplicatePlugin { plugin_id } => {
                write!(f, "插件窗口 {plugin_id} 已重复注册")
            }
            Self::InvalidPluginId => write!(f, "插件窗口标识不得为空"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => write!(
                f,
                "帧时间戳未保持单调递增：上一帧 {previous_us}us，当前帧 {current_us}us"
            ),
        }
    }
}

impl std::error::Error for GuiScaleThrottleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScaleFactorBps(u32);

impl ScaleFactorBps {
    pub fn from_bps(scale_bps: u32) -> Result<Self, GuiScaleThrottleError> {
        if scale_bps == 0 {
            return Err(GuiScaleThrottleError::InvalidScaleFactor { scale_bps });
        }
        if !(MIN_ALLOWED_SCALE_BPS..=MAX_ALLOWED_SCALE_BPS).contains(&scale_bps) {
            return Err(GuiScaleThrottleError::ScaleFactorOutOfRange {
                scale_bps,
                min_bps: MIN_ALLOWED_SCALE_BPS,
                max_bps: MAX_ALLOWED_SCALE_BPS,
            });
        }
        Ok(Self(scale_bps))
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn to_percent_rounded(self) -> u32 {
        let scaled = u64::from(self.0).saturating_add(50);
        (scaled / 100) as u32
    }

    pub fn is_integer_multiple(self) -> bool {
        self.0.is_multiple_of(BASE_SCALE_BPS)
    }

    pub fn apply_to_logical(self, logical: LogicalSize) -> PhysicalSize {
        let half = u64::from(BASE_SCALE_BPS / 2);
        let width_num = u64::from(logical.width)
            .saturating_mul(u64::from(self.0))
            .saturating_add(half);
        let height_num = u64::from(logical.height)
            .saturating_mul(u64::from(self.0))
            .saturating_add(half);
        let width = (width_num / u64::from(BASE_SCALE_BPS)).min(u64::from(u32::MAX)) as u32;
        let height = (height_num / u64::from(BASE_SCALE_BPS)).min(u64::from(u32::MAX)) as u32;
        PhysicalSize {
            width: width.max(1),
            height: height.max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogicalSize {
    pub width: u32,
    pub height: u32,
}

impl LogicalSize {
    pub fn validate(self) -> Result<Self, GuiScaleThrottleError> {
        if self.width == 0 || self.height == 0 {
            return Err(GuiScaleThrottleError::InvalidLogicalSize {
                width: self.width,
                height: self.height,
            });
        }
        Ok(self)
    }

    pub fn clamp(self, min_size: Self, max_size: Self) -> Self {
        Self {
            width: self.width.clamp(min_size.width, max_size.width),
            height: self.height.clamp(min_size.height, max_size.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginGuiProtocol {
    Clap,
    Vst3,
    AudioUnit,
    NativeUnbound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleNegotiationMode {
    SystemDpr,
    HostManaged,
    PluginSelfScaled,
    IntegerOnly,
    FixedOverride { scale_bps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayDescriptor {
    pub display_id: u32,
    pub scale_bps: u32,
    pub refresh_millihz: u32,
    pub vrr_supported: bool,
    pub hdr_enabled: bool,
}

impl DisplayDescriptor {
    pub fn validate(self) -> Result<Self, GuiScaleThrottleError> {
        let _ = ScaleFactorBps::from_bps(self.scale_bps)?;
        if !(MIN_REFRESH_MILLIHZ..=MAX_REFRESH_MILLIHZ).contains(&self.refresh_millihz) {
            return Err(GuiScaleThrottleError::InvalidDisplayRefreshRate {
                millihz: self.refresh_millihz,
            });
        }
        Ok(self)
    }

    pub fn refresh_hz_floor(self) -> u32 {
        (self.refresh_millihz / 1_000).max(1)
    }

    pub fn refresh_hz_rounded(self) -> u32 {
        ((u64::from(self.refresh_millihz).saturating_add(500)) / MILLIS_PER_SECOND).max(1) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginGuiCapabilities {
    pub plugin_id: String,
    pub protocol: PluginGuiProtocol,
    pub supports_fractional_scale: bool,
    pub supports_dynamic_rescale: bool,
    pub supports_transparent_backing: bool,
    pub min_scale_bps: u32,
    pub max_scale_bps: u32,
    pub min_logical_size: LogicalSize,
    pub max_logical_size: LogicalSize,
    pub preferred_fps: u32,
    pub can_resize_while_hidden: bool,
}

impl PluginGuiCapabilities {
    pub fn validate(&self) -> Result<(), GuiScaleThrottleError> {
        if self.plugin_id.trim().is_empty() {
            return Err(GuiScaleThrottleError::InvalidPluginId);
        }
        let min_scale = ScaleFactorBps::from_bps(self.min_scale_bps)?;
        let max_scale = ScaleFactorBps::from_bps(self.max_scale_bps)?;
        if min_scale.value() > max_scale.value() {
            return Err(GuiScaleThrottleError::InvalidScaleRange {
                min_bps: min_scale.value(),
                max_bps: max_scale.value(),
            });
        }
        let min_sz = self.min_logical_size.validate()?;
        let max_sz = self.max_logical_size.validate()?;
        if min_sz.width > max_sz.width || min_sz.height > max_sz.height {
            return Err(GuiScaleThrottleError::InvalidMinMaxSizeOrder {
                min_width: min_sz.width,
                max_width: max_sz.width,
                min_height: min_sz.height,
                max_height: max_sz.height,
            });
        }
        if !(MIN_ALLOWED_FPS..=MAX_ALLOWED_FPS).contains(&self.preferred_fps) {
            return Err(GuiScaleThrottleError::InvalidFrameBudget {
                target_fps: self.preferred_fps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowVisibilityState {
    VisibleFocused,
    VisibleUnfocused,
    PartiallyOccluded,
    Minimized,
    Hidden,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalPressureLevel {
    Nominal,
    Moderate,
    Serious,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    HighPerformance,
    Balanced,
    BatterySaver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioLoadLevel {
    Low,
    Elevated,
    High,
    OverloadRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleDecisionReason {
    ExactDisplayMatch,
    FixedOverrideApplied,
    IntegerSnappedByMode,
    IntegerSnappedByCapability,
    ClampedToPluginRange,
    PluginSelfScaledPassThrough,
    HostManagedLogicalScale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleNegotiationDecision {
    pub effective_scale_bps: u32,
    pub host_scale_bps: u32,
    pub logical_size: LogicalSize,
    pub backing_store_size: PhysicalSize,
    pub quantized: bool,
    pub fallback_applied: bool,
    pub requires_recreate_surface: bool,
    pub reason: ScaleDecisionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameThrottleConfig {
    pub global_fps_cap: u32,
    pub unfocused_fps_cap: u32,
    pub occluded_fps_cap: u32,
    pub battery_saver_fps_cap: u32,
    pub balanced_fps_cap: u32,
    pub min_active_fps: u32,
    pub dpr_step_bps: u32,
    pub display_switch_hysteresis_frames: u32,
    pub backpressure_drop_threshold: u32,
    pub recovery_stable_frames: u32,
    pub target_frame_budget_us: u64,
}

impl FrameThrottleConfig {
    pub fn standard() -> Self {
        Self {
            global_fps_cap: 120,
            unfocused_fps_cap: 30,
            occluded_fps_cap: 15,
            battery_saver_fps_cap: 30,
            balanced_fps_cap: 60,
            min_active_fps: 10,
            dpr_step_bps: 2_500,
            display_switch_hysteresis_frames: 4,
            backpressure_drop_threshold: 3,
            recovery_stable_frames: 8,
            target_frame_budget_us: 8_000,
        }
    }

    pub fn validate(&self) -> Result<(), GuiScaleThrottleError> {
        for fps in [
            self.global_fps_cap,
            self.unfocused_fps_cap,
            self.occluded_fps_cap,
            self.battery_saver_fps_cap,
            self.balanced_fps_cap,
            self.min_active_fps,
        ] {
            if !(MIN_ALLOWED_FPS..=MAX_ALLOWED_FPS).contains(&fps) {
                return Err(GuiScaleThrottleError::InvalidFrameBudget { target_fps: fps });
            }
        }
        if self.dpr_step_bps == 0 {
            return Err(GuiScaleThrottleError::InvalidDprStep {
                step_bps: self.dpr_step_bps,
            });
        }
        if self.display_switch_hysteresis_frames == 0 {
            return Err(GuiScaleThrottleError::InvalidHysteresisWindow {
                frames: self.display_switch_hysteresis_frames,
            });
        }
        if self.backpressure_drop_threshold == 0 {
            return Err(GuiScaleThrottleError::InvalidBackpressureThreshold {
                dropped_frames: self.backpressure_drop_threshold,
            });
        }
        if self.recovery_stable_frames == 0 {
            return Err(GuiScaleThrottleError::InvalidHysteresisWindow {
                frames: self.recovery_stable_frames,
            });
        }
        if self.target_frame_budget_us == 0 {
            return Err(GuiScaleThrottleError::InvalidThermalBudget {
                budget_us: self.target_frame_budget_us,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleReason {
    DisplayCap,
    PluginPreferred,
    VisibilitySuspended,
    VisibilityUnfocused,
    VisibilityOccluded,
    ThermalThrottled,
    PowerSaverThrottled,
    AudioProtectionThrottled,
    BackpressureSteppedDown,
    HighPriorityPinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameThrottleInput {
    pub visibility: WindowVisibilityState,
    pub thermal: ThermalPressureLevel,
    pub power: PowerMode,
    pub audio_load: AudioLoadLevel,
    pub has_pending_user_input: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameThrottleDecision {
    pub target_fps: u32,
    pub min_interval_us: u64,
    pub suspended: bool,
    pub backpressure_level: u32,
    pub divisor_applied: u32,
    pub primary_reason: ThrottleReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameScheduleOutcome {
    RenderNow {
        target_fps: u32,
        min_interval_us: u64,
        elapsed_us: u64,
    },
    SkipIntervalNotElapsed {
        remaining_us: u64,
        target_fps: u32,
    },
    SkipCleanFrame {
        target_fps: u32,
    },
    SkipSuspended {
        visibility: WindowVisibilityState,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplaySwitchDecision {
    pub switched: bool,
    pub active_display_id: u32,
    pub pending_display_id: Option<u32>,
    pub pending_frames: u32,
    pub threshold_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginWindowTelemetry {
    pub plugin_id: String,
    pub active_display_id: u32,
    pub effective_scale_bps: u32,
    pub backing_store_size: PhysicalSize,
    pub target_fps: u32,
    pub rendered_frames: u64,
    pub skipped_frames: u64,
    pub dropped_frames: u64,
    pub consecutive_slow_frames: u32,
    pub backpressure_level: u32,
    pub ewma_frame_cost_us: u64,
    pub is_pinned_priority: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RegisteredPluginWindow {
    capabilities: PluginGuiCapabilities,
    mode: ScaleNegotiationMode,
    active_display_id: u32,
    requested_logical_size: LogicalSize,
    effective_scale_bps: u32,
    backing_store_size: PhysicalSize,
    last_throttle_decision: FrameThrottleDecision,
    pending_display_id: Option<u32>,
    pending_display_frames: u32,
    last_render_timestamp_us: Option<u64>,
    rendered_frames: u64,
    skipped_frames: u64,
    dropped_frames: u64,
    consecutive_slow_frames: u32,
    consecutive_fast_frames: u32,
    backpressure_level: u32,
    ewma_frame_cost_us: u64,
}

pub fn quantize_scale_step(scale_bps: u32, step_bps: u32) -> Result<u32, GuiScaleThrottleError> {
    if step_bps == 0 {
        return Err(GuiScaleThrottleError::InvalidDprStep { step_bps });
    }
    let half = u64::from(step_bps / 2);
    let rounded = (u64::from(scale_bps).saturating_add(half)) / u64::from(step_bps);
    let result = rounded.saturating_mul(u64::from(step_bps));
    Ok(result.clamp(
        u64::from(MIN_ALLOWED_SCALE_BPS),
        u64::from(MAX_ALLOWED_SCALE_BPS),
    ) as u32)
}

pub fn snap_to_integer_scale(scale_bps: u32) -> u32 {
    let half = u64::from(BASE_SCALE_BPS / 2);
    let multiple = ((u64::from(scale_bps).saturating_add(half)) / u64::from(BASE_SCALE_BPS)).max(1);
    let result = multiple.saturating_mul(u64::from(BASE_SCALE_BPS));
    result.clamp(u64::from(BASE_SCALE_BPS), u64::from(MAX_ALLOWED_SCALE_BPS)) as u32
}

pub fn snap_fps_to_display_divisor(desired_fps: u32, display: DisplayDescriptor) -> (u32, u32) {
    let hz = display.refresh_hz_rounded();
    if desired_fps >= hz {
        return (hz, 1);
    }
    let safe_desired = desired_fps.max(1);
    if display.vrr_supported {
        return (safe_desired, 1);
    }
    let mut divisor = hz.div_ceil(safe_desired).max(1);
    if divisor > hz {
        divisor = hz;
    }
    let snapped = (hz / divisor).max(1);
    (snapped, divisor)
}

pub fn min_frame_interval_us(target_fps: u32) -> u64 {
    if target_fps == 0 {
        return u64::MAX;
    }
    MICROS_PER_SECOND / u64::from(target_fps)
}

pub fn negotiate_plugin_scale(
    capabilities: &PluginGuiCapabilities,
    display: DisplayDescriptor,
    mode: ScaleNegotiationMode,
    requested_logical: LogicalSize,
    previous_scale_bps: Option<u32>,
    dpr_step_bps: u32,
) -> Result<ScaleNegotiationDecision, GuiScaleThrottleError> {
    capabilities.validate()?;
    let display = display.validate()?;
    let requested = requested_logical.validate()?;
    if dpr_step_bps == 0 {
        return Err(GuiScaleThrottleError::InvalidDprStep {
            step_bps: dpr_step_bps,
        });
    }

    let clamped_logical =
        requested.clamp(capabilities.min_logical_size, capabilities.max_logical_size);

    let (candidate_bps, mut quantized, mut fallback_applied, mut reason) = match mode {
        ScaleNegotiationMode::SystemDpr => (
            display.scale_bps,
            false,
            false,
            ScaleDecisionReason::ExactDisplayMatch,
        ),
        ScaleNegotiationMode::HostManaged => {
            let q = quantize_scale_step(display.scale_bps, dpr_step_bps)?;
            (
                q,
                q != display.scale_bps,
                false,
                ScaleDecisionReason::HostManagedLogicalScale,
            )
        }
        ScaleNegotiationMode::PluginSelfScaled => (
            display.scale_bps,
            false,
            false,
            ScaleDecisionReason::PluginSelfScaledPassThrough,
        ),
        ScaleNegotiationMode::IntegerOnly => {
            let snapped = snap_to_integer_scale(display.scale_bps);
            (
                snapped,
                snapped != display.scale_bps,
                snapped != display.scale_bps,
                ScaleDecisionReason::IntegerSnappedByMode,
            )
        }
        ScaleNegotiationMode::FixedOverride { scale_bps } => {
            let validated = ScaleFactorBps::from_bps(scale_bps)?;
            (
                validated.value(),
                false,
                false,
                ScaleDecisionReason::FixedOverrideApplied,
            )
        }
    };

    let mut effective_bps = candidate_bps;
    if !capabilities.supports_fractional_scale
        && !ScaleFactorBps::from_bps(effective_bps)?.is_integer_multiple()
    {
        effective_bps = snap_to_integer_scale(effective_bps);
        quantized = true;
        fallback_applied = true;
        reason = ScaleDecisionReason::IntegerSnappedByCapability;
    }

    let bounded_bps = effective_bps.clamp(capabilities.min_scale_bps, capabilities.max_scale_bps);
    if bounded_bps != effective_bps {
        effective_bps = bounded_bps;
        fallback_applied = true;
        reason = ScaleDecisionReason::ClampedToPluginRange;
    }

    let effective_scale = ScaleFactorBps::from_bps(effective_bps)?;
    let backing_store_size = effective_scale.apply_to_logical(clamped_logical);
    let requires_recreate_surface = match previous_scale_bps {
        Some(prev) => prev != effective_bps && !capabilities.supports_dynamic_rescale,
        None => false,
    };

    Ok(ScaleNegotiationDecision {
        effective_scale_bps: effective_bps,
        host_scale_bps: display.scale_bps,
        logical_size: clamped_logical,
        backing_store_size,
        quantized,
        fallback_applied,
        requires_recreate_surface,
        reason,
    })
}

pub fn evaluate_throttle_policy(
    config: &FrameThrottleConfig,
    capabilities: &PluginGuiCapabilities,
    display: DisplayDescriptor,
    input: FrameThrottleInput,
    backpressure_level: u32,
    is_pinned_priority: bool,
) -> Result<FrameThrottleDecision, GuiScaleThrottleError> {
    config.validate()?;
    capabilities.validate()?;
    let display = display.validate()?;

    match input.visibility {
        WindowVisibilityState::Minimized
        | WindowVisibilityState::Hidden
        | WindowVisibilityState::Closed => {
            return Ok(FrameThrottleDecision {
                target_fps: 0,
                min_interval_us: u64::MAX,
                suspended: true,
                backpressure_level,
                divisor_applied: 0,
                primary_reason: ThrottleReason::VisibilitySuspended,
            });
        }
        WindowVisibilityState::VisibleFocused
        | WindowVisibilityState::VisibleUnfocused
        | WindowVisibilityState::PartiallyOccluded => {}
    }

    let display_hz = display.refresh_hz_rounded();
    let mut ceiling = display_hz.min(config.global_fps_cap);
    let mut reason = ThrottleReason::DisplayCap;

    if capabilities.preferred_fps < ceiling {
        ceiling = capabilities.preferred_fps;
        reason = ThrottleReason::PluginPreferred;
    }

    if is_pinned_priority {
        reason = ThrottleReason::HighPriorityPinned;
    } else {
        match input.visibility {
            WindowVisibilityState::VisibleUnfocused => {
                let cap = if input.has_pending_user_input {
                    config.unfocused_fps_cap.max(config.balanced_fps_cap / 2)
                } else {
                    config.unfocused_fps_cap
                };
                if cap < ceiling {
                    ceiling = cap;
                    reason = ThrottleReason::VisibilityUnfocused;
                }
            }
            WindowVisibilityState::PartiallyOccluded => {
                if config.occluded_fps_cap < ceiling {
                    ceiling = config.occluded_fps_cap;
                    reason = ThrottleReason::VisibilityOccluded;
                }
            }
            WindowVisibilityState::VisibleFocused
            | WindowVisibilityState::Minimized
            | WindowVisibilityState::Hidden
            | WindowVisibilityState::Closed => {}
        }
    }

    let power_cap = match input.power {
        PowerMode::HighPerformance => ceiling,
        PowerMode::Balanced => config.balanced_fps_cap,
        PowerMode::BatterySaver => config.battery_saver_fps_cap,
    };
    if power_cap < ceiling {
        ceiling = power_cap;
        reason = ThrottleReason::PowerSaverThrottled;
    }

    let thermal_cap = match input.thermal {
        ThermalPressureLevel::Nominal => ceiling,
        ThermalPressureLevel::Moderate => {
            (ceiling.saturating_mul(3) / 4).max(config.min_active_fps)
        }
        ThermalPressureLevel::Serious => (ceiling / 2).max(config.min_active_fps),
        ThermalPressureLevel::Critical => (ceiling / 4).max(config.min_active_fps),
    };
    if thermal_cap < ceiling {
        ceiling = thermal_cap;
        reason = ThrottleReason::ThermalThrottled;
    }

    let audio_cap = match input.audio_load {
        AudioLoadLevel::Low => ceiling,
        AudioLoadLevel::Elevated => 45,
        AudioLoadLevel::High => 24,
        AudioLoadLevel::OverloadRisk => 15,
    };
    if audio_cap < ceiling {
        ceiling = audio_cap;
        reason = ThrottleReason::AudioProtectionThrottled;
    }

    if backpressure_level > 0 {
        let shift = backpressure_level.min(4);
        let bp_cap = (ceiling >> shift).max(config.min_active_fps);
        if bp_cap < ceiling {
            ceiling = bp_cap;
            reason = ThrottleReason::BackpressureSteppedDown;
        }
    }

    let desired = ceiling.max(config.min_active_fps).min(display_hz);
    let (target_fps, divisor_applied) = snap_fps_to_display_divisor(desired, display);

    Ok(FrameThrottleDecision {
        target_fps,
        min_interval_us: min_frame_interval_us(target_fps),
        suspended: false,
        backpressure_level,
        divisor_applied,
        primary_reason: reason,
    })
}

#[derive(Debug, Clone)]
pub struct PluginGuiScaleThrottleSpec {
    config: FrameThrottleConfig,
    displays: BTreeMap<u32, DisplayDescriptor>,
    windows: BTreeMap<String, RegisteredPluginWindow>,
    pinned_priority: BTreeSet<String>,
}

impl PluginGuiScaleThrottleSpec {
    pub fn new(config: FrameThrottleConfig) -> Result<Self, GuiScaleThrottleError> {
        config.validate()?;
        Ok(Self {
            config,
            displays: BTreeMap::new(),
            windows: BTreeMap::new(),
            pinned_priority: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &FrameThrottleConfig {
        &self.config
    }

    pub fn total_active_displays(&self) -> usize {
        self.displays.len()
    }

    pub fn total_registered_windows(&self) -> usize {
        self.windows.len()
    }

    pub fn register_display(
        &mut self,
        display: DisplayDescriptor,
    ) -> Result<(), GuiScaleThrottleError> {
        let validated = display.validate()?;
        if self.displays.contains_key(&validated.display_id) {
            return Err(GuiScaleThrottleError::DuplicateDisplay {
                display_id: validated.display_id,
            });
        }
        self.displays.insert(validated.display_id, validated);
        Ok(())
    }

    pub fn update_display_scale(
        &mut self,
        display_id: u32,
        new_scale_bps: u32,
    ) -> Result<(), GuiScaleThrottleError> {
        let _ = ScaleFactorBps::from_bps(new_scale_bps)?;
        let display = self
            .displays
            .get_mut(&display_id)
            .ok_or(GuiScaleThrottleError::DisplayNotRegistered { display_id })?;
        display.scale_bps = new_scale_bps;
        Ok(())
    }

    pub fn remove_display(&mut self, display_id: u32) -> Result<(), GuiScaleThrottleError> {
        if self.displays.remove(&display_id).is_none() {
            return Err(GuiScaleThrottleError::DisplayNotRegistered { display_id });
        }
        Ok(())
    }

    pub fn register_plugin_window(
        &mut self,
        capabilities: PluginGuiCapabilities,
        display_id: u32,
        mode: ScaleNegotiationMode,
        requested_logical_size: LogicalSize,
    ) -> Result<ScaleNegotiationDecision, GuiScaleThrottleError> {
        capabilities.validate()?;
        let display = *self
            .displays
            .get(&display_id)
            .ok_or(GuiScaleThrottleError::DisplayNotRegistered { display_id })?;
        if self.windows.contains_key(&capabilities.plugin_id) {
            return Err(GuiScaleThrottleError::DuplicatePlugin {
                plugin_id: capabilities.plugin_id,
            });
        }
        let negotiation = negotiate_plugin_scale(
            &capabilities,
            display,
            mode,
            requested_logical_size,
            None,
            self.config.dpr_step_bps,
        )?;
        let initial_throttle = evaluate_throttle_policy(
            &self.config,
            &capabilities,
            display,
            FrameThrottleInput {
                visibility: WindowVisibilityState::VisibleFocused,
                thermal: ThermalPressureLevel::Nominal,
                power: PowerMode::HighPerformance,
                audio_load: AudioLoadLevel::Low,
                has_pending_user_input: false,
            },
            0,
            false,
        )?;
        let key = capabilities.plugin_id.clone();
        self.windows.insert(
            key,
            RegisteredPluginWindow {
                capabilities,
                mode,
                active_display_id: display_id,
                requested_logical_size: negotiation.logical_size,
                effective_scale_bps: negotiation.effective_scale_bps,
                backing_store_size: negotiation.backing_store_size,
                last_throttle_decision: initial_throttle,
                pending_display_id: None,
                pending_display_frames: 0,
                last_render_timestamp_us: None,
                rendered_frames: 0,
                skipped_frames: 0,
                dropped_frames: 0,
                consecutive_slow_frames: 0,
                consecutive_fast_frames: 0,
                backpressure_level: 0,
                ewma_frame_cost_us: 0,
            },
        );
        Ok(negotiation)
    }

    pub fn unregister_plugin_window(
        &mut self,
        plugin_id: &str,
    ) -> Result<(), GuiScaleThrottleError> {
        self.pinned_priority.remove(plugin_id);
        if self.windows.remove(plugin_id).is_none() {
            return Err(GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            });
        }
        Ok(())
    }

    pub fn pin_high_priority(&mut self, plugin_id: &str) -> Result<(), GuiScaleThrottleError> {
        if !self.windows.contains_key(plugin_id) {
            return Err(GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            });
        }
        self.pinned_priority.insert(plugin_id.to_owned());
        Ok(())
    }

    pub fn unpin_high_priority(&mut self, plugin_id: &str) {
        self.pinned_priority.remove(plugin_id);
    }

    pub fn negotiate_window_scale(
        &mut self,
        plugin_id: &str,
        requested_logical_size: LogicalSize,
        mode_override: Option<ScaleNegotiationMode>,
    ) -> Result<ScaleNegotiationDecision, GuiScaleThrottleError> {
        let win = self.windows.get_mut(plugin_id).ok_or_else(|| {
            GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            }
        })?;
        let display = *self.displays.get(&win.active_display_id).ok_or(
            GuiScaleThrottleError::DisplayNotRegistered {
                display_id: win.active_display_id,
            },
        )?;
        let active_mode = match mode_override {
            Some(m) => m,
            None => win.mode,
        };
        let decision = negotiate_plugin_scale(
            &win.capabilities,
            display,
            active_mode,
            requested_logical_size,
            Some(win.effective_scale_bps),
            self.config.dpr_step_bps,
        )?;
        win.mode = active_mode;
        win.requested_logical_size = decision.logical_size;
        win.effective_scale_bps = decision.effective_scale_bps;
        win.backing_store_size = decision.backing_store_size;
        Ok(decision)
    }

    pub fn evaluate_display_switch(
        &mut self,
        plugin_id: &str,
        candidate_display_id: u32,
    ) -> Result<DisplaySwitchDecision, GuiScaleThrottleError> {
        if !self.displays.contains_key(&candidate_display_id) {
            return Err(GuiScaleThrottleError::DisplayNotRegistered {
                display_id: candidate_display_id,
            });
        }
        let win = self.windows.get_mut(plugin_id).ok_or_else(|| {
            GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            }
        })?;
        if candidate_display_id == win.active_display_id {
            win.pending_display_id = None;
            win.pending_display_frames = 0;
            return Ok(DisplaySwitchDecision {
                switched: false,
                active_display_id: win.active_display_id,
                pending_display_id: None,
                pending_frames: 0,
                threshold_frames: self.config.display_switch_hysteresis_frames,
            });
        }
        if win.pending_display_id == Some(candidate_display_id) {
            win.pending_display_frames = win.pending_display_frames.saturating_add(1);
        } else {
            win.pending_display_id = Some(candidate_display_id);
            win.pending_display_frames = 1;
        }
        if win.pending_display_frames >= self.config.display_switch_hysteresis_frames {
            win.active_display_id = candidate_display_id;
            win.pending_display_id = None;
            win.pending_display_frames = 0;
            return Ok(DisplaySwitchDecision {
                switched: true,
                active_display_id: candidate_display_id,
                pending_display_id: None,
                pending_frames: 0,
                threshold_frames: self.config.display_switch_hysteresis_frames,
            });
        }
        Ok(DisplaySwitchDecision {
            switched: false,
            active_display_id: win.active_display_id,
            pending_display_id: win.pending_display_id,
            pending_frames: win.pending_display_frames,
            threshold_frames: self.config.display_switch_hysteresis_frames,
        })
    }

    pub fn evaluate_frame_throttle(
        &mut self,
        plugin_id: &str,
        input: FrameThrottleInput,
    ) -> Result<FrameThrottleDecision, GuiScaleThrottleError> {
        let is_pinned = self.pinned_priority.contains(plugin_id);
        let win = self.windows.get_mut(plugin_id).ok_or_else(|| {
            GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            }
        })?;
        let display = *self.displays.get(&win.active_display_id).ok_or(
            GuiScaleThrottleError::DisplayNotRegistered {
                display_id: win.active_display_id,
            },
        )?;
        let decision = evaluate_throttle_policy(
            &self.config,
            &win.capabilities,
            display,
            input,
            win.backpressure_level,
            is_pinned,
        )?;
        win.last_throttle_decision = decision.clone();
        Ok(decision)
    }

    pub fn should_render_frame(
        &mut self,
        plugin_id: &str,
        now_us: u64,
        has_dirty_region: bool,
        has_pending_input: bool,
        visibility: WindowVisibilityState,
    ) -> Result<FrameScheduleOutcome, GuiScaleThrottleError> {
        let win = self.windows.get_mut(plugin_id).ok_or_else(|| {
            GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            }
        })?;
        if let Some(prev) = win.last_render_timestamp_us
            && now_us < prev
        {
            return Err(GuiScaleThrottleError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: now_us,
            });
        }
        if matches!(
            visibility,
            WindowVisibilityState::Minimized
                | WindowVisibilityState::Hidden
                | WindowVisibilityState::Closed
        ) || win.last_throttle_decision.suspended
        {
            win.skipped_frames = win.skipped_frames.saturating_add(1);
            return Ok(FrameScheduleOutcome::SkipSuspended { visibility });
        }
        let target_fps = win.last_throttle_decision.target_fps;
        let min_interval = win.last_throttle_decision.min_interval_us;
        if !has_dirty_region && !has_pending_input {
            win.skipped_frames = win.skipped_frames.saturating_add(1);
            return Ok(FrameScheduleOutcome::SkipCleanFrame { target_fps });
        }
        let elapsed_us = match win.last_render_timestamp_us {
            Some(prev) => now_us.saturating_sub(prev),
            None => min_interval,
        };
        if elapsed_us < min_interval {
            win.skipped_frames = win.skipped_frames.saturating_add(1);
            return Ok(FrameScheduleOutcome::SkipIntervalNotElapsed {
                remaining_us: min_interval.saturating_sub(elapsed_us),
                target_fps,
            });
        }
        Ok(FrameScheduleOutcome::RenderNow {
            target_fps,
            min_interval_us: min_interval,
            elapsed_us,
        })
    }

    pub fn record_frame_timing(
        &mut self,
        plugin_id: &str,
        timestamp_us: u64,
        render_cost_us: u64,
        dropped: bool,
    ) -> Result<(), GuiScaleThrottleError> {
        let win = self.windows.get_mut(plugin_id).ok_or_else(|| {
            GuiScaleThrottleError::PluginNotRegistered {
                plugin_id: plugin_id.to_owned(),
            }
        })?;
        if let Some(prev) = win.last_render_timestamp_us
            && timestamp_us < prev
        {
            return Err(GuiScaleThrottleError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        win.last_render_timestamp_us = Some(timestamp_us);
        win.rendered_frames = win.rendered_frames.saturating_add(1);
        if win.ewma_frame_cost_us == 0 {
            win.ewma_frame_cost_us = render_cost_us;
        } else {
            win.ewma_frame_cost_us = (win
                .ewma_frame_cost_us
                .saturating_mul(3)
                .saturating_add(render_cost_us))
                / 4;
        }
        let is_slow = dropped || render_cost_us > self.config.target_frame_budget_us;
        if dropped {
            win.dropped_frames = win.dropped_frames.saturating_add(1);
        }
        if is_slow {
            win.consecutive_slow_frames = win.consecutive_slow_frames.saturating_add(1);
            win.consecutive_fast_frames = 0;
            if win.consecutive_slow_frames >= self.config.backpressure_drop_threshold {
                win.backpressure_level = win.backpressure_level.saturating_add(1).min(4);
                win.consecutive_slow_frames = 0;
            }
        } else {
            win.consecutive_fast_frames = win.consecutive_fast_frames.saturating_add(1);
            win.consecutive_slow_frames = 0;
            if win.backpressure_level > 0
                && win.consecutive_fast_frames >= self.config.recovery_stable_frames
            {
                win.backpressure_level = win.backpressure_level.saturating_sub(1);
                win.consecutive_fast_frames = 0;
            }
        }
        Ok(())
    }

    pub fn build_telemetry_snapshot(&self) -> BTreeMap<String, PluginWindowTelemetry> {
        let mut snapshot = BTreeMap::new();
        for (id, win) in &self.windows {
            snapshot.insert(
                id.clone(),
                PluginWindowTelemetry {
                    plugin_id: id.clone(),
                    active_display_id: win.active_display_id,
                    effective_scale_bps: win.effective_scale_bps,
                    backing_store_size: win.backing_store_size,
                    target_fps: win.last_throttle_decision.target_fps,
                    rendered_frames: win.rendered_frames,
                    skipped_frames: win.skipped_frames,
                    dropped_frames: win.dropped_frames,
                    consecutive_slow_frames: win.consecutive_slow_frames,
                    backpressure_level: win.backpressure_level,
                    ewma_frame_cost_us: win.ewma_frame_cost_us,
                    is_pinned_priority: self.pinned_priority.contains(id),
                },
            );
        }
        snapshot
    }
}

#[cfg(test)]
mod tests;
