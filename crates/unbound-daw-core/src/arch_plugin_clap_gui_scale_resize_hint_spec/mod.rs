use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_VALID_SCALE: f64 = 0.25;
const MAX_VALID_SCALE: f64 = 8.0;
const MIN_WINDOW_DIM: u32 = 32;
const MAX_WINDOW_DIM: u32 = 16384;
const DEFAULT_MAX_BOUNCE_DEPTH: u32 = 6;
const SCALE_EPSILON: f64 = 1e-6;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClapGuiError {
    InvalidScaleFactor {
        reason: String,
    },
    InvalidDimension {
        width: u32,
        height: u32,
    },
    InvalidBoundsRange {
        min_width: u32,
        min_height: u32,
        max_width: u32,
        max_height: u32,
    },
    InvalidAspectRatio {
        width: u32,
        height: u32,
    },
    InvalidScaleTiers {
        reason: String,
    },
    InvalidPhaseTransition {
        from: String,
        action: String,
    },
    ResizeNotSupported,
    BounceLoopDetected {
        depth: u32,
        limit: u32,
    },
    InvalidStepSize {
        step: u32,
    },
    MonitorNotFound {
        monitor_id: String,
    },
    EmptyMonitorId,
}

impl fmt::Display for ClapGuiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidScaleFactor { reason } => {
                write!(f, "缩放因子无效：{reason}")
            }
            Self::InvalidDimension { width, height } => {
                write!(
                    f,
                    "窗口尺寸无效：{width}x{height}（有效范围 {MIN_WINDOW_DIM}..={MAX_WINDOW_DIM}）"
                )
            }
            Self::InvalidBoundsRange {
                min_width,
                min_height,
                max_width,
                max_height,
            } => {
                write!(
                    f,
                    "窗口尺寸上下界矛盾：最小 {min_width}x{min_height} 大于最大 {max_width}x{max_height}"
                )
            }
            Self::InvalidAspectRatio { width, height } => {
                write!(
                    f,
                    "宽高比约束无效：{width}:{height}（分子与分母必须大于 0）"
                )
            }
            Self::InvalidScaleTiers { reason } => {
                write!(f, "缩放档位配置无效：{reason}")
            }
            Self::InvalidPhaseTransition { from, action } => {
                write!(
                    f,
                    "界面生命周期状态不允许此操作：当前状态 {from}，操作 {action}"
                )
            }
            Self::ResizeNotSupported => {
                write!(f, "插件界面未声明支持调整大小")
            }
            Self::BounceLoopDetected { depth, limit } => {
                write!(
                    f,
                    "检测到宿主与插件窗口回弹振荡：深度 {depth} 超过上限 {limit}"
                )
            }
            Self::InvalidStepSize { step } => {
                write!(f, "尺寸对齐步长无效：{step}（必须大于 0）")
            }
            Self::MonitorNotFound { monitor_id } => {
                write!(f, "未找到目标显示器配置：{monitor_id}")
            }
            Self::EmptyMonitorId => {
                write!(f, "显示器标识不能为空")
            }
        }
    }
}

impl std::error::Error for ClapGuiError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapGuiApi {
    Win32,
    Cocoa,
    X11,
    Wayland,
    Floating,
}

impl ClapGuiApi {
    pub fn uses_physical_pixels(self) -> bool {
        matches!(self, Self::Win32 | Self::X11)
    }

