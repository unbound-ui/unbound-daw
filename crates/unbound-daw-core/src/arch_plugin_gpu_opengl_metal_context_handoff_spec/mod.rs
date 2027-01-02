use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_HOST_REFRESH_HZ: u32 = 60;
const DEFAULT_HOST_RESERVED_US: u64 = 5_000;
const DEFAULT_TOTAL_GPU_BUDGET_US: u64 = 16_666;
const DEFAULT_FOCUSED_FPS_CAP: u32 = 60;
const DEFAULT_UNFOCUSED_FPS_CAP: u32 = 30;
const DEFAULT_BACKGROUND_METER_FPS_CAP: u32 = 15;
const DEFAULT_OVERRUN_THRESHOLD: u32 = 3;
const DEFAULT_CLEAN_RECOVERY_FRAMES: u32 = 8;
const DEFAULT_MAX_RECOVERIES_IN_WINDOW: u32 = 3;
const DEFAULT_RECOVERY_WINDOW_MS: u64 = 60_000;
const DEFAULT_BASE_BACKOFF_MS: u64 = 250;
const DEFAULT_MAX_BACKOFF_MS: u64 = 8_000;
const MIN_PLUGIN_BUDGET_US: u64 = 500;
const MAX_FPS_LIMIT: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SyncFenceToken {
    pub epoch: u64,
    pub sequence: u64,
}

impl SyncFenceToken {
    pub fn initial(epoch: u64) -> Self {
        Self { epoch, sequence: 0 }
    }