    pub fn prefers_set_scale_call(self) -> bool {
        matches!(
            self,
            Self::Win32 | Self::X11 | Self::Wayland | Self::Floating
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Win32 => "Win32 嵌入窗口",
            Self::Cocoa => "Cocoa 嵌入视图",
            Self::X11 => "X11 嵌入窗口",
            Self::Wayland => "Wayland 嵌入表面",
            Self::Floating => "独立浮动窗口",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuiLifecyclePhase {
    Destroyed,
    CreatedHidden,
    Visible,
    Suspended,
}

impl GuiLifecyclePhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Destroyed => "已销毁",
            Self::CreatedHidden => "已创建隐藏",
            Self::Visible => "可见运行中",
            Self::Suspended => "挂起等待恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScalePreserveMode {
    PreserveLogicalSize,
    PreservePhysicalSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BounceReason {
    UserDrag,
    PluginRequest,
    MonitorDpiChange,
    HintsChanged,
    HostConstraintClamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BounceOutcome {
    Accepted,
    ClampedToHints,
    DeferredUntilVisible,
    RevertedLastConfirmed,
    IgnoredNoChange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClapGuiSize {
    pub width: u32,
    pub height: u32,
}

impl ClapGuiSize {
    pub fn new(width: u32, height: u32) -> Result<Self, ClapGuiError> {
        if !(MIN_WINDOW_DIM..=MAX_WINDOW_DIM).contains(&width)
            || !(MIN_WINDOW_DIM..=MAX_WINDOW_DIM).contains(&height)
        {
            return Err(ClapGuiError::InvalidDimension { width, height });
        }
        Ok(Self { width, height })
    }

    pub fn area(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    pub fn to_physical(self, scale: f64) -> Result<Self, ClapGuiError> {
        validate_scale(scale)?;
        let width = clamp_dim_f64((f64::from(self.width) * scale).round());
        let height = clamp_dim_f64((f64::from(self.height) * scale).round());
        Self::new(width, height)
    }

    pub fn to_logical(self, scale: f64) -> Result<Self, ClapGuiError> {
        validate_scale(scale)?;
        let width = clamp_dim_f64((f64::from(self.width) / scale).round());
        let height = clamp_dim_f64((f64::from(self.height) / scale).round());
        Self::new(width, height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AspectRatio {
    pub width: u32,
    pub height: u32,
}

impl AspectRatio {
    pub fn new(width: u32, height: u32) -> Result<Self, ClapGuiError> {
        if width == 0 || height == 0 {
            return Err(ClapGuiError::InvalidAspectRatio { width, height });
        }
        let divisor = gcd_u32(width, height);
        Ok(Self {
            width: width / divisor,
            height: height / divisor,
        })
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClapGuiHints {
    pub can_resize: bool,
    pub preserve_aspect_ratio: bool,
    pub aspect_ratio: Option<AspectRatio>,
    pub min_size: ClapGuiSize,
    pub max_size: ClapGuiSize,
    pub preferred_size: ClapGuiSize,
    pub snap_step: u32,
}

impl ClapGuiHints {
    pub fn validate(&self) -> Result<(), ClapGuiError> {
        ClapGuiSize::new(self.min_size.width, self.min_size.height)?;
        ClapGuiSize::new(self.max_size.width, self.max_size.height)?;
        ClapGuiSize::new(self.preferred_size.width, self.preferred_size.height)?;
        if self.min_size.width > self.max_size.width || self.min_size.height > self.max_size.height
        {
            return Err(ClapGuiError::InvalidBoundsRange {
                min_width: self.min_size.width,
                min_height: self.min_size.height,
                max_width: self.max_size.width,
                max_height: self.max_size.height,
            });
        }
        if self.snap_step == 0 {
            return Err(ClapGuiError::InvalidStepSize {
                step: self.snap_step,
            });
        }
        if self.preserve_aspect_ratio && self.aspect_ratio.is_none() {
            return Err(ClapGuiError::InvalidAspectRatio {
                width: 0,
                height: 0,
            });
        }
        Ok(())
    }

    pub fn adjust_size(&self, requested: ClapGuiSize) -> Result<ClapGuiSize, ClapGuiError> {
        self.validate()?;
        if !self.can_resize {
            return Ok(self.preferred_size);
        }

        let mut width = requested
            .width
            .clamp(self.min_size.width, self.max_size.width);
        let mut height = requested
            .height
            .clamp(self.min_size.height, self.max_size.height);

        if self.snap_step > 1 {
            width = snap_to_step(
                width,
                self.snap_step,
                self.min_size.width,
                self.max_size.width,
            );
            height = snap_to_step(
                height,
                self.snap_step,
                self.min_size.height,
                self.max_size.height,
            );
        }

        if self.preserve_aspect_ratio {
            if let Some(ratio) = self.aspect_ratio {
                let target_ratio = ratio.as_f64();
                let candidate_from_width = (f64::from(width) / target_ratio).round();
                let candidate_from_height = (f64::from(height) * target_ratio).round();

                let h_from_w = clamp_dim_f64(candidate_from_width)
                    .clamp(self.min_size.height, self.max_size.height);
                let w_from_h = clamp_dim_f64(candidate_from_height)
                    .clamp(self.min_size.width, self.max_size.width);

                let err_w = (f64::from(h_from_w) - f64::from(height)).abs();
                let err_h = (f64::from(w_from_h) - f64::from(width)).abs();

                if err_w <= err_h {
                    let recomputed_w = (f64::from(h_from_w) * target_ratio).round();
                    let final_w =
                        clamp_dim_f64(recomputed_w).clamp(self.min_size.width, self.max_size.width);
                    width = final_w;
                    height = h_from_w;
                } else {
                    let recomputed_h = (f64::from(w_from_h) / target_ratio).round();
                    let final_h = clamp_dim_f64(recomputed_h)
                        .clamp(self.min_size.height, self.max_size.height);
                    width = w_from_h;
                    height = final_h;
                }
            }
        }

        ClapGuiSize::new(width, height)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScalePolicy {
    pub min_scale: f64,
    pub max_scale: f64,
    pub discrete_tiers_milli: BTreeSet<u32>,
    pub allow_fractional: bool,
    pub plugin_supports_set_scale: bool,
}

impl Default for ScalePolicy {
    fn default() -> Self {
        Self {
            min_scale: 0.5,
            max_scale: 4.0,
            discrete_tiers_milli: BTreeSet::new(),
            allow_fractional: true,
            plugin_supports_set_scale: true,
        }
    }
}

impl ScalePolicy {
    pub fn validate(&self) -> Result<(), ClapGuiError> {
        validate_scale(self.min_scale)?;
        validate_scale(self.max_scale)?;
        if self.min_scale > self.max_scale {
            return Err(ClapGuiError::InvalidScaleFactor {
                reason: String::from("最小缩放因子大于最大缩放因子"),
            });
        }
        for &tier in &self.discrete_tiers_milli {
            let val = f64::from(tier) / 1000.0;
            if validate_scale(val).is_err() {
                return Err(ClapGuiError::InvalidScaleTiers {
                    reason: format!("档位值 {tier} 毫倍超出有效范围"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleNegotiationResult {
    pub requested_scale: f64,
    pub effective_scale: f64,
    pub used_fallback_unity: bool,
    pub snapped_to_tier: bool,
    pub is_fractional: bool,
    pub called_plugin_set_scale: bool,
    pub note_zh: String,
}

pub fn negotiate_scale(
    api: ClapGuiApi,
    requested_scale: f64,
    policy: &ScalePolicy,
    plugin_accepted_set_scale: bool,
) -> Result<ScaleNegotiationResult, ClapGuiError> {
    policy.validate()?;
    validate_scale(requested_scale)?;

    let mut effective = requested_scale.clamp(policy.min_scale, policy.max_scale);
    let mut snapped_to_tier = false;

    if !policy.discrete_tiers_milli.is_empty() {
        let mut best_tier: Option<u32> = None;
        let mut best_dist = f64::INFINITY;
        for &tier in &policy.discrete_tiers_milli {
            let tier_f64 = f64::from(tier) / 1000.0;
            if tier_f64 + SCALE_EPSILON < policy.min_scale
                || tier_f64 - SCALE_EPSILON > policy.max_scale
            {
                continue;
            }
            let dist = (tier_f64 - effective).abs();
            if dist < best_dist {
                best_dist = dist;
                best_tier = Some(tier);
            }
        }
        if let Some(tier) = best_tier {
            let tier_f64 = f64::from(tier) / 1000.0;
            if (tier_f64 - effective).abs() > SCALE_EPSILON {
                snapped_to_tier = true;
            }
            effective = tier_f64;
        }
    } else if !policy.allow_fractional {
        let rounded = effective.round().clamp(policy.min_scale, policy.max_scale);
        if (rounded - effective).abs() > SCALE_EPSILON {
            snapped_to_tier = true;
        }
        effective = rounded;
    }

    let called_plugin_set_scale = api.prefers_set_scale_call() && policy.plugin_supports_set_scale;
    let mut used_fallback_unity = false;
    let note_zh = if !called_plugin_set_scale {
        String::from("宿主平台或插件策略无需主动调用缩放接口，沿用当前协商值")
    } else if !plugin_accepted_set_scale {
        used_fallback_unity = true;
        effective = 1.0;
        String::from("插件拒绝缩放因子变更，回退至 1.0 基准比例")
    } else if snapped_to_tier {
        String::from("缩放因子已按策略吸附至最近档位并由插件接受")
    } else {
        String::from("缩放因子协商完成并由插件接受")
    };

    let is_fractional = (effective - effective.round()).abs() > SCALE_EPSILON;

    Ok(ScaleNegotiationResult {
        requested_scale,
        effective_scale: effective,
        used_fallback_unity,
        snapped_to_tier,
        is_fractional,
        called_plugin_set_scale,
        note_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorProfile {
    pub monitor_id: String,
    pub scale_factor: f64,
    pub work_area: ClapGuiSize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceRecord {
    pub sequence: u64,
    pub reason: BounceReason,
    pub outcome: BounceOutcome,
    pub requested: ClapGuiSize,
    pub applied: ClapGuiSize,
    pub scale_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAuditReport {
    pub phase: GuiLifecyclePhase,
    pub api: ClapGuiApi,
    pub current_scale_milli: u32,
    pub current_logical_size: ClapGuiSize,
    pub current_physical_size: ClapGuiSize,
    pub bounce_count: usize,
    pub pending_resize: Option<ClapGuiSize>,
    pub outcome_counts: BTreeMap<BounceOutcome, u64>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct ClapGuiSession {
    api: ClapGuiApi,
    phase: GuiLifecyclePhase,
    hints: ClapGuiHints,
    scale_policy: ScalePolicy,
    preserve_mode: ScalePreserveMode,
    current_scale: f64,
    current_logical_size: ClapGuiSize,
    current_physical_size: ClapGuiSize,
    pending_resize: Option<ClapGuiSize>,
    max_bounce_depth: u32,
    active_bounce_depth: u32,
    next_sequence: u64,
    monitors: BTreeMap<String, MonitorProfile>,
    active_monitor_id: Option<String>,
    history: Vec<BounceRecord>,
}

impl ClapGuiSession {
    pub fn new(
        api: ClapGuiApi,
        hints: ClapGuiHints,
        scale_policy: ScalePolicy,
        preserve_mode: ScalePreserveMode,
    ) -> Result<Self, ClapGuiError> {
        hints.validate()?;
        scale_policy.validate()?;
        let initial_logical = hints.adjust_size(hints.preferred_size)?;
        let initial_physical = initial_logical.to_physical(1.0)?;
        Ok(Self {
            api,
            phase: GuiLifecyclePhase::Destroyed,
            hints,
            scale_policy,
            preserve_mode,
            current_scale: 1.0,
            current_logical_size: initial_logical,
            current_physical_size: initial_physical,
            pending_resize: None,
            max_bounce_depth: DEFAULT_MAX_BOUNCE_DEPTH,
            active_bounce_depth: 0,
            next_sequence: 1,
            monitors: BTreeMap::new(),
            active_monitor_id: None,
            history: Vec::new(),
        })
    }

    pub fn set_max_bounce_depth(&mut self, limit: u32) {
        self.max_bounce_depth = limit.max(1);
    }

    pub fn register_monitor(&mut self, profile: MonitorProfile) -> Result<(), ClapGuiError> {
        if profile.monitor_id.trim().is_empty() {
            return Err(ClapGuiError::EmptyMonitorId);
        }
        validate_scale(profile.scale_factor)?;
        ClapGuiSize::new(profile.work_area.width, profile.work_area.height)?;
        self.monitors.insert(profile.monitor_id.clone(), profile);
        Ok(())
    }

    pub fn create(&mut self) -> Result<(), ClapGuiError> {
        if self.phase != GuiLifecyclePhase::Destroyed {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("创建界面"),
            });
        }
        self.phase = GuiLifecyclePhase::CreatedHidden;
        Ok(())
    }

    pub fn show(&mut self) -> Result<Option<BounceRecord>, ClapGuiError> {
        if self.phase != GuiLifecyclePhase::CreatedHidden
            && self.phase != GuiLifecyclePhase::Suspended
        {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("显示界面"),
            });
        }
        self.phase = GuiLifecyclePhase::Visible;
        if let Some(pending) = self.pending_resize.take() {
            let rec = self.apply_resize_internal(pending, BounceReason::HostConstraintClamp)?;
            return Ok(Some(rec));
        }
        Ok(None)
    }

    pub fn hide(&mut self) -> Result<(), ClapGuiError> {
        if self.phase != GuiLifecyclePhase::Visible {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("隐藏界面"),
            });
        }
        self.phase = GuiLifecyclePhase::CreatedHidden;
        Ok(())
    }

    pub fn suspend(&mut self) -> Result<(), ClapGuiError> {
        if self.phase != GuiLifecyclePhase::Visible
            && self.phase != GuiLifecyclePhase::CreatedHidden
        {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("挂起界面"),
            });
        }
        self.phase = GuiLifecyclePhase::Suspended;
        Ok(())
    }

    pub fn destroy(&mut self) {
        self.phase = GuiLifecyclePhase::Destroyed;
        self.pending_resize = None;
        self.active_bounce_depth = 0;
    }

    pub fn update_hints(&mut self, new_hints: ClapGuiHints) -> Result<BounceRecord, ClapGuiError> {
        new_hints.validate()?;
        self.hints = new_hints;
        let current = self.current_logical_size;
        self.apply_resize_internal(current, BounceReason::HintsChanged)
    }

    pub fn request_resize(
        &mut self,
        requested: ClapGuiSize,
        reason: BounceReason,
    ) -> Result<BounceRecord, ClapGuiError> {
        ClapGuiSize::new(requested.width, requested.height)?;
        if self.phase == GuiLifecyclePhase::Destroyed {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("请求调整大小"),
            });
        }
        if !self.hints.can_resize && reason == BounceReason::UserDrag {
            return Err(ClapGuiError::ResizeNotSupported);
        }
        if self.phase == GuiLifecyclePhase::CreatedHidden
            || self.phase == GuiLifecyclePhase::Suspended
        {
            self.pending_resize = Some(requested);
            let record = self.push_record(
                reason,
                BounceOutcome::DeferredUntilVisible,
                requested,
                self.current_logical_size,
            );
            return Ok(record);
        }
        self.apply_resize_internal(requested, reason)
    }

    pub fn trigger_bounce_step(
        &mut self,
        plugin_proposed: ClapGuiSize,
    ) -> Result<BounceRecord, ClapGuiError> {
        if self.phase != GuiLifecyclePhase::Visible {
            return Err(ClapGuiError::InvalidPhaseTransition {
                from: String::from(self.phase.label_zh()),
                action: String::from("回弹协商"),
            });
        }
        self.active_bounce_depth = self.active_bounce_depth.saturating_add(1);
        if self.active_bounce_depth > self.max_bounce_depth {
            let depth = self.active_bounce_depth;
            let limit = self.max_bounce_depth;
            self.active_bounce_depth = 0;
            let _ = self.push_record(
                BounceReason::PluginRequest,
                BounceOutcome::RevertedLastConfirmed,
                plugin_proposed,
                self.current_logical_size,
            );
            return Err(ClapGuiError::BounceLoopDetected { depth, limit });
        }
        let record = self.apply_resize_internal(plugin_proposed, BounceReason::PluginRequest)?;
        if record.outcome == BounceOutcome::Accepted
            || record.outcome == BounceOutcome::IgnoredNoChange
        {
            self.active_bounce_depth = 0;
        }
        Ok(record)
    }

    pub fn switch_monitor(
        &mut self,
        monitor_id: &str,
        plugin_accepted_set_scale: bool,
    ) -> Result<ScaleNegotiationResult, ClapGuiError> {
        let profile = self.monitors.get(monitor_id).cloned().ok_or_else(|| {
            ClapGuiError::MonitorNotFound {
                monitor_id: String::from(monitor_id),
            }
        })?;
        let negotiation = negotiate_scale(
            self.api,
            profile.scale_factor,
            &self.scale_policy,
            plugin_accepted_set_scale,
        )?;
        self.active_monitor_id = Some(profile.monitor_id);
        let old_physical = self.current_physical_size;
        self.current_scale = negotiation.effective_scale;

        let target_logical = match self.preserve_mode {
            ScalePreserveMode::PreserveLogicalSize => self.current_logical_size,
            ScalePreserveMode::PreservePhysicalSize => {
                old_physical.to_logical(self.current_scale)?
            }
        };
        let clamped_to_monitor = ClapGuiSize::new(
            target_logical.width.min(profile.work_area.width),
            target_logical.height.min(profile.work_area.height),
        )?;
        let adjusted = self.hints.adjust_size(clamped_to_monitor)?;
        self.current_logical_size = adjusted;
        self.current_physical_size = adjusted.to_physical(self.current_scale)?;
        let outcome = if adjusted == target_logical {
            BounceOutcome::Accepted
        } else {
            BounceOutcome::ClampedToHints
        };
        let _ = self.push_record(
            BounceReason::MonitorDpiChange,
            outcome,
            target_logical,
            adjusted,
        );
        Ok(negotiation)
    }

    pub fn audit_report(&self) -> SessionAuditReport {
        let mut outcome_counts: BTreeMap<BounceOutcome, u64> = BTreeMap::new();
        for rec in &self.history {
            let entry = outcome_counts.entry(rec.outcome).or_insert(0);
            *entry = entry.saturating_add(1);
        }
        let scale_milli = scale_to_milli(self.current_scale);
        let mut hasher = FNV_OFFSET_BASIS;
        hasher = fnv_update_u64(hasher, self.phase as u64);
        hasher = fnv_update_u64(hasher, self.api as u64);
        hasher = fnv_update_u64(hasher, u64::from(scale_milli));
        hasher = fnv_update_u64(hasher, u64::from(self.current_logical_size.width));
        hasher = fnv_update_u64(hasher, u64::from(self.current_logical_size.height));
        hasher = fnv_update_u64(hasher, u64::from(self.current_physical_size.width));
        hasher = fnv_update_u64(hasher, u64::from(self.current_physical_size.height));
        hasher = fnv_update_u64(hasher, self.history.len() as u64);

        SessionAuditReport {
            phase: self.phase,
            api: self.api,
            current_scale_milli: scale_milli,
            current_logical_size: self.current_logical_size,
            current_physical_size: self.current_physical_size,
            bounce_count: self.history.len(),
            pending_resize: self.pending_resize,
            outcome_counts,
            fingerprint_fnv1a64: hasher,
        }
    }

    fn apply_resize_internal(
        &mut self,
        requested: ClapGuiSize,
        reason: BounceReason,
    ) -> Result<BounceRecord, ClapGuiError> {
        let adjusted = self.hints.adjust_size(requested)?;
        let outcome = if adjusted == self.current_logical_size && requested == adjusted {
            BounceOutcome::IgnoredNoChange
        } else if adjusted == requested {
            BounceOutcome::Accepted
        } else {
            BounceOutcome::ClampedToHints
        };
        self.current_logical_size = adjusted;
        self.current_physical_size = adjusted.to_physical(self.current_scale)?;
        let record = self.push_record(reason, outcome, requested, adjusted);
        Ok(record)
    }

    fn push_record(
        &mut self,
        reason: BounceReason,
        outcome: BounceOutcome,
        requested: ClapGuiSize,
        applied: ClapGuiSize,
    ) -> BounceRecord {
        let record = BounceRecord {
            sequence: self.next_sequence,
            reason,
            outcome,
            requested,
            applied,
            scale_milli: scale_to_milli(self.current_scale),
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.history.push(record.clone());
        record
    }
}

fn validate_scale(scale: f64) -> Result<(), ClapGuiError> {
    if !scale.is_finite() {
        return Err(ClapGuiError::InvalidScaleFactor {
            reason: String::from("缩放因子必须为有限数值"),
        });
    }
    if !(MIN_VALID_SCALE..=MAX_VALID_SCALE).contains(&scale) {
        return Err(ClapGuiError::InvalidScaleFactor {
            reason: format!("缩放因子 {scale} 超出有效范围 {MIN_VALID_SCALE}..={MAX_VALID_SCALE}"),
        });
    }
    Ok(())
}

fn clamp_dim_f64(value: f64) -> u32 {
    if !value.is_finite() || value < f64::from(MIN_WINDOW_DIM) {
        return MIN_WINDOW_DIM;
    }
    if value > f64::from(MAX_WINDOW_DIM) {
        return MAX_WINDOW_DIM;
    }
    value as u32
}

fn snap_to_step(value: u32, step: u32, min_val: u32, max_val: u32) -> u32 {
    let rem = value % step;
    let snapped = if rem * 2 >= step {
        value.saturating_add(step - rem)
    } else {
        value.saturating_sub(rem)
    };
    snapped.clamp(min_val, max_val)
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

fn scale_to_milli(scale: f64) -> u32 {
    (scale * 1000.0).round().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