    pub fn next_sequence(self) -> Self {
        Self {
            epoch: self.epoch,
            sequence: self.sequence.saturating_add(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GpuBackendKind {
    OpenGlCore,
    OpenGlCompat,
    Metal,
    Vulkan,
    SoftwareFallback,
}

impl GpuBackendKind {
    pub fn requires_single_thread_affinity(self) -> bool {
        matches!(self, Self::OpenGlCore | Self::OpenGlCompat)
    }

    pub fn supports_shared_host_device(self) -> bool {
        matches!(self, Self::Metal | Self::Vulkan)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::OpenGlCore => "OpenGL Core",
            Self::OpenGlCompat => "OpenGL Compat",
            Self::Metal => "Metal",
            Self::Vulkan => "Vulkan",
            Self::SoftwareFallback => "软件光栅回退",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformSurfaceHandleKind {
    Win32Hwnd,
    MacOsNsView,
    MacOsCaMetalLayer,
    LinuxX11Window,
    LinuxWaylandSubsurface,
    SharedTextureHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorSpaceKind {
    Srgb,
    DisplayP3,
    ExtendedLinearSrgb,
    Rec2020Pq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PixelFormatKind {
    Bgra8Unorm,
    Rgba8Unorm,
    Rgba16Float,
    Rgb10A2Unorm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContextIsolationMode {
    OutOfProcessSharedSurface,
    InProcessDedicatedContext,
    SharedHostDeviceIsolatedQueue,
    SoftwareBlitFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandoffPhase {
    Unbound,
    Preparing,
    PluginActive,
    Quiescing,
    HandingOff,
    HostCompositing,
    Suspended,
    DeviceLost,
    Recovering,
    Quarantined,
    Destroyed,
}

impl HandoffPhase {
    pub fn can_transition_to(self, target: Self) -> bool {
        match (self, target) {
            (Self::Unbound, Self::Preparing)
            | (Self::Unbound, Self::Destroyed)
            | (Self::Preparing, Self::PluginActive)
            | (Self::Preparing, Self::DeviceLost)
            | (Self::Preparing, Self::Destroyed)
            | (Self::PluginActive, Self::Quiescing)
            | (Self::PluginActive, Self::Suspended)
            | (Self::PluginActive, Self::DeviceLost)
            | (Self::PluginActive, Self::Destroyed)
            | (Self::Quiescing, Self::HandingOff)
            | (Self::Quiescing, Self::DeviceLost)
            | (Self::Quiescing, Self::Destroyed)
            | (Self::HandingOff, Self::HostCompositing)
            | (Self::HandingOff, Self::DeviceLost)
            | (Self::HandingOff, Self::Destroyed)
            | (Self::HostCompositing, Self::PluginActive)
            | (Self::HostCompositing, Self::Suspended)
            | (Self::HostCompositing, Self::DeviceLost)
            | (Self::HostCompositing, Self::Destroyed)
            | (Self::Suspended, Self::PluginActive)
            | (Self::Suspended, Self::DeviceLost)
            | (Self::Suspended, Self::Destroyed)
            | (Self::DeviceLost, Self::Recovering)
            | (Self::DeviceLost, Self::Quarantined)
            | (Self::DeviceLost, Self::Destroyed)
            | (Self::Recovering, Self::PluginActive)
            | (Self::Recovering, Self::DeviceLost)
            | (Self::Recovering, Self::Quarantined)
            | (Self::Recovering, Self::Destroyed)
            | (Self::Quarantined, Self::Destroyed) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ContextOwner {
    Unassigned,
    PluginUiThread,
    HostCompositor,
    RecoveryController,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceLostReason {
    WindowsTdrTimeout,
    MetalCommandBufferHang,
    VulkanDeviceLost,
    OpenGlContextInvalidated,
    DisplayReconfiguration,
    DriverUpdateOrReset,
    OutOfDeviceMemory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryAction {
    RecreateSurfaceOnly,
    RecreateContextAndSurface,
    DegradeToSoftwareFallback,
    QuarantinePluginEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowVisibilityState {
    Focused,
    VisibleUnfocused,
    BackgroundMeterOnly,
    OccludedOrMinimized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThrottleTier {
    Normal,
    ThrottledHalf,
    ThrottledQuarter,
    StaticSnapshot,
}

impl ThrottleTier {
    pub fn step_down(self) -> Self {
        match self {
            Self::Normal => Self::ThrottledHalf,
            Self::ThrottledHalf => Self::ThrottledQuarter,
            Self::ThrottledQuarter => Self::StaticSnapshot,
            Self::StaticSnapshot => Self::StaticSnapshot,
        }
    }

    pub fn step_up(self) -> Self {
        match self {
            Self::Normal => Self::Normal,
            Self::ThrottledHalf => Self::Normal,
            Self::ThrottledQuarter => Self::ThrottledHalf,
            Self::StaticSnapshot => Self::ThrottledQuarter,
        }
    }

    pub fn apply_to_fps(self, base_fps: u32) -> u32 {
        if base_fps == 0 {
            return 0;
        }
        match self {
            Self::Normal => base_fps,
            Self::ThrottledHalf => (base_fps / 2).max(1),
            Self::ThrottledQuarter => (base_fps / 4).max(1),
            Self::StaticSnapshot => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePacingDecision {
    Accept {
        effective_fps_cap: u32,
        throttle_tier: ThrottleTier,
        overrun_detected: bool,
    },
    DropRateLimited {
        next_allowed_ms: u64,
        effective_fps_cap: u32,
    },
    DropSuspended,
    DropNotRenderable {
        phase: HandoffPhase,
    },
    DropQuarantined,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceDescriptor {
    pub width: u32,
    pub height: u32,
    pub scale_factor_milli: u32,
    pub handle_kind: PlatformSurfaceHandleKind,
    pub color_space: ColorSpaceKind,
    pub pixel_format: PixelFormatKind,
}

impl SurfaceDescriptor {
    pub fn validate(&self, backend: GpuBackendKind) -> Result<(), GpuHandoffError> {
        if self.width == 0 || self.height == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "渲染表面宽高必须大于零".to_string(),
            ));
        }
        if self.scale_factor_milli < 500 || self.scale_factor_milli > 8_000 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "渲染表面缩放倍率超出合法范围（500 至 8000 毫倍）".to_string(),
            ));
        }
        if backend == GpuBackendKind::Metal
            && !matches!(
                self.handle_kind,
                PlatformSurfaceHandleKind::MacOsNsView
                    | PlatformSurfaceHandleKind::MacOsCaMetalLayer
                    | PlatformSurfaceHandleKind::SharedTextureHandle
            )
        {
            return Err(GpuHandoffError::IncompatibleBackendSurface {
                backend,
                handle_kind: self.handle_kind,
            });
        }
        if backend == GpuBackendKind::OpenGlCompat
            && self.handle_kind == PlatformSurfaceHandleKind::MacOsCaMetalLayer
        {
            return Err(GpuHandoffError::IncompatibleBackendSurface {
                backend,
                handle_kind: self.handle_kind,
            });
        }
        if matches!(
            self.color_space,
            ColorSpaceKind::ExtendedLinearSrgb | ColorSpaceKind::Rec2020Pq
        ) && !matches!(
            self.pixel_format,
            PixelFormatKind::Rgba16Float | PixelFormatKind::Rgb10A2Unorm
        ) {
            return Err(GpuHandoffError::InvalidConfiguration(
                "广色域或高动态范围色彩空间需要 10 位或 16 位浮点像素格式".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub max_recoveries_in_window: u32,
    pub sliding_window_ms: u64,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub allow_software_fallback: bool,
    pub require_non_blocking_audio_invariant: bool,
}

impl Default for RecoveryPolicy {
    fn default() -> Self {
        Self {
            max_recoveries_in_window: DEFAULT_MAX_RECOVERIES_IN_WINDOW,
            sliding_window_ms: DEFAULT_RECOVERY_WINDOW_MS,
            base_backoff_ms: DEFAULT_BASE_BACKOFF_MS,
            max_backoff_ms: DEFAULT_MAX_BACKOFF_MS,
            allow_software_fallback: true,
            require_non_blocking_audio_invariant: true,
        }
    }
}

impl RecoveryPolicy {
    pub fn validate(&self) -> Result<(), GpuHandoffError> {
        if self.max_recoveries_in_window == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "恢复窗口内允许的最大恢复次数必须大于零".to_string(),
            ));
        }
        if self.sliding_window_ms == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "丢设备滑动统计窗口时长必须大于零".to_string(),
            ));
        }
        if self.base_backoff_ms == 0 || self.max_backoff_ms < self.base_backoff_ms {
            return Err(GpuHandoffError::InvalidConfiguration(
                "退避时间配置非法：基础退避需大于零且最大退避不得小于基础退避".to_string(),
            ));
        }
        Ok(())
    }

    pub fn compute_backoff_ms(&self, attempt_number: u32) -> u64 {
        let shift = attempt_number.saturating_sub(1).min(16);
        let factor = 1_u64.checked_shl(shift).map_or(u64::MAX, |v| v);
        self.base_backoff_ms
            .saturating_mul(factor)
            .min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameRatePolicy {
    pub focused_fps_cap: u32,
    pub unfocused_fps_cap: u32,
    pub background_meter_fps_cap: u32,
    pub overrun_strikes_to_throttle: u32,
    pub clean_frames_to_step_up: u32,
}

impl Default for FrameRatePolicy {
    fn default() -> Self {
        Self {
            focused_fps_cap: DEFAULT_FOCUSED_FPS_CAP,
            unfocused_fps_cap: DEFAULT_UNFOCUSED_FPS_CAP,
            background_meter_fps_cap: DEFAULT_BACKGROUND_METER_FPS_CAP,
            overrun_strikes_to_throttle: DEFAULT_OVERRUN_THRESHOLD,
            clean_frames_to_step_up: DEFAULT_CLEAN_RECOVERY_FRAMES,
        }
    }
}

impl FrameRatePolicy {
    pub fn validate(&self, host_refresh_hz: u32) -> Result<(), GpuHandoffError> {
        if host_refresh_hz == 0 || host_refresh_hz > MAX_FPS_LIMIT {
            return Err(GpuHandoffError::InvalidConfiguration(
                "宿主刷新率超出合法范围（1 至 240 赫兹）".to_string(),
            ));
        }
        if self.focused_fps_cap == 0 || self.focused_fps_cap > host_refresh_hz {
            return Err(GpuHandoffError::InvalidConfiguration(
                "聚焦窗口帧率上限必须大于零且不得超过宿主刷新率".to_string(),
            ));
        }
        if self.unfocused_fps_cap == 0 || self.unfocused_fps_cap > self.focused_fps_cap {
            return Err(GpuHandoffError::InvalidConfiguration(
                "非聚焦窗口帧率上限必须大于零且不得高于聚焦帧率上限".to_string(),
            ));
        }
        if self.background_meter_fps_cap == 0
            || self.background_meter_fps_cap > self.unfocused_fps_cap
        {
            return Err(GpuHandoffError::InvalidConfiguration(
                "后台电平表帧率上限必须大于零且不得高于非聚焦帧率上限".to_string(),
            ));
        }
        if self.overrun_strikes_to_throttle == 0 || self.clean_frames_to_step_up == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "帧超时降档与恢复计数阈值均必须大于零".to_string(),
            ));
        }
        Ok(())
    }

    pub fn base_fps_for_visibility(&self, visibility: WindowVisibilityState) -> u32 {
        match visibility {
            WindowVisibilityState::Focused => self.focused_fps_cap,
            WindowVisibilityState::VisibleUnfocused => self.unfocused_fps_cap,
            WindowVisibilityState::BackgroundMeterOnly => self.background_meter_fps_cap,
            WindowVisibilityState::OccludedOrMinimized => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostGpuBudgetConfig {
    pub host_refresh_hz: u32,
    pub total_frame_gpu_budget_us: u64,
    pub host_reserved_gpu_us: u64,
}

impl Default for HostGpuBudgetConfig {
    fn default() -> Self {
        Self {
            host_refresh_hz: DEFAULT_HOST_REFRESH_HZ,
            total_frame_gpu_budget_us: DEFAULT_TOTAL_GPU_BUDGET_US,
            host_reserved_gpu_us: DEFAULT_HOST_RESERVED_US,
        }
    }
}

impl HostGpuBudgetConfig {
    pub fn validate(&self) -> Result<(), GpuHandoffError> {
        if self.host_refresh_hz == 0 || self.host_refresh_hz > MAX_FPS_LIMIT {
            return Err(GpuHandoffError::InvalidConfiguration(
                "宿主刷新率必须位于 1 至 240 赫兹之间".to_string(),
            ));
        }
        if self.total_frame_gpu_budget_us == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "宿主单帧图形总预算必须大于零微秒".to_string(),
            ));
        }
        if self.host_reserved_gpu_us >= self.total_frame_gpu_budget_us {
            return Err(GpuHandoffError::InvalidConfiguration(
                "宿主保留图形预算必须严格小于单帧图形总预算".to_string(),
            ));
        }
        Ok(())
    }

    pub fn available_plugin_pool_us(&self) -> u64 {
        self.total_frame_gpu_budget_us
            .saturating_sub(self.host_reserved_gpu_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginGpuRegistration {
    pub plugin_id: PluginInstanceId,
    pub plugin_label: String,
    pub backend: GpuBackendKind,
    pub isolation_mode: ContextIsolationMode,
    pub surface: SurfaceDescriptor,
    pub recovery_policy: RecoveryPolicy,
    pub frame_rate_policy: FrameRatePolicy,
    pub visibility: WindowVisibilityState,
    pub priority_weight: u32,
}

impl PluginGpuRegistration {
    pub fn validate(&self, host_refresh_hz: u32) -> Result<(), GpuHandoffError> {
        if self.plugin_label.trim().is_empty() {
            return Err(GpuHandoffError::InvalidConfiguration(
                "插件标识名称不能为空".to_string(),
            ));
        }
        if self.priority_weight == 0 || self.priority_weight > 100 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "插件渲染预算权重必须位于 1 至 100 之间".to_string(),
            ));
        }
        if self.isolation_mode == ContextIsolationMode::SharedHostDeviceIsolatedQueue
            && !self.backend.supports_shared_host_device()
        {
            return Err(GpuHandoffError::InvalidConfiguration(
                "当前图形后端不支持与宿主共享逻辑设备隔离队列模式".to_string(),
            ));
        }
        if self.backend == GpuBackendKind::SoftwareFallback
            && self.isolation_mode != ContextIsolationMode::SoftwareBlitFallback
        {
            return Err(GpuHandoffError::InvalidConfiguration(
                "软件光栅回退后端必须搭配软件位图回退隔离模式".to_string(),
            ));
        }
        self.surface.validate(self.backend)?;
        self.recovery_policy.validate()?;
        self.frame_rate_policy.validate(host_refresh_hz)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffTicket {
    pub plugin_id: PluginInstanceId,
    pub epoch: u64,
    pub fence_token: SyncFenceToken,
    pub requested_at_ms: u64,
    pub requires_thread_release: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub plugin_id: PluginInstanceId,
    pub reason: DeviceLostReason,
    pub action: RecoveryAction,
    pub fault_count_in_window: u32,
    pub backoff_delay_ms: u64,
    pub next_epoch: u64,
    pub target_backend: GpuBackendKind,
    pub target_isolation: ContextIsolationMode,
    pub audio_dsp_uninterrupted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSubmission {
    pub timestamp_ms: u64,
    pub render_duration_us: u64,
    pub fence_token: SyncFenceToken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FramePacingMetrics {
    pub accepted_frames: u64,
    pub dropped_rate_limited: u64,
    pub dropped_suspended: u64,
    pub dropped_not_renderable: u64,
    pub dropped_quarantined: u64,
    pub overrun_count: u64,
    pub peak_render_us: u64,
    pub last_accepted_ms: Option<u64>,
    pub effective_fps_cap: u32,
    pub throttle_tier: ThrottleTier,
}

impl FramePacingMetrics {
    fn new(initial_fps_cap: u32) -> Self {
        Self {
            accepted_frames: 0,
            dropped_rate_limited: 0,
            dropped_suspended: 0,
            dropped_not_renderable: 0,
            dropped_quarantined: 0,
            overrun_count: 0,
            peak_render_us: 0,
            last_accepted_ms: None,
            effective_fps_cap: initial_fps_cap,
            throttle_tier: ThrottleTier::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffAuditEntry {
    pub plugin_id: PluginInstanceId,
    pub timestamp_ms: u64,
    pub from_phase: HandoffPhase,
    pub to_phase: HandoffPhase,
    pub epoch: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginContextSnapshot {
    pub plugin_id: PluginInstanceId,
    pub plugin_label: String,
    pub backend: GpuBackendKind,
    pub isolation_mode: ContextIsolationMode,
    pub phase: HandoffPhase,
    pub owner: ContextOwner,
    pub epoch: u64,
    pub active_fence: SyncFenceToken,
    pub bound_thread_id: Option<u64>,
    pub visibility: WindowVisibilityState,
    pub allocated_gpu_budget_us: u64,
    pub fault_count_in_window: u32,
    pub metrics: FramePacingMetrics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorDiagnostics {
    pub total_plugins: usize,
    pub active_rendering_plugins: usize,
    pub recovering_plugins: usize,
    pub quarantined_plugins: usize,
    pub software_fallback_plugins: usize,
    pub total_allocated_plugin_budget_us: u64,
    pub host_reserved_gpu_us: u64,
    pub plugin_snapshots: BTreeMap<PluginInstanceId, PluginContextSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuHandoffError {
    InvalidConfiguration(String),
    IncompatibleBackendSurface {
        backend: GpuBackendKind,
        handle_kind: PlatformSurfaceHandleKind,
    },
    DuplicatePlugin(PluginInstanceId),
    PluginNotFound(PluginInstanceId),
    IllegalPhaseTransition {
        plugin_id: PluginInstanceId,
        from: HandoffPhase,
        to: HandoffPhase,
    },
    ThreadAffinityViolation {
        plugin_id: PluginInstanceId,
        bound_thread_id: u64,
        caller_thread_id: u64,
    },
    ContextStillBoundOnThread {
        plugin_id: PluginInstanceId,
        bound_thread_id: u64,
    },
    FenceTokenMismatch {
        plugin_id: PluginInstanceId,
        required: SyncFenceToken,
        actual: SyncFenceToken,
    },
    NoPendingHandoffTicket(PluginInstanceId),
    BackoffNotElapsed {
        plugin_id: PluginInstanceId,
        earliest_retry_ms: u64,
        now_ms: u64,
    },
    AudioThreadBlockingForbidden(PluginInstanceId),
    NonMonotonicTimestamp {
        plugin_id: PluginInstanceId,
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for GpuHandoffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration(msg) => write!(f, "配置校验失败：{msg}"),
            Self::IncompatibleBackendSurface {
                backend,
                handle_kind,
            } => write!(
                f,
                "图形后端 {} 与表面句柄类型 {:?} 不兼容",
                backend.display_name(),
                handle_kind
            ),
            Self::DuplicatePlugin(id) => {
                write!(f, "插件实例 {} 已注册，禁止重复登记渲染上下文", id.0)
            }
            Self::PluginNotFound(id) => {
                write!(f, "未找到插件实例 {} 对应的图形渲染上下文", id.0)
            }
            Self::IllegalPhaseTransition {
                plugin_id,
                from,
                to,
            } => write!(
                f,
                "插件实例 {} 状态迁移非法：不允许从 {:?} 直接切换到 {:?}",
                plugin_id.0, from, to
            ),
            Self::ThreadAffinityViolation {
                plugin_id,
                bound_thread_id,
                caller_thread_id,
            } => write!(
                f,
                "插件实例 {} 违反单线程上下文亲和性：已绑定线程 {}，调用方线程 {}",
                plugin_id.0, bound_thread_id, caller_thread_id
            ),
            Self::ContextStillBoundOnThread {
                plugin_id,
                bound_thread_id,
            } => write!(
                f,
                "插件实例 {} 的图形上下文仍绑定在线程 {}，必须先解绑后才能交接",
                plugin_id.0, bound_thread_id
            ),
            Self::FenceTokenMismatch {
                plugin_id,
                required,
                actual,
            } => write!(
                f,
                "插件实例 {} 同步栅栏令牌不匹配：要求代际 {} 序号 {}，实际代际 {} 序号 {}",
                plugin_id.0, required.epoch, required.sequence, actual.epoch, actual.sequence
            ),
            Self::NoPendingHandoffTicket(id) => {
                write!(f, "插件实例 {} 当前不存在待完成的安全交接票据", id.0)
            }
            Self::BackoffNotElapsed {
                plugin_id,
                earliest_retry_ms,
                now_ms,
            } => write!(
                f,
                "插件实例 {} 尚未到达丢设备恢复退避时间：最早允许 {} 毫秒，当前 {} 毫秒",
                plugin_id.0, earliest_retry_ms, now_ms
            ),
            Self::AudioThreadBlockingForbidden(id) => write!(
                f,
                "插件实例 {} 违反实时音频非阻塞红线：禁止在丢设备恢复期间阻塞音频线程",
                id.0
            ),
            Self::NonMonotonicTimestamp {
                plugin_id,
                previous_ms,
                current_ms,
            } => write!(
                f,
                "插件实例 {} 提交了非单调时间戳：前序 {} 毫秒，当前 {} 毫秒",
                plugin_id.0, previous_ms, current_ms
            ),
        }
    }
}

impl std::error::Error for GpuHandoffError {}

struct PluginContextRecord {
    plugin_id: PluginInstanceId,
    plugin_label: String,
    backend: GpuBackendKind,
    isolation_mode: ContextIsolationMode,
    surface: SurfaceDescriptor,
    recovery_policy: RecoveryPolicy,
    frame_rate_policy: FrameRatePolicy,
    visibility: WindowVisibilityState,
    priority_weight: u32,
    phase: HandoffPhase,
    owner: ContextOwner,
    epoch: u64,
    active_fence: SyncFenceToken,
    pending_ticket: Option<HandoffTicket>,
    bound_thread_id: Option<u64>,
    allocated_gpu_budget_us: u64,
    fault_timestamps_ms: Vec<u64>,
    pending_recovery: Option<PendingRecoveryState>,
    consecutive_overruns: u32,
    consecutive_clean_frames: u32,
    last_observed_ms: Option<u64>,
    metrics: FramePacingMetrics,
}

struct PendingRecoveryState {
    plan: RecoveryPlan,
    earliest_complete_ms: u64,
}

impl PluginContextRecord {
    fn prune_fault_window(&mut self, now_ms: u64) {
        let cutoff = now_ms.saturating_sub(self.recovery_policy.sliding_window_ms);
        self.fault_timestamps_ms.retain(|&ts| ts >= cutoff);
    }

    fn effective_fps_cap(&self) -> u32 {
        let base = self
            .frame_rate_policy
            .base_fps_for_visibility(self.visibility);
        self.metrics.throttle_tier.apply_to_fps(base)
    }

    fn to_snapshot(&self) -> PluginContextSnapshot {
        let mut metrics = self.metrics.clone();
        metrics.effective_fps_cap = self.effective_fps_cap();
        PluginContextSnapshot {
            plugin_id: self.plugin_id,
            plugin_label: self.plugin_label.clone(),
            backend: self.backend,
            isolation_mode: self.isolation_mode,
            phase: self.phase,
            owner: self.owner,
            epoch: self.epoch,
            active_fence: self.active_fence,
            bound_thread_id: self.bound_thread_id,
            visibility: self.visibility,
            allocated_gpu_budget_us: self.allocated_gpu_budget_us,
            fault_count_in_window: self.fault_timestamps_ms.len() as u32,
            metrics,
        }
    }
}

pub struct PluginGpuHandoffCoordinator {
    budget_config: HostGpuBudgetConfig,
    records: BTreeMap<PluginInstanceId, PluginContextRecord>,
    audit_log: Vec<HandoffAuditEntry>,
    max_audit_entries: usize,
}

impl PluginGpuHandoffCoordinator {
    pub fn new(
        budget_config: HostGpuBudgetConfig,
        max_audit_entries: usize,
    ) -> Result<Self, GpuHandoffError> {
        budget_config.validate()?;
        if max_audit_entries == 0 {
            return Err(GpuHandoffError::InvalidConfiguration(
                "审计日志容量上限必须大于零".to_string(),
            ));
        }
        Ok(Self {
            budget_config,
            records: BTreeMap::new(),
            audit_log: Vec::new(),
            max_audit_entries,
        })
    }

    pub fn host_budget_config(&self) -> &HostGpuBudgetConfig {
        &self.budget_config
    }

    pub fn audit_entries(&self) -> &[HandoffAuditEntry] {
        &self.audit_log
    }

    pub fn register_plugin(
        &mut self,
        registration: PluginGpuRegistration,
        now_ms: u64,
    ) -> Result<PluginContextSnapshot, GpuHandoffError> {
        registration.validate(self.budget_config.host_refresh_hz)?;
        if self.records.contains_key(&registration.plugin_id) {
            return Err(GpuHandoffError::DuplicatePlugin(registration.plugin_id));
        }
        let initial_fps = registration
            .frame_rate_policy
            .base_fps_for_visibility(registration.visibility);
        let plugin_id = registration.plugin_id;
        let record = PluginContextRecord {
            plugin_id,
            plugin_label: registration.plugin_label,
            backend: registration.backend,
            isolation_mode: registration.isolation_mode,
            surface: registration.surface,
            recovery_policy: registration.recovery_policy,
            frame_rate_policy: registration.frame_rate_policy,
            visibility: registration.visibility,
            priority_weight: registration.priority_weight,
            phase: HandoffPhase::Unbound,
            owner: ContextOwner::Unassigned,
            epoch: 1,
            active_fence: SyncFenceToken::initial(1),
            pending_ticket: None,
            bound_thread_id: None,
            allocated_gpu_budget_us: MIN_PLUGIN_BUDGET_US,
            fault_timestamps_ms: Vec::new(),
            pending_recovery: None,
            consecutive_overruns: 0,
            consecutive_clean_frames: 0,
            last_observed_ms: Some(now_ms),
            metrics: FramePacingMetrics::new(initial_fps),
        };
        self.records.insert(plugin_id, record);
        self.rebalance_gpu_budgets();
        self.record_audit(
            plugin_id,
            now_ms,
            HandoffPhase::Unbound,
            HandoffPhase::Unbound,
            1,
            "完成插件图形上下文规格登记".to_string(),
        );
        self.snapshot_plugin(plugin_id)
    }

    pub fn begin_prepare(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<HandoffPhase, GpuHandoffError> {
        self.transition_phase(
            plugin_id,
            HandoffPhase::Preparing,
            ContextOwner::HostCompositor,
            now_ms,
            "开始初始化渲染表面与上下文隔离域".to_string(),
        )
    }

    pub fn complete_prepare(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<SyncFenceToken, GpuHandoffError> {
        self.transition_phase(
            plugin_id,
            HandoffPhase::PluginActive,
            ContextOwner::PluginUiThread,
            now_ms,
            "表面就绪，移交插件界面线程进入活跃渲染态".to_string(),
        )?;
        self.rebalance_gpu_budgets();
        let rec = self
            .records
            .get(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        Ok(rec.active_fence)
    }

    pub fn acquire_plugin_context(
        &mut self,
        plugin_id: PluginInstanceId,
        thread_id: u64,
    ) -> Result<(), GpuHandoffError> {
        let rec = self
            .records
            .get_mut(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        if rec.phase != HandoffPhase::PluginActive {
            return Err(GpuHandoffError::IllegalPhaseTransition {
                plugin_id,
                from: rec.phase,
                to: HandoffPhase::PluginActive,
            });
        }
        if rec.backend.requires_single_thread_affinity() {
            if let Some(bound) = rec.bound_thread_id {
                if bound != thread_id {
                    return Err(GpuHandoffError::ThreadAffinityViolation {
                        plugin_id,
                        bound_thread_id: bound,
                        caller_thread_id: thread_id,
                    });
                }
            }
            rec.bound_thread_id = Some(thread_id);
        }
        Ok(())
    }

    pub fn release_plugin_context(
        &mut self,
        plugin_id: PluginInstanceId,
        thread_id: u64,
    ) -> Result<(), GpuHandoffError> {
        let rec = self
            .records
            .get_mut(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        if let Some(bound) = rec.bound_thread_id {
            if bound != thread_id {
                return Err(GpuHandoffError::ThreadAffinityViolation {
                    plugin_id,
                    bound_thread_id: bound,
                    caller_thread_id: thread_id,
                });
            }
            rec.bound_thread_id = None;
        }
        Ok(())
    }

    pub fn request_quiesce_handoff(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<HandoffTicket, GpuHandoffError> {
        let (requires_release, next_fence, epoch) = {
            let rec = self
                .records
                .get(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            if !rec.phase.can_transition_to(HandoffPhase::Quiescing) {
                return Err(GpuHandoffError::IllegalPhaseTransition {
                    plugin_id,
                    from: rec.phase,
                    to: HandoffPhase::Quiescing,
                });
            }
            if rec.backend.requires_single_thread_affinity() {
                if let Some(bound) = rec.bound_thread_id {
                    return Err(GpuHandoffError::ContextStillBoundOnThread {
                        plugin_id,
                        bound_thread_id: bound,
                    });
                }
            }
            (
                rec.backend.requires_single_thread_affinity(),
                rec.active_fence.next_sequence(),
                rec.epoch,
            )
        };
        self.transition_phase(
            plugin_id,
            HandoffPhase::Quiescing,
            ContextOwner::PluginUiThread,
            now_ms,
            "发起静默冲刷并生成图形上下文安全交接票据".to_string(),
        )?;
        let ticket = HandoffTicket {
            plugin_id,
            epoch,
            fence_token: next_fence,
            requested_at_ms: now_ms,
            requires_thread_release: requires_release,
        };
        if let Some(rec) = self.records.get_mut(&plugin_id) {
            rec.pending_ticket = Some(ticket.clone());
        }
        Ok(ticket)
    }

    pub fn complete_handoff_to_host(
        &mut self,
        plugin_id: PluginInstanceId,
        signaled_fence: SyncFenceToken,
        now_ms: u64,
    ) -> Result<HandoffPhase, GpuHandoffError> {
        let required_fence = {
            let rec = self
                .records
                .get(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            let ticket = rec
                .pending_ticket
                .as_ref()
                .ok_or(GpuHandoffError::NoPendingHandoffTicket(plugin_id))?;
            if rec.backend.requires_single_thread_affinity() {
                if let Some(bound) = rec.bound_thread_id {
                    return Err(GpuHandoffError::ContextStillBoundOnThread {
                        plugin_id,
                        bound_thread_id: bound,
                    });
                }
            }
            ticket.fence_token
        };
        if signaled_fence != required_fence {
            return Err(GpuHandoffError::FenceTokenMismatch {
                plugin_id,
                required: required_fence,
                actual: signaled_fence,
            });
        }
        self.transition_phase(
            plugin_id,
            HandoffPhase::HandingOff,
            ContextOwner::HostCompositor,
            now_ms,
            "栅栏信号已验证，进入表面所有权交接态".to_string(),
        )?;
        let final_phase = self.transition_phase(
            plugin_id,
            HandoffPhase::HostCompositing,
            ContextOwner::HostCompositor,
            now_ms,
            "所有权交接完成，宿主合成器安全读取前沿帧缓冲".to_string(),
        )?;
        if let Some(rec) = self.records.get_mut(&plugin_id) {
            rec.active_fence = signaled_fence;
            rec.pending_ticket = None;
        }
        Ok(final_phase)
    }

    pub fn resume_plugin_rendering(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<SyncFenceToken, GpuHandoffError> {
        self.transition_phase(
            plugin_id,
            HandoffPhase::PluginActive,
            ContextOwner::PluginUiThread,
            now_ms,
            "宿主合成结束，归还写租约并恢复插件活跃渲染".to_string(),
        )?;
        self.rebalance_gpu_budgets();
        let rec = self
            .records
            .get(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        Ok(rec.active_fence)
    }

    pub fn suspend_plugin(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<HandoffPhase, GpuHandoffError> {
        if let Some(rec) = self.records.get(&plugin_id) {
            if rec.backend.requires_single_thread_affinity() {
                if let Some(bound) = rec.bound_thread_id {
                    return Err(GpuHandoffError::ContextStillBoundOnThread {
                        plugin_id,
                        bound_thread_id: bound,
                    });
                }
            }
        }
        let phase = self.transition_phase(
            plugin_id,
            HandoffPhase::Suspended,
            ContextOwner::Unassigned,
            now_ms,
            "插件窗口已隐藏或最小化，挂起图形上下文渲染".to_string(),
        )?;
        if let Some(rec) = self.records.get_mut(&plugin_id) {
            rec.visibility = WindowVisibilityState::OccludedOrMinimized;
        }
        self.rebalance_gpu_budgets();
        Ok(phase)
    }

    pub fn update_visibility(
        &mut self,
        plugin_id: PluginInstanceId,
        visibility: WindowVisibilityState,
        now_ms: u64,
    ) -> Result<u32, GpuHandoffError> {
        let should_suspend = {
            let rec = self
                .records
                .get_mut(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            rec.visibility = visibility;
            visibility == WindowVisibilityState::OccludedOrMinimized
                && rec.phase == HandoffPhase::PluginActive
                && rec.bound_thread_id.is_none()
        };
        if should_suspend {
            let _ = self.suspend_plugin(plugin_id, now_ms)?;
        } else {
            self.rebalance_gpu_budgets();
        }
        let rec = self
            .records
            .get(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        Ok(rec.effective_fps_cap())
    }

    pub fn report_device_lost(
        &mut self,
        plugin_id: PluginInstanceId,
        reason: DeviceLostReason,
        audio_thread_blocked: bool,
        now_ms: u64,
    ) -> Result<RecoveryPlan, GpuHandoffError> {
        let (
            require_non_blocking,
            allow_sw,
            max_recoveries,
            current_backend,
            current_isolation,
            next_epoch,
            fault_count,
            backoff_ms,
        ) = {
            let rec = self
                .records
                .get_mut(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            if let Some(prev) = rec.last_observed_ms {
                if now_ms < prev {
                    return Err(GpuHandoffError::NonMonotonicTimestamp {
                        plugin_id,
                        previous_ms: prev,
                        current_ms: now_ms,
                    });
                }
            }
            if rec.recovery_policy.require_non_blocking_audio_invariant && audio_thread_blocked {
                return Err(GpuHandoffError::AudioThreadBlockingForbidden(plugin_id));
            }
            rec.last_observed_ms = Some(now_ms);
            rec.bound_thread_id = None;
            rec.pending_ticket = None;
            rec.prune_fault_window(now_ms);
            rec.fault_timestamps_ms.push(now_ms);
            let count = rec.fault_timestamps_ms.len() as u32;
            let backoff = rec.recovery_policy.compute_backoff_ms(count);
            (
                rec.recovery_policy.require_non_blocking_audio_invariant,
                rec.recovery_policy.allow_software_fallback,
                rec.recovery_policy.max_recoveries_in_window,
                rec.backend,
                rec.isolation_mode,
                rec.epoch.saturating_add(1),
                count,
                backoff,
            )
        };

        self.transition_phase(
            plugin_id,
            HandoffPhase::DeviceLost,
            ContextOwner::RecoveryController,
            now_ms,
            format!("检测到图形设备丢失事件：{reason:?}"),
        )?;

        let (action, target_backend, target_isolation, next_phase) = if current_backend
            == GpuBackendKind::SoftwareFallback
        {
            (
                RecoveryAction::QuarantinePluginEditor,
                GpuBackendKind::SoftwareFallback,
                ContextIsolationMode::SoftwareBlitFallback,
                HandoffPhase::Quarantined,
            )
        } else if fault_count > max_recoveries {
            if allow_sw {
                (
                    RecoveryAction::DegradeToSoftwareFallback,
                    GpuBackendKind::SoftwareFallback,
                    ContextIsolationMode::SoftwareBlitFallback,
                    HandoffPhase::Recovering,
                )
            } else {
                (
                    RecoveryAction::QuarantinePluginEditor,
                    current_backend,
                    current_isolation,
                    HandoffPhase::Quarantined,
                )
            }
        } else if reason == DeviceLostReason::DisplayReconfiguration {
            (
                RecoveryAction::RecreateSurfaceOnly,
                current_backend,
                current_isolation,
                HandoffPhase::Recovering,
            )
        } else if reason == DeviceLostReason::OutOfDeviceMemory && fault_count >= max_recoveries {
            if allow_sw {
                (
                    RecoveryAction::DegradeToSoftwareFallback,
                    GpuBackendKind::SoftwareFallback,
                    ContextIsolationMode::SoftwareBlitFallback,
                    HandoffPhase::Recovering,
                )
            } else {
                (
                    RecoveryAction::QuarantinePluginEditor,
                    current_backend,
                    current_isolation,
                    HandoffPhase::Quarantined,
                )
            }
        } else {
            (
                RecoveryAction::RecreateContextAndSurface,
                current_backend,
                current_isolation,
                HandoffPhase::Recovering,
            )
        };

        let plan = RecoveryPlan {
            plugin_id,
            reason,
            action,
            fault_count_in_window: fault_count,
            backoff_delay_ms: if next_phase == HandoffPhase::Quarantined {
                0
            } else {
                backoff_ms
            },
            next_epoch,
            target_backend,
            target_isolation,
            audio_dsp_uninterrupted: !audio_thread_blocked && require_non_blocking,
        };

        let detail = match next_phase {
            HandoffPhase::Recovering => "已生成丢设备恢复方案并进入隔离恢复阶段".to_string(),
            HandoffPhase::Quarantined => "超出窗口恢复上限，插件界面进入隔离熔断态".to_string(),
            _ => "丢设备恢复状态已更新".to_string(),
        };
        self.transition_phase(
            plugin_id,
            next_phase,
            ContextOwner::RecoveryController,
            now_ms,
            detail,
        )?;

        if let Some(rec) = self.records.get_mut(&plugin_id) {
            if next_phase == HandoffPhase::Recovering {
                rec.pending_recovery = Some(PendingRecoveryState {
                    plan: plan.clone(),
                    earliest_complete_ms: now_ms.saturating_add(plan.backoff_delay_ms),
                });
            } else {
                rec.pending_recovery = None;
            }
        }
        self.rebalance_gpu_budgets();
        Ok(plan)
    }

    pub fn complete_recovery(
        &mut self,
        plugin_id: PluginInstanceId,
        new_surface: SurfaceDescriptor,
        now_ms: u64,
    ) -> Result<SyncFenceToken, GpuHandoffError> {
        let (target_backend, target_isolation, next_epoch, earliest_ms) = {
            let rec = self
                .records
                .get(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            if rec.phase != HandoffPhase::Recovering {
                return Err(GpuHandoffError::IllegalPhaseTransition {
                    plugin_id,
                    from: rec.phase,
                    to: HandoffPhase::PluginActive,
                });
            }
            let pending =
                rec.pending_recovery
                    .as_ref()
                    .ok_or(GpuHandoffError::IllegalPhaseTransition {
                        plugin_id,
                        from: rec.phase,
                        to: HandoffPhase::PluginActive,
                    })?;
            (
                pending.plan.target_backend,
                pending.plan.target_isolation,
                pending.plan.next_epoch,
                pending.earliest_complete_ms,
            )
        };

        if now_ms < earliest_ms {
            return Err(GpuHandoffError::BackoffNotElapsed {
                plugin_id,
                earliest_retry_ms: earliest_ms,
                now_ms,
            });
        }
        new_surface.validate(target_backend)?;

        if let Some(rec) = self.records.get_mut(&plugin_id) {
            rec.backend = target_backend;
            rec.isolation_mode = target_isolation;
            rec.surface = new_surface;
            rec.epoch = next_epoch;
            rec.active_fence = SyncFenceToken::initial(next_epoch);
            rec.pending_recovery = None;
            rec.consecutive_overruns = 0;
            rec.consecutive_clean_frames = 0;
            rec.metrics.throttle_tier = ThrottleTier::Normal;
            rec.last_observed_ms = Some(now_ms);
        }

        self.transition_phase(
            plugin_id,
            HandoffPhase::PluginActive,
            ContextOwner::PluginUiThread,
            now_ms,
            format!("丢设备恢复完成，上下文切换至新代际 {}", next_epoch),
        )?;
        self.rebalance_gpu_budgets();
        let rec = self
            .records
            .get(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        Ok(rec.active_fence)
    }

    pub fn evaluate_frame_submission(
        &mut self,
        plugin_id: PluginInstanceId,
        submission: FrameSubmission,
    ) -> Result<FramePacingDecision, GpuHandoffError> {
        let rec = self
            .records
            .get_mut(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;

        if let Some(prev) = rec.last_observed_ms {
            if submission.timestamp_ms < prev {
                return Err(GpuHandoffError::NonMonotonicTimestamp {
                    plugin_id,
                    previous_ms: prev,
                    current_ms: submission.timestamp_ms,
                });
            }
        }
        rec.last_observed_ms = Some(submission.timestamp_ms);

        if rec.phase == HandoffPhase::Quarantined {
            rec.metrics.dropped_quarantined = rec.metrics.dropped_quarantined.saturating_add(1);
            return Ok(FramePacingDecision::DropQuarantined);
        }
        if rec.phase == HandoffPhase::Suspended
            || rec.visibility == WindowVisibilityState::OccludedOrMinimized
        {
            rec.metrics.dropped_suspended = rec.metrics.dropped_suspended.saturating_add(1);
            return Ok(FramePacingDecision::DropSuspended);
        }
        if rec.phase != HandoffPhase::PluginActive {
            rec.metrics.dropped_not_renderable =
                rec.metrics.dropped_not_renderable.saturating_add(1);
            return Ok(FramePacingDecision::DropNotRenderable { phase: rec.phase });
        }
        if submission.fence_token.epoch != rec.epoch {
            return Err(GpuHandoffError::FenceTokenMismatch {
                plugin_id,
                required: rec.active_fence,
                actual: submission.fence_token,
            });
        }

        let cap = rec.effective_fps_cap();
        if cap == 0 {
            rec.metrics.dropped_suspended = rec.metrics.dropped_suspended.saturating_add(1);
            return Ok(FramePacingDecision::DropSuspended);
        }

        let min_interval_ms = (1_000_u64 / u64::from(cap)).max(1);
        if let Some(last_ms) = rec.metrics.last_accepted_ms {
            let next_allowed_ms = last_ms.saturating_add(min_interval_ms);
            if submission.timestamp_ms < next_allowed_ms {
                rec.metrics.dropped_rate_limited =
                    rec.metrics.dropped_rate_limited.saturating_add(1);
                return Ok(FramePacingDecision::DropRateLimited {
                    next_allowed_ms,
                    effective_fps_cap: cap,
                });
            }
        }

        rec.metrics.accepted_frames = rec.metrics.accepted_frames.saturating_add(1);
        rec.metrics.last_accepted_ms = Some(submission.timestamp_ms);
        if submission.render_duration_us > rec.metrics.peak_render_us {
            rec.metrics.peak_render_us = submission.render_duration_us;
        }
        rec.active_fence = submission.fence_token;

        let overrun_detected = submission.render_duration_us > rec.allocated_gpu_budget_us;
        if overrun_detected {
            rec.metrics.overrun_count = rec.metrics.overrun_count.saturating_add(1);
            rec.consecutive_overruns = rec.consecutive_overruns.saturating_add(1);
            rec.consecutive_clean_frames = 0;
            if rec.consecutive_overruns >= rec.frame_rate_policy.overrun_strikes_to_throttle {
                rec.metrics.throttle_tier = rec.metrics.throttle_tier.step_down();
                rec.consecutive_overruns = 0;
            }
        } else {
            rec.consecutive_overruns = 0;
            rec.consecutive_clean_frames = rec.consecutive_clean_frames.saturating_add(1);
            if rec.metrics.throttle_tier != ThrottleTier::Normal
                && rec.consecutive_clean_frames >= rec.frame_rate_policy.clean_frames_to_step_up
            {
                rec.metrics.throttle_tier = rec.metrics.throttle_tier.step_up();
                rec.consecutive_clean_frames = 0;
            }
        }

        let updated_cap = rec.effective_fps_cap();
        rec.metrics.effective_fps_cap = updated_cap;

        Ok(FramePacingDecision::Accept {
            effective_fps_cap: updated_cap,
            throttle_tier: rec.metrics.throttle_tier,
            overrun_detected,
        })
    }

    pub fn rebalance_gpu_budgets(&mut self) -> BTreeMap<PluginInstanceId, u64> {
        let pool_us = self.budget_config.available_plugin_pool_us();
        let mut active_weights: BTreeMap<PluginInstanceId, u64> = BTreeMap::new();
        let mut total_weight: u64 = 0;

        for (id, rec) in &self.records {
            let is_active = matches!(
                rec.phase,
                HandoffPhase::PluginActive
                    | HandoffPhase::Quiescing
                    | HandoffPhase::HandingOff
                    | HandoffPhase::HostCompositing
            ) && rec.visibility != WindowVisibilityState::OccludedOrMinimized;
            if is_active {
                let visibility_boost: u64 = match rec.visibility {
                    WindowVisibilityState::Focused => 3,
                    WindowVisibilityState::VisibleUnfocused => 2,
                    WindowVisibilityState::BackgroundMeterOnly => 1,
                    WindowVisibilityState::OccludedOrMinimized => 0,
                };
                let w = u64::from(rec.priority_weight).saturating_mul(visibility_boost);
                active_weights.insert(*id, w);
                total_weight = total_weight.saturating_add(w);
            }
        }

        let mut allocated = BTreeMap::new();
        let mut remaining_pool = pool_us;
        let active_count = active_weights.len();
        let mut processed = 0_usize;

        for (id, rec) in &mut self.records {
            if let Some(&w) = active_weights.get(id) {
                processed = processed.saturating_add(1);
                let share = if total_weight == 0 {
                    MIN_PLUGIN_BUDGET_US
                } else if processed == active_count {
                    remaining_pool.max(MIN_PLUGIN_BUDGET_US)
                } else {
                    let proportional = pool_us.saturating_mul(w) / total_weight;
                    let bounded = proportional.max(MIN_PLUGIN_BUDGET_US).min(remaining_pool);
                    remaining_pool = remaining_pool.saturating_sub(bounded);
                    bounded
                };
                rec.allocated_gpu_budget_us = share;
                allocated.insert(*id, share);
            } else {
                rec.allocated_gpu_budget_us = 0;
                allocated.insert(*id, 0);
            }
        }

        allocated
    }

    pub fn destroy_plugin(
        &mut self,
        plugin_id: PluginInstanceId,
        now_ms: u64,
    ) -> Result<HandoffPhase, GpuHandoffError> {
        if let Some(rec) = self.records.get_mut(&plugin_id) {
            rec.bound_thread_id = None;
            rec.pending_ticket = None;
            rec.pending_recovery = None;
        }
        let phase = self.transition_phase(
            plugin_id,
            HandoffPhase::Destroyed,
            ContextOwner::Unassigned,
            now_ms,
            "已安全释放渲染表面与图形上下文资源".to_string(),
        )?;
        self.rebalance_gpu_budgets();
        Ok(phase)
    }

    pub fn snapshot_plugin(
        &self,
        plugin_id: PluginInstanceId,
    ) -> Result<PluginContextSnapshot, GpuHandoffError> {
        let rec = self
            .records
            .get(&plugin_id)
            .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
        Ok(rec.to_snapshot())
    }

    pub fn list_plugin_ids_by_phase(&self, phase: HandoffPhase) -> BTreeSet<PluginInstanceId> {
        self.records
            .iter()
            .filter_map(|(id, rec)| if rec.phase == phase { Some(*id) } else { None })
            .collect()
    }

    pub fn snapshot_diagnostics(&self) -> CoordinatorDiagnostics {
        let mut active_rendering_plugins = 0_usize;
        let mut recovering_plugins = 0_usize;
        let mut quarantined_plugins = 0_usize;
        let mut software_fallback_plugins = 0_usize;
        let mut total_allocated_plugin_budget_us = 0_u64;
        let mut plugin_snapshots = BTreeMap::new();

        for (id, rec) in &self.records {
            match rec.phase {
                HandoffPhase::PluginActive
                | HandoffPhase::Quiescing
                | HandoffPhase::HandingOff
                | HandoffPhase::HostCompositing => {
                    active_rendering_plugins = active_rendering_plugins.saturating_add(1);
                }
                HandoffPhase::DeviceLost | HandoffPhase::Recovering => {
                    recovering_plugins = recovering_plugins.saturating_add(1);
                }
                HandoffPhase::Quarantined => {
                    quarantined_plugins = quarantined_plugins.saturating_add(1);
                }
                HandoffPhase::Unbound
                | HandoffPhase::Preparing
                | HandoffPhase::Suspended
                | HandoffPhase::Destroyed => {}
            }
            if rec.backend == GpuBackendKind::SoftwareFallback {
                software_fallback_plugins = software_fallback_plugins.saturating_add(1);
            }
            total_allocated_plugin_budget_us =
                total_allocated_plugin_budget_us.saturating_add(rec.allocated_gpu_budget_us);
            plugin_snapshots.insert(*id, rec.to_snapshot());
        }

        CoordinatorDiagnostics {
            total_plugins: self.records.len(),
            active_rendering_plugins,
            recovering_plugins,
            quarantined_plugins,
            software_fallback_plugins,
            total_allocated_plugin_budget_us,
            host_reserved_gpu_us: self.budget_config.host_reserved_gpu_us,
            plugin_snapshots,
        }
    }

    fn transition_phase(
        &mut self,
        plugin_id: PluginInstanceId,
        target: HandoffPhase,
        new_owner: ContextOwner,
        now_ms: u64,
        detail: String,
    ) -> Result<HandoffPhase, GpuHandoffError> {
        let (from, epoch) = {
            let rec = self
                .records
                .get_mut(&plugin_id)
                .ok_or(GpuHandoffError::PluginNotFound(plugin_id))?;
            if !rec.phase.can_transition_to(target) {
                return Err(GpuHandoffError::IllegalPhaseTransition {
                    plugin_id,
                    from: rec.phase,
                    to: target,
                });
            }
            let prev = rec.phase;
            rec.phase = target;
            rec.owner = new_owner;
            (prev, rec.epoch)
        };
        self.record_audit(plugin_id, now_ms, from, target, epoch, detail);
        Ok(target)
    }

    fn record_audit(
        &mut self,
        plugin_id: PluginInstanceId,
        timestamp_ms: u64,
        from_phase: HandoffPhase,
        to_phase: HandoffPhase,
        epoch: u64,
        detail: String,
    ) {
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(HandoffAuditEntry {
            plugin_id,
            timestamp_ms,
            from_phase,
            to_phase,
            epoch,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
