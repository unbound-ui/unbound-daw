use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type E = FramePacingBudgetError;

fn permille_of(val: u32, pm: u16) -> u32 {
    ((u64::from(val) * u64::from(pm)) / 1000) as u32
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FramePacingBudgetError {
    InvalidDisplayProfile(String),
    InvalidAudioConfig(u32, u32),
    InvalidPermilleValue(&'static str, u16, u16),
    AudioUiCoreOverlap(Vec<u16>),
    EmptyCoreAssignment(&'static str),
    DuplicateSurfaceId(u64),
    SurfaceNotFound(u64),
    MaxActiveSurfacesExceeded(usize, usize),
    InvalidSurfaceContract(u64, String),
    NonMonotonicSequence(&'static str, u64, u64),
    NonMonotonicTimestamp(u64, u64),
    AudioIsolationHardViolation(String),
    InvalidCapacityOrThreshold(&'static str, usize),
    BudgetOversubscriptionDetected(u32, u32),
    SurfaceNotPlannableInState(u64, SurfaceLifecycleState),
}

impl fmt::Display for FramePacingBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDisplayProfile(r) => write!(f, "显示垂直同步配置非法：{}", r),
            Self::InvalidAudioConfig(sr, bf) => write!(f, "音频参数非法：{} 赫兹 / {} 帧", sr, bf),
            Self::InvalidPermilleValue(k, v, hi) => {
                write!(f, "参数 {} 取值 {} 超过上限 {}", k, v, hi)
            }
            Self::AudioUiCoreOverlap(c) => write!(f, "严格零抢占隔离失败：核心重叠 {:?}", c),
            Self::EmptyCoreAssignment(d) => write!(f, "线程亲和性无效：{}核心集合为空", d),
            Self::DuplicateSurfaceId(id) => write!(f, "插件图形表面 {} 重复注册", id),
            Self::SurfaceNotFound(id) => write!(f, "未找到插件图形表面 {}", id),
            Self::MaxActiveSurfacesExceeded(c, l) => write!(f, "活跃表面达上限：{}/{}", c, l),
            Self::InvalidSurfaceContract(id, r) => write!(f, "插件表面 {} 契约非法：{}", id, r),
            Self::NonMonotonicSequence(ch, p, n) => write!(f, "{}序号非单调：{} -> {}", ch, p, n),
            Self::NonMonotonicTimestamp(p, n) => write!(f, "垂直同步时间戳回退：{} -> {}", p, n),
            Self::AudioIsolationHardViolation(r) => write!(f, "音频零抢占隔离硬违约：{}", r),
            Self::InvalidCapacityOrThreshold(c, v) => write!(f, "{}参数 {} 不合法", c, v),
            Self::BudgetOversubscriptionDetected(a, p) => {
                write!(f, "图形预算超额：{}/{} 微秒", a, p)
            }
            Self::SurfaceNotPlannableInState(id, st) => {
                write!(f, "表面 {} 状态 {:?} 不可调度", id, st)
            }
        }
    }
}

impl std::error::Error for FramePacingBudgetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PluginUiTier {
    FocusedActive,
    VisiblePrimary,
    VisibleSecondary,
    MeterOnly,
    BackgroundMinimized,
    #[default]
    OccludedHidden,
}

impl PluginUiTier {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::FocusedActive => 0,
            Self::VisiblePrimary => 1,
            Self::MeterOnly => 2,
            Self::VisibleSecondary => 3,
            Self::BackgroundMinimized => 4,
            Self::OccludedHidden => 5,
        }
    }

    pub fn default_cadence_divisor(self) -> u16 {
        match self {
            Self::FocusedActive | Self::VisiblePrimary => 1,
            Self::MeterOnly | Self::VisibleSecondary => 2,
            Self::BackgroundMinimized => 8,
            Self::OccludedHidden => 0,
        }
    }

    pub fn is_visible(self) -> bool {
        !matches!(self, Self::BackgroundMinimized | Self::OccludedHidden)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DisplayRefreshMode {
    FixedVSync,
    VariableRefreshAdaptive,
    FractionalSubMultiple,
    HeadlessOffscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PacingDegradeLevel {
    #[default]
    FullRate,
    HalfRate,
    QuarterRate,
    MeterThrottle,
    SuspendedStatic,
}

impl PacingDegradeLevel {
    pub fn divisor_multiplier(self) -> u16 {
        match self {
            Self::FullRate => 1,
            Self::HalfRate => 2,
            Self::QuarterRate => 4,
            Self::MeterThrottle => 6,
            Self::SuspendedStatic => 0,
        }
    }

    pub fn step_down(self) -> Self {
        match self {
            Self::FullRate => Self::HalfRate,
            Self::HalfRate => Self::QuarterRate,
            Self::QuarterRate => Self::MeterThrottle,
            Self::MeterThrottle | Self::SuspendedStatic => Self::SuspendedStatic,
        }
    }

    pub fn step_up(self) -> Self {
        match self {
            Self::FullRate | Self::HalfRate => Self::FullRate,
            Self::QuarterRate => Self::HalfRate,
            Self::MeterThrottle => Self::QuarterRate,
            Self::SuspendedStatic => Self::MeterThrottle,
        }
    }

    pub fn budget_scale_permille(self) -> u16 {
        match self {
            Self::FullRate => 1000,
            Self::HalfRate => 750,
            Self::QuarterRate => 500,
            Self::MeterThrottle => 250,
            Self::SuspendedStatic => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullRate => "全帧率步调",
            Self::HalfRate => "半帧率步调",
            Self::QuarterRate => "四分之一帧率步调",
            Self::MeterThrottle => "仅关键电平节流",
            Self::SuspendedStatic => "静态冻结挂起",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AudioIsolationMode {
    #[default]
    StrictZeroPreemption,
    SoftGuardedLowLatency,
    OfflineBounceUnbounded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuSubmissionClass {
    UiCompositorPass,
    PluginEditorViewport,
    RealtimeAnalyzerCompute,
    TextureUploadStaging,
    DeferredReadback,
}

impl GpuSubmissionClass {
    pub fn pcie_contention_weight_permille(self) -> u16 {
        match self {
            Self::UiCompositorPass => 1000,
            Self::PluginEditorViewport => 1150,
            Self::RealtimeAnalyzerCompute => 1250,
            Self::TextureUploadStaging => 1400,
            Self::DeferredReadback => 1600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadAffinityClass {
    AudioRealtimeExclusive,
    AudioWorkerPool,
    UiMainCompositor,
    GpuSubmitWorker,
    BackgroundTelemetry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackpressureAction {
    KeepCadence,
    DropNonCriticalPluginFrame,
    DownshiftRefreshDivisor,
    PausePluginAnimation,
    ForceCpuFallbackSurface,
    TripAudioSafetyCircuit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreemptionRiskSeverity {
    Nominal,
    Elevated,
    Critical,
    Violation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceLifecycleState {
    ActivePacing,
    Throttled,
    Suspended,
    FaultedIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameSkipReason {
    CadenceDivisorGate,
    OccludedOrHidden,
    BudgetPoolExhausted,
    AudioCircuitBreakerActive,
    SurfaceSuspended,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayVSyncProfile {
    pub display_id: u32,
    pub refresh_mode: DisplayRefreshMode,
    pub nominal_refresh_mhz: u32,
    pub vrr_min_refresh_mhz: u32,
    pub vrr_max_refresh_mhz: u32,
    pub host_compositor_overhead_us: u32,
    pub present_margin_us: u32,
    pub scanout_lead_us: u32,
}

impl DisplayVSyncProfile {
    pub fn standard_60hz(display_id: u32) -> Self {
        Self {
            display_id,
            refresh_mode: DisplayRefreshMode::FixedVSync,
            nominal_refresh_mhz: 60_000,
            vrr_min_refresh_mhz: 60_000,
            vrr_max_refresh_mhz: 60_000,
            host_compositor_overhead_us: 2_200,
            present_margin_us: 1_200,
            scanout_lead_us: 800,
        }
    }

    pub fn adaptive_120hz(display_id: u32) -> Self {
        Self {
            display_id,
            refresh_mode: DisplayRefreshMode::VariableRefreshAdaptive,
            nominal_refresh_mhz: 120_000,
            vrr_min_refresh_mhz: 48_000,
            vrr_max_refresh_mhz: 120_000,
            host_compositor_overhead_us: 1_400,
            present_margin_us: 700,
            scanout_lead_us: 450,
        }
    }

    pub fn validate(&self) -> Result<(), E> {
        if !(24_000..=480_000).contains(&self.nominal_refresh_mhz) {
            return Err(E::InvalidDisplayProfile(format!(
                "显示刷新率 {} 毫赫兹超出允许范围",
                self.nominal_refresh_mhz
            )));
        }
        if self.vrr_min_refresh_mhz < 24_000
            || self.vrr_max_refresh_mhz > 480_000
            || self.vrr_min_refresh_mhz > self.nominal_refresh_mhz
            || self.nominal_refresh_mhz > self.vrr_max_refresh_mhz
        {
            return Err(E::InvalidDisplayProfile(String::from(
                "可变刷新率上下限与标称值不满足单调约束",
            )));
        }
        let fixed = self.fixed_overhead_us();
        if fixed >= self.frame_period_us() {
            return Err(E::InvalidDisplayProfile(String::from(
                "宿主合成与扫描开销超过单帧周期",
            )));
        }
        Ok(())
    }

    fn fixed_overhead_us(&self) -> u32 {
        self.host_compositor_overhead_us
            .saturating_add(self.present_margin_us)
            .saturating_add(self.scanout_lead_us)
    }

    pub fn frame_period_us(&self) -> u32 {
        if self.nominal_refresh_mhz == 0 {
            0
        } else {
            (1_000_000_000_u64 / u64::from(self.nominal_refresh_mhz)) as u32
        }
    }

    pub fn net_render_budget_us(&self) -> u32 {
        self.frame_period_us()
            .saturating_sub(self.fixed_overhead_us())
    }

    pub fn compute_deadline_window(&self, frame_seq: u64, origin_us: u64) -> FrameDeadlineWindow {
        let target_present_us = origin_us.saturating_add(u64::from(self.frame_period_us()));
        let submit_cutoff_us = target_present_us
            .saturating_sub(u64::from(self.present_margin_us))
            .saturating_sub(u64::from(self.scanout_lead_us));
        FrameDeadlineWindow {
            frame_seq,
            vsync_origin_us: origin_us,
            plugin_finish_cutoff_us: submit_cutoff_us
                .saturating_sub(u64::from(self.host_compositor_overhead_us)),
            submit_cutoff_us,
            target_present_us,
            total_period_us: self.frame_period_us(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameDeadlineWindow {
    pub frame_seq: u64,
    pub vsync_origin_us: u64,
    pub plugin_finish_cutoff_us: u64,
    pub submit_cutoff_us: u64,
    pub target_present_us: u64,
    pub total_period_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VSyncPhaseTracker {
    pub nominal_period_us: u32,
    pub last_vsync_us: Option<u64>,
    pub ewma_jitter_us: u32,
    pub max_observed_jitter_us: u32,
    pub phase_slip_count: u64,
    pub total_samples: u64,
    pub slip_tolerance_us: u32,
}

impl VSyncPhaseTracker {
    pub fn new(profile: &DisplayVSyncProfile) -> Result<Self, E> {
        profile.validate()?;
        let period = profile.frame_period_us();
        Ok(Self {
            nominal_period_us: period,
            slip_tolerance_us: (period / 10).max(500),
            ..Default::default()
        })
    }

    pub fn observe_vsync(&mut self, ts_us: u64) -> Result<(i64, bool), E> {
        let Some(prev) = self.last_vsync_us else {
            self.last_vsync_us = Some(ts_us);
            self.total_samples = 1;
            return Ok((0, false));
        };
        if ts_us <= prev {
            return Err(E::NonMonotonicTimestamp(prev, ts_us));
        }
        let drift = ((ts_us - prev) as i64) - i64::from(self.nominal_period_us);
        let abs_drift = drift.unsigned_abs() as u32;
        self.ewma_jitter_us =
            ((u64::from(self.ewma_jitter_us) * 7 + u64::from(abs_drift)) / 8) as u32;
        self.max_observed_jitter_us = self.max_observed_jitter_us.max(abs_drift);
        let slip = abs_drift > self.slip_tolerance_us;
        self.phase_slip_count = self.phase_slip_count.saturating_add(u64::from(slip));
        self.last_vsync_us = Some(ts_us);
        self.total_samples = self.total_samples.saturating_add(1);
        Ok((drift, slip))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioThreadIsolationSpec {
    pub mode: AudioIsolationMode,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub elevated_load_permille: u16,
    pub critical_load_permille: u16,
    pub max_pcie_stall_us: u32,
    pub max_ui_gpu_budget_ratio_under_critical_permille: u16,
    pub forbid_blocking_gpu_fence_on_audio: bool,
    pub forbid_shared_mutex_with_audio: bool,
    pub require_lockfree_spsc_meter_ring: bool,
    pub audio_realtime_cores: BTreeSet<u16>,
    pub ui_and_gpu_cores: BTreeSet<u16>,
    pub background_cores: BTreeSet<u16>,
}

impl AudioThreadIsolationSpec {
    pub fn studio_realtime_default() -> Self {
        Self {
            mode: AudioIsolationMode::StrictZeroPreemption,
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            elevated_load_permille: 650,
            critical_load_permille: 820,
            max_pcie_stall_us: 120,
            max_ui_gpu_budget_ratio_under_critical_permille: 300,
            forbid_blocking_gpu_fence_on_audio: true,
            forbid_shared_mutex_with_audio: true,
            require_lockfree_spsc_meter_ring: true,
            audio_realtime_cores: BTreeSet::from([0, 1]),
            ui_and_gpu_cores: BTreeSet::from([2, 3]),
            background_cores: BTreeSet::from([4, 5]),
        }
    }

    pub fn is_core_affinity_disjoint(&self) -> bool {
        self.audio_realtime_cores
            .is_disjoint(&self.ui_and_gpu_cores)
            && self
                .audio_realtime_cores
                .is_disjoint(&self.background_cores)
    }

    pub fn resolve_domain_cores(&self, class: ThreadAffinityClass) -> &BTreeSet<u16> {
        match class {
            ThreadAffinityClass::AudioRealtimeExclusive | ThreadAffinityClass::AudioWorkerPool => {
                &self.audio_realtime_cores
            }
            ThreadAffinityClass::UiMainCompositor | ThreadAffinityClass::GpuSubmitWorker => {
                &self.ui_and_gpu_cores
            }
            ThreadAffinityClass::BackgroundTelemetry => &self.background_cores,
        }
    }

    pub fn validate(&self) -> Result<(), E> {
        let (sr, bf) = (self.sample_rate_hz, self.buffer_frames);
        if !(22_050..=384_000).contains(&sr) || !(16..=8_192).contains(&bf) {
            return Err(E::InvalidAudioConfig(sr, bf));
        }
        let (el, cr) = (self.elevated_load_permille, self.critical_load_permille);
        if el == 0
            || cr <= el
            || cr > 1000
            || self.max_ui_gpu_budget_ratio_under_critical_permille > 1000
        {
            return Err(E::InvalidPermilleValue("audio_load_thresholds", cr, 1000));
        }
        if self.audio_realtime_cores.is_empty() {
            return Err(E::EmptyCoreAssignment("音频实时线程"));
        }
        if self.ui_and_gpu_cores.is_empty() {
            return Err(E::EmptyCoreAssignment("界面与图形提交线程"));
        }
        if self.mode == AudioIsolationMode::StrictZeroPreemption {
            if !self.forbid_blocking_gpu_fence_on_audio
                || !self.forbid_shared_mutex_with_audio
                || !self.require_lockfree_spsc_meter_ring
            {
                let msg = "严格零抢占模式必须启用围栏禁阻、互斥锁隔离与无锁电平桥";
                return Err(E::AudioIsolationHardViolation(String::from(msg)));
            }
            let overlap: Vec<u16> = self
                .audio_realtime_cores
                .iter()
                .copied()
                .filter(|c| self.ui_and_gpu_cores.contains(c) || self.background_cores.contains(c))
                .collect();
            if !overlap.is_empty() {
                return Err(E::AudioUiCoreOverlap(overlap));
            }
        }
        Ok(())
    }

    pub fn audio_callback_period_us(&self) -> u32 {
        if self.sample_rate_hz == 0 {
            0
        } else {
            ((u64::from(self.buffer_frames) * 1_000_000) / u64::from(self.sample_rate_hz)) as u32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioCallbackTelemetry {
    pub callback_seq: u64,
    pub callback_duration_us: u32,
    pub callback_period_us: u32,
    pub xrun_count_total: u64,
    pub audio_side_lock_wait_count: u64,
    pub audio_side_gpu_fence_wait_count: u64,
    pub pcie_contention_stall_us: u32,
    pub priority_inversion_events: u64,
}

impl AudioCallbackTelemetry {
    pub fn load_permille(&self) -> u16 {
        if self.callback_period_us == 0 {
            1000
        } else {
            ((u64::from(self.callback_duration_us) * 1000) / u64::from(self.callback_period_us))
                .min(1000) as u16
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationGuardReport {
    pub severity: PreemptionRiskSeverity,
    pub audio_load_permille: u16,
    pub recommended_action: BackpressureAction,
    pub ui_gpu_budget_scale_permille: u16,
    pub new_xruns_detected: u64,
    pub isolation_breaches: Vec<String>,
}

impl IsolationGuardReport {
    fn nominal(load: u16) -> Self {
        Self {
            severity: PreemptionRiskSeverity::Nominal,
            audio_load_permille: load,
            recommended_action: BackpressureAction::KeepCadence,
            ui_gpu_budget_scale_permille: 1000,
            new_xruns_detected: 0,
            isolation_breaches: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioIsolationGuard {
    pub spec: AudioThreadIsolationSpec,
    last_xrun_total: u64,
    pub total_violation_count: u64,
    pub total_elevated_ticks: u64,
    pub total_critical_ticks: u64,
    pub circuit_breaker_cooldown_frames: u16,
}

impl AudioIsolationGuard {
    pub fn new(spec: AudioThreadIsolationSpec) -> Result<Self, E> {
        spec.validate()?;
        Ok(Self {
            spec,
            ..Default::default()
        })
    }

    pub fn evaluate(&mut self, tel: &AudioCallbackTelemetry) -> IsolationGuardReport {
        use BackpressureAction as Act;
        use PreemptionRiskSeverity as Sev;
        let load = tel.load_permille();
        if self.spec.mode == AudioIsolationMode::OfflineBounceUnbounded {
            return IsolationGuardReport::nominal(load);
        }
        let new_xruns = tel.xrun_count_total.saturating_sub(self.last_xrun_total);
        self.last_xrun_total = tel.xrun_count_total;
        let mut breaches = Vec::new();
        let fence_hit =
            self.spec.forbid_blocking_gpu_fence_on_audio && tel.audio_side_gpu_fence_wait_count > 0;
        let lock_hit =
            self.spec.forbid_shared_mutex_with_audio && tel.audio_side_lock_wait_count > 0;
        if fence_hit {
            breaches.push(String::from("检测到音频线程等待图形围栏事件"));
        }
        if lock_hit {
            breaches.push(String::from("检测到音频线程发生跨界面互斥锁阻塞"));
        }
        if tel.priority_inversion_events > 0 {
            breaches.push(String::from("检测到音频实时线程优先级反转事件"));
        }
        if new_xruns > 0 {
            breaches.push(format!("检测到新增音频欠载中断 {} 次", new_xruns));
        }
        let cs = self.spec.max_ui_gpu_budget_ratio_under_critical_permille;
        let (severity, action, scale) = if !breaches.is_empty() {
            self.total_violation_count = self.total_violation_count.saturating_add(1);
            self.circuit_breaker_cooldown_frames = 12;
            (Sev::Violation, Act::TripAudioSafetyCircuit, 0)
        } else if self.circuit_breaker_cooldown_frames > 0 {
            self.circuit_breaker_cooldown_frames -= 1;
            self.total_critical_ticks = self.total_critical_ticks.saturating_add(1);
            (Sev::Critical, Act::PausePluginAnimation, cs)
        } else if load >= self.spec.critical_load_permille
            || tel.pcie_contention_stall_us > self.spec.max_pcie_stall_us
        {
            self.total_critical_ticks = self.total_critical_ticks.saturating_add(1);
            (Sev::Critical, Act::DownshiftRefreshDivisor, cs)
        } else if load >= self.spec.elevated_load_permille {
            self.total_elevated_ticks = self.total_elevated_ticks.saturating_add(1);
            (Sev::Elevated, Act::DropNonCriticalPluginFrame, 650)
        } else {
            (Sev::Nominal, Act::KeepCadence, 1000)
        };
        IsolationGuardReport {
            severity,
            audio_load_permille: load,
            recommended_action: action,
            ui_gpu_budget_scale_permille: scale,
            new_xruns_detected: new_xruns,
            isolation_breaches: breaches,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSurfaceDescriptor {
    pub surface_id: u64,
    pub plugin_name: String,
    pub display_id: u32,
    pub tier: PluginUiTier,
    pub submission_class: GpuSubmissionClass,
    pub target_fps_mhz: u32,
    pub min_fps_mhz: u32,
    pub estimated_gpu_cost_us: u32,
    pub estimated_cpu_prepare_us: u32,
    pub is_audio_meter_critical: bool,
    pub supports_cpu_fallback: bool,
}

impl PluginSurfaceDescriptor {
    pub fn validate(&self, engine_display_id: u32) -> Result<(), E> {
        let id = self.surface_id;
        if self.display_id != engine_display_id {
            let msg = "绑定显示器与步调引擎显示器不一致";
            return Err(E::InvalidSurfaceContract(id, String::from(msg)));
        }
        if self.min_fps_mhz == 0 || self.min_fps_mhz > self.target_fps_mhz {
            let msg = "最低帧率与目标帧率区间非法";
            return Err(E::InvalidSurfaceContract(id, String::from(msg)));
        }
        if self.estimated_gpu_cost_us == 0 || self.estimated_cpu_prepare_us == 0 {
            let msg = "图形与处理器耗时预估必须大于零";
            return Err(E::InvalidSurfaceContract(id, String::from(msg)));
        }
        Ok(())
    }

    pub fn weighted_gpu_cost_us(&self) -> u32 {
        permille_of(
            self.estimated_gpu_cost_us,
            self.submission_class.pcie_contention_weight_permille(),
        )
        .max(self.estimated_gpu_cost_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAllocationPolicy {
    pub host_daw_ui_reserve_permille: u16,
    pub audio_headroom_haircut_permille: u16,
    pub focused_surface_boost_permille: u16,
    pub max_registered_surfaces: usize,
    pub max_consecutive_skips_before_starvation_relief: u16,
}

impl BudgetAllocationPolicy {
    pub fn studio_default() -> Self {
        Self {
            host_daw_ui_reserve_permille: 250,
            audio_headroom_haircut_permille: 100,
            focused_surface_boost_permille: 1200,
            max_registered_surfaces: 64,
            max_consecutive_skips_before_starvation_relief: 6,
        }
    }

    pub fn validate(&self) -> Result<(), E> {
        let c = self
            .host_daw_ui_reserve_permille
            .saturating_add(self.audio_headroom_haircut_permille);
        if self.host_daw_ui_reserve_permille >= 900 || c >= 950 {
            return Err(E::InvalidPermilleValue("combined_reserve_permille", c, 949));
        }
        let b = self.focused_surface_boost_permille;
        if !(1000..=2000).contains(&b) {
            return Err(E::InvalidPermilleValue(
                "focused_surface_boost_permille",
                b,
                2000,
            ));
        }
        Ok(())
    }

    pub fn cap_for_tier(&self, tier: PluginUiTier) -> u16 {
        match tier {
            PluginUiTier::FocusedActive => 600,
            PluginUiTier::VisiblePrimary => 400,
            PluginUiTier::VisibleSecondary => 250,
            PluginUiTier::MeterOnly => 200,
            PluginUiTier::BackgroundMinimized => 80,
            PluginUiTier::OccludedHidden => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceRuntimeRecord {
    pub descriptor: PluginSurfaceDescriptor,
    pub lifecycle: SurfaceLifecycleState,
    pub consecutive_skips: u16,
    pub ewma_actual_gpu_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SurfaceFrameGrant {
    pub surface_id: u64,
    pub tier: PluginUiTier,
    pub should_render: bool,
    pub pacing_divisor: u16,
    pub granted_gpu_us: u32,
    pub degrade_level: PacingDegradeLevel,
    pub skip_reason: Option<FrameSkipReason>,
}

fn skipped_grant(
    surface_id: u64,
    tier: PluginUiTier,
    pacing_divisor: u16,
    degrade_level: PacingDegradeLevel,
    reason: FrameSkipReason,
) -> SurfaceFrameGrant {
    SurfaceFrameGrant {
        surface_id,
        tier,
        pacing_divisor,
        degrade_level,
        skip_reason: Some(reason),
        ..Default::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBudgetPlan {
    pub deadline: FrameDeadlineWindow,
    pub degrade_level: PacingDegradeLevel,
    pub audio_severity: PreemptionRiskSeverity,
    pub net_plugin_gpu_pool_us: u32,
    pub total_granted_gpu_us: u32,
    pub scheduled_surface_count: usize,
    pub skipped_surface_count: usize,
    pub grants: BTreeMap<u64, SurfaceFrameGrant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameBudgetAllocator {
    pub display_id: u32,
    pub policy: BudgetAllocationPolicy,
    surfaces: BTreeMap<u64, SurfaceRuntimeRecord>,
    pub max_observed_consecutive_skips: u16,
}

impl FrameBudgetAllocator {
    pub fn new(display_id: u32, policy: BudgetAllocationPolicy) -> Result<Self, E> {
        policy.validate()?;
        Ok(Self {
            display_id,
            policy,
            surfaces: BTreeMap::new(),
            max_observed_consecutive_skips: 0,
        })
    }

    pub fn surface_count(&self) -> usize {
        self.surfaces.len()
    }

    pub fn surface_record(&self, surface_id: u64) -> Option<&SurfaceRuntimeRecord> {
        self.surfaces.get(&surface_id)
    }

    pub fn register_surface(&mut self, descriptor: PluginSurfaceDescriptor) -> Result<(), E> {
        descriptor.validate(self.display_id)?;
        let id = descriptor.surface_id;
        if self.surfaces.contains_key(&id) {
            return Err(E::DuplicateSurfaceId(id));
        }
        if self.surfaces.len() >= self.policy.max_registered_surfaces {
            return Err(E::MaxActiveSurfacesExceeded(
                self.surfaces.len(),
                self.policy.max_registered_surfaces,
            ));
        }
        let gpu = descriptor.estimated_gpu_cost_us;
        let lifecycle = if descriptor.tier == PluginUiTier::OccludedHidden {
            SurfaceLifecycleState::Suspended
        } else {
            SurfaceLifecycleState::ActivePacing
        };
        self.surfaces.insert(
            id,
            SurfaceRuntimeRecord {
                descriptor,
                lifecycle,
                consecutive_skips: 0,
                ewma_actual_gpu_us: gpu,
            },
        );
        Ok(())
    }

    pub fn unregister_surface(&mut self, surface_id: u64) -> Result<(), E> {
        self.surfaces
            .remove(&surface_id)
            .map_or(Err(E::SurfaceNotFound(surface_id)), |_| Ok(()))
    }

    pub fn update_surface_tier(
        &mut self,
        surface_id: u64,
        new_tier: PluginUiTier,
    ) -> Result<(), E> {
        let rec = self
            .surfaces
            .get_mut(&surface_id)
            .ok_or(E::SurfaceNotFound(surface_id))?;
        if rec.lifecycle == SurfaceLifecycleState::FaultedIsolated {
            return Err(E::SurfaceNotPlannableInState(surface_id, rec.lifecycle));
        }
        rec.descriptor.tier = new_tier;
        rec.lifecycle = if new_tier == PluginUiTier::OccludedHidden {
            SurfaceLifecycleState::Suspended
        } else {
            SurfaceLifecycleState::ActivePacing
        };
        Ok(())
    }

    pub fn set_focused_surface(&mut self, surface_id: u64) -> Result<(), E> {
        if !self.surfaces.contains_key(&surface_id) {
            return Err(E::SurfaceNotFound(surface_id));
        }
        for (id, rec) in &mut self.surfaces {
            if *id == surface_id {
                if rec.lifecycle == SurfaceLifecycleState::FaultedIsolated {
                    return Err(E::SurfaceNotPlannableInState(surface_id, rec.lifecycle));
                }
                rec.descriptor.tier = PluginUiTier::FocusedActive;
                rec.lifecycle = SurfaceLifecycleState::ActivePacing;
            } else if rec.descriptor.tier == PluginUiTier::FocusedActive {
                rec.descriptor.tier = PluginUiTier::VisiblePrimary;
            }
        }
        Ok(())
    }

    pub fn isolate_faulted_surface(&mut self, surface_id: u64) -> Result<(), E> {
        let rec = self
            .surfaces
            .get_mut(&surface_id)
            .ok_or(E::SurfaceNotFound(surface_id))?;
        rec.lifecycle = SurfaceLifecycleState::FaultedIsolated;
        Ok(())
    }

    pub fn record_surface_actual_gpu(&mut self, id: u64, gpu_us: u32) -> Result<(), E> {
        let rec = self.surfaces.get_mut(&id).ok_or(E::SurfaceNotFound(id))?;
        rec.ewma_actual_gpu_us =
            ((u64::from(rec.ewma_actual_gpu_us) * 3 + u64::from(gpu_us)) / 4) as u32;
        Ok(())
    }

    pub fn allocate_frame(
        &mut self,
        profile: &DisplayVSyncProfile,
        deadline: FrameDeadlineWindow,
        degrade: PacingDegradeLevel,
        audio: &IsolationGuardReport,
    ) -> Result<FrameBudgetPlan, E> {
        let net = profile.net_render_budget_us();
        let host_res = permille_of(net, self.policy.host_daw_ui_reserve_permille);
        let audio_cut = permille_of(net, self.policy.audio_headroom_haircut_permille);
        let base = net.saturating_sub(host_res).saturating_sub(audio_cut);
        let scale = degrade
            .budget_scale_permille()
            .min(audio.ui_gpu_budget_scale_permille);
        let pool = permille_of(base, scale);
        let th = self.policy.max_consecutive_skips_before_starvation_relief;
        let mut keys: Vec<(u8, u8, u16, u64)> = self
            .surfaces
            .iter()
            .map(|(id, r)| {
                let s = u8::from(!(r.descriptor.tier.is_visible() && r.consecutive_skips >= th));
                let m = u8::from(!r.descriptor.is_audio_meter_critical);
                let k = r
                    .descriptor
                    .tier
                    .priority_rank()
                    .saturating_mul(2)
                    .saturating_add(m);
                (s, k, u16::MAX.saturating_sub(r.consecutive_skips), *id)
            })
            .collect();
        keys.sort();
        let (mut rem, mut tot_gpu, mut sched, mut skip) = (pool, 0_u32, 0, 0);
        let mut grants = BTreeMap::new();
        for (starve_flag, _, _, sid) in keys {
            let Some(rec) = self.surfaces.get_mut(&sid) else {
                continue;
            };
            let tier = rec.descriptor.tier;
            if let Some(reason) = decide_pre_skip(rec, degrade, audio) {
                skip += 1;
                grants.insert(sid, skipped_grant(sid, tier, 0, degrade, reason));
                continue;
            }
            let div = compute_surface_divisor(
                profile.nominal_refresh_mhz,
                rec.descriptor.target_fps_mhz,
                tier,
                degrade,
            );
            let relief = starve_flag == 0;
            let raw = rec
                .descriptor
                .weighted_gpu_cost_us()
                .max(rec.ewma_actual_gpu_us);
            let tcap = permille_of(pool, self.policy.cap_for_tier(tier));
            let cap = if tier == PluginUiTier::FocusedActive {
                permille_of(tcap, self.policy.focused_surface_boost_permille).min(pool)
            } else {
                tcap
            };
            let need = raw.min(cap.max(raw.min(rem)));
            let skip_reason = if div == 0 || (deadline.frame_seq % u64::from(div) != 0 && !relief) {
                Some(FrameSkipReason::CadenceDivisorGate)
            } else if need == 0 || need > rem {
                Some(FrameSkipReason::BudgetPoolExhausted)
            } else {
                None
            };
            if let Some(reason) = skip_reason {
                skip += 1;
                rec.consecutive_skips = rec.consecutive_skips.saturating_add(1);
                if reason == FrameSkipReason::BudgetPoolExhausted {
                    self.max_observed_consecutive_skips = self
                        .max_observed_consecutive_skips
                        .max(rec.consecutive_skips);
                    rec.lifecycle = SurfaceLifecycleState::Throttled;
                }
                grants.insert(sid, skipped_grant(sid, tier, div, degrade, reason));
                continue;
            }
            rem = rem.saturating_sub(need);
            tot_gpu = tot_gpu.saturating_add(need);
            sched += 1;
            rec.consecutive_skips = 0;
            rec.lifecycle = if degrade == PacingDegradeLevel::FullRate {
                SurfaceLifecycleState::ActivePacing
            } else {
                SurfaceLifecycleState::Throttled
            };
            grants.insert(
                sid,
                SurfaceFrameGrant {
                    surface_id: sid,
                    tier,
                    should_render: true,
                    pacing_divisor: div,
                    granted_gpu_us: need,
                    degrade_level: degrade,
                    skip_reason: None,
                },
            );
        }
        if tot_gpu > pool {
            return Err(E::BudgetOversubscriptionDetected(tot_gpu, pool));
        }
        Ok(FrameBudgetPlan {
            deadline,
            degrade_level: degrade,
            audio_severity: audio.severity,
            net_plugin_gpu_pool_us: pool,
            total_granted_gpu_us: tot_gpu,
            scheduled_surface_count: sched,
            skipped_surface_count: skip,
            grants,
        })
    }
}

fn decide_pre_skip(
    rec: &mut SurfaceRuntimeRecord,
    degrade: PacingDegradeLevel,
    audio: &IsolationGuardReport,
) -> Option<FrameSkipReason> {
    use FrameSkipReason as R;
    if matches!(
        rec.lifecycle,
        SurfaceLifecycleState::FaultedIsolated | SurfaceLifecycleState::Suspended
    ) {
        let hidden = rec.descriptor.tier == PluginUiTier::OccludedHidden;
        return Some(if hidden {
            R::OccludedOrHidden
        } else {
            R::SurfaceSuspended
        });
    }
    let trip = audio.recommended_action == BackpressureAction::TripAudioSafetyCircuit
        || degrade == PacingDegradeLevel::SuspendedStatic;
    let meter_cut = degrade == PacingDegradeLevel::MeterThrottle
        && !rec.descriptor.is_audio_meter_critical
        && rec.descriptor.tier != PluginUiTier::FocusedActive;
    if trip || meter_cut {
        rec.consecutive_skips = rec.consecutive_skips.saturating_add(1);
        rec.lifecycle = SurfaceLifecycleState::Throttled;
        return Some(if trip {
            R::AudioCircuitBreakerActive
        } else {
            R::CadenceDivisorGate
        });
    }
    None
}

fn compute_surface_divisor(
    disp_mhz: u32,
    target_mhz: u32,
    tier: PluginUiTier,
    degrade: PacingDegradeLevel,
) -> u16 {
    let (td, dm) = (tier.default_cadence_divisor(), degrade.divisor_multiplier());
    if td == 0 || dm == 0 || target_mhz == 0 {
        return 0;
    }
    let ratio = if disp_mhz > target_mhz {
        ((disp_mhz + target_mhz - 1) / target_mhz).min(u32::from(u16::MAX)) as u16
    } else {
        1
    };
    td.max(ratio).saturating_mul(dm)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PacingGovernorConfig {
    pub history_window_size: usize,
    pub downshift_overrun_frames: u16,
    pub recovery_clean_frames: u16,
    pub overrun_threshold_permille: u16,
    pub recovery_headroom_permille: u16,
}

impl PacingGovernorConfig {
    pub fn studio_default() -> Self {
        Self {
            history_window_size: 60,
            downshift_overrun_frames: 2,
            recovery_clean_frames: 15,
            overrun_threshold_permille: 920,
            recovery_headroom_permille: 680,
        }
    }

    pub fn validate(&self) -> Result<(), E> {
        let (w, d, r) = (
            self.history_window_size,
            self.downshift_overrun_frames,
            self.recovery_clean_frames,
        );
        if !(4..=512).contains(&w) {
            return Err(E::InvalidCapacityOrThreshold("步调调控器滑动窗口", w));
        }
        if d == 0 || r < d {
            return Err(E::InvalidCapacityOrThreshold(
                "步调迟滞帧数阈值",
                usize::from(d),
            ));
        }
        let (ov, rc) = (
            self.overrun_threshold_permille,
            self.recovery_headroom_permille,
        );
        if ov == 0 || ov > 1000 || rc == 0 || rc >= ov {
            return Err(E::InvalidPermilleValue(
                "recovery_headroom_permille",
                rc,
                ov.saturating_sub(1),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameExecutionSample {
    pub frame_seq: u64,
    pub actual_gpu_us: u32,
    pub actual_cpu_us: u32,
    pub planned_gpu_pool_us: u32,
    pub missed_vsync_deadline: bool,
    pub audio_severity: PreemptionRiskSeverity,
    pub per_surface_actual_gpu_us: BTreeMap<u64, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GovernorTelemetrySummary {
    pub sample_count: usize,
    pub p50_gpu_us: u32,
    pub p95_gpu_us: u32,
    pub max_gpu_us: u32,
    pub deadline_miss_rate_permille: u16,
    pub pressure_score_permille: u16,
    pub current_level: PacingDegradeLevel,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FramePacingGovernor {
    config: PacingGovernorConfig,
    pub current_level: PacingDegradeLevel,
    consecutive_overruns: u16,
    consecutive_clean: u16,
    history: VecDeque<FrameExecutionSample>,
    pub total_downshifts: u64,
    pub total_recoveries: u64,
    pub total_missed_deadlines: u64,
    pub total_committed_frames: u64,
}

impl FramePacingGovernor {
    pub fn new(config: PacingGovernorConfig) -> Result<Self, E> {
        config.validate()?;
        Ok(Self {
            config,
            ..Default::default()
        })
    }

    pub fn observe_frame(&mut self, sample: FrameExecutionSample) -> PacingDegradeLevel {
        let util = compute_util_permille(sample.actual_gpu_us, sample.planned_gpu_pool_us);
        self.total_committed_frames = self.total_committed_frames.saturating_add(1);
        self.total_missed_deadlines = self
            .total_missed_deadlines
            .saturating_add(u64::from(sample.missed_vsync_deadline));
        let prev = self.current_level;
        match sample.audio_severity {
            PreemptionRiskSeverity::Violation => {
                self.current_level = PacingDegradeLevel::SuspendedStatic;
                self.consecutive_overruns = 0;
                self.consecutive_clean = 0;
            }
            PreemptionRiskSeverity::Critical => {
                self.current_level = self.current_level.step_down();
                self.consecutive_overruns = 0;
                self.consecutive_clean = 0;
            }
            _ => {
                let overrun =
                    sample.missed_vsync_deadline || util >= self.config.overrun_threshold_permille;
                let clean = !sample.missed_vsync_deadline
                    && sample.audio_severity == PreemptionRiskSeverity::Nominal
                    && util <= self.config.recovery_headroom_permille;
                self.consecutive_overruns = if overrun {
                    self.consecutive_overruns.saturating_add(1)
                } else {
                    0
                };
                self.consecutive_clean = if clean {
                    self.consecutive_clean.saturating_add(1)
                } else {
                    0
                };
                if self.consecutive_overruns >= self.config.downshift_overrun_frames {
                    self.current_level = self.current_level.step_down();
                    self.consecutive_overruns = 0;
                } else if self.consecutive_clean >= self.config.recovery_clean_frames {
                    self.current_level = self.current_level.step_up();
                    self.consecutive_clean = 0;
                }
            }
        }
        if self.current_level > prev {
            self.total_downshifts = self.total_downshifts.saturating_add(1);
        } else if self.current_level < prev {
            self.total_recoveries = self.total_recoveries.saturating_add(1);
        }
        if self.history.len() >= self.config.history_window_size {
            self.history.pop_front();
        }
        self.history.push_back(sample);
        self.current_level
    }

    pub fn telemetry_summary(&self) -> GovernorTelemetrySummary {
        let n = self.history.len();
        if n == 0 {
            return GovernorTelemetrySummary {
                current_level: self.current_level,
                ..Default::default()
            };
        }
        let mut gpus: Vec<u32> = self.history.iter().map(|s| s.actual_gpu_us).collect();
        gpus.sort();
        let misses = self
            .history
            .iter()
            .filter(|s| s.missed_vsync_deadline)
            .count() as u64;
        let util_sum: u64 = self
            .history
            .iter()
            .map(|s| {
                u64::from(compute_util_permille(
                    s.actual_gpu_us,
                    s.planned_gpu_pool_us,
                ))
            })
            .sum();
        let miss_rate = ((misses * 1000) / (n as u64)).min(1000) as u16;
        let avg_util = (util_sum / (n as u64)).min(1000) as u16;
        GovernorTelemetrySummary {
            sample_count: n,
            p50_gpu_us: gpus[(n - 1) / 2],
            p95_gpu_us: gpus[((n - 1) * 95) / 100],
            max_gpu_us: gpus[n - 1],
            deadline_miss_rate_permille: miss_rate,
            pressure_score_permille: avg_util.saturating_add(miss_rate / 2).min(1000),
            current_level: self.current_level,
        }
    }
}

fn compute_util_permille(actual_gpu_us: u32, planned_gpu_pool_us: u32) -> u16 {
    if planned_gpu_pool_us == 0 {
        if actual_gpu_us > 0 { 1000 } else { 0 }
    } else {
        ((u64::from(actual_gpu_us) * 1000) / u64::from(planned_gpu_pool_us)).min(1000) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MeterOverflowPolicy {
    #[default]
    OverwriteOldest,
    DropIncoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterFrameSlot {
    pub sequence: u64,
    pub surface_id: u64,
    pub audio_timestamp_us: u64,
    pub peak_left_millidb: i32,
    pub peak_right_millidb: i32,
    pub rms_left_millidb: i32,
    pub rms_right_millidb: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LockFreeMeterBridge {
    pub ring_capacity: usize,
    pub overflow_policy: MeterOverflowPolicy,
    ring: VecDeque<MeterFrameSlot>,
    last_published_seq: Option<u64>,
    pub total_published: u64,
    pub total_consumed: u64,
    pub total_overwritten_or_dropped: u64,
    pub audio_side_wait_events: u64,
}

impl LockFreeMeterBridge {
    pub fn new(ring_capacity: usize, overflow_policy: MeterOverflowPolicy) -> Result<Self, E> {
        if ring_capacity < 4 || !ring_capacity.is_power_of_two() {
            return Err(E::InvalidCapacityOrThreshold(
                "无锁电平桥接环形缓冲区",
                ring_capacity,
            ));
        }
        Ok(Self {
            ring_capacity,
            overflow_policy,
            ring: VecDeque::with_capacity(ring_capacity),
            ..Default::default()
        })
    }

    pub fn publish_from_audio_thread(&mut self, slot: MeterFrameSlot) -> Result<bool, E> {
        if let Some(prev) = self.last_published_seq
            && slot.sequence <= prev
        {
            return Err(E::NonMonotonicSequence("无锁电平快照", prev, slot.sequence));
        }
        self.last_published_seq = Some(slot.sequence);
        self.total_published = self.total_published.saturating_add(1);
        if self.ring.len() >= self.ring_capacity {
            self.total_overwritten_or_dropped = self.total_overwritten_or_dropped.saturating_add(1);
            return match self.overflow_policy {
                MeterOverflowPolicy::OverwriteOldest => {
                    self.ring.pop_front();
                    self.ring.push_back(slot);
                    Ok(true)
                }
                MeterOverflowPolicy::DropIncoming => Ok(false),
            };
        }
        self.ring.push_back(slot);
        Ok(true)
    }

    pub fn drain_for_ui_thread(&mut self, max_items: usize) -> Vec<MeterFrameSlot> {
        let count = max_items.min(self.ring.len());
        let out: Vec<MeterFrameSlot> = self.ring.drain(..count).collect();
        self.total_consumed = self.total_consumed.saturating_add(out.len() as u64);
        out
    }

    pub fn pending_len(&self) -> usize {
        self.ring.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceInvariantId {
    AudioUiCoreDisjointness,
    ZeroAudioBlockingWaits,
    GpuBudgetNonOversubscription,
    AudioCircuitBreakerActiveGuard,
    VSyncPhaseJitterBounded,
    LockFreeMeterBridgeBounded,
    SurfaceStarvationBounded,
    DeadlineAdherenceWithinCeiling,
}

impl ComplianceInvariantId {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioUiCoreDisjointness => "音频与界面核心严格隔离",
            Self::ZeroAudioBlockingWaits => "音频线程零阻塞等待",
            Self::GpuBudgetNonOversubscription => "图形预算零超额分配",
            Self::AudioCircuitBreakerActiveGuard => "音频熔断保护就绪",
            Self::VSyncPhaseJitterBounded => "垂直同步相位抖动受控",
            Self::LockFreeMeterBridgeBounded => "无锁电平桥容量有界",
            Self::SurfaceStarvationBounded => "可见插件表面防饥饿有界",
            Self::DeadlineAdherenceWithinCeiling => "帧截止期失约率受控",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceInvariantCheck {
    pub invariant_id: ComplianceInvariantId,
    pub passed: bool,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceAuditReport {
    pub all_passed: bool,
    pub checks: BTreeMap<ComplianceInvariantId, ComplianceInvariantCheck>,
    pub governor_summary: GovernorTelemetrySummary,
    pub total_audio_violations: u64,
    pub total_vsync_phase_slips: u64,
}

impl ComplianceAuditReport {
    pub fn failed_invariants(&self) -> Vec<ComplianceInvariantId> {
        self.checks
            .iter()
            .filter_map(|(id, c)| if c.passed { None } else { Some(*id) })
            .collect()
    }

    pub fn format_summary_zh(&self) -> String {
        let status = if self.all_passed {
            "全部通过"
        } else {
            "存在未通过项"
        };
        let mut lines = vec![format!(
            "架构合规审计结论：{}（步调档位：{}，音频违约：{}，相位漂移：{}）",
            status,
            self.governor_summary.current_level.label_zh(),
            self.total_audio_violations,
            self.total_vsync_phase_slips
        )];
        for (id, c) in &self.checks {
            let tag = if c.passed { "通过" } else { "失败" };
            lines.push(format!("- [{}] {}：{}", tag, id.label_zh(), c.detail_zh));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FramePacingEngine {
    pub display_profile: DisplayVSyncProfile,
    pub vsync_tracker: VSyncPhaseTracker,
    pub audio_guard: AudioIsolationGuard,
    pub allocator: FrameBudgetAllocator,
    pub governor: FramePacingGovernor,
    pub meter_bridge: LockFreeMeterBridge,
    latest_audio_report: IsolationGuardReport,
    last_planned_seq: Option<u64>,
    oversubscription_incidents: u64,
}

impl FramePacingEngine {
    pub fn new(
        display_profile: DisplayVSyncProfile,
        audio_spec: AudioThreadIsolationSpec,
        budget_policy: BudgetAllocationPolicy,
        governor_config: PacingGovernorConfig,
        meter_ring_capacity: usize,
    ) -> Result<Self, E> {
        display_profile.validate()?;
        Ok(Self {
            vsync_tracker: VSyncPhaseTracker::new(&display_profile)?,
            audio_guard: AudioIsolationGuard::new(audio_spec)?,
            allocator: FrameBudgetAllocator::new(display_profile.display_id, budget_policy)?,
            governor: FramePacingGovernor::new(governor_config)?,
            meter_bridge: LockFreeMeterBridge::new(
                meter_ring_capacity,
                MeterOverflowPolicy::OverwriteOldest,
            )?,
            display_profile,
            latest_audio_report: IsolationGuardReport::nominal(0),
            last_planned_seq: None,
            oversubscription_incidents: 0,
        })
    }

    pub fn studio_default(display_id: u32) -> Result<Self, E> {
        Self::new(
            DisplayVSyncProfile::standard_60hz(display_id),
            AudioThreadIsolationSpec::studio_realtime_default(),
            BudgetAllocationPolicy::studio_default(),
            PacingGovernorConfig::studio_default(),
            64,
        )
    }

    pub fn ingest_audio_telemetry(
        &mut self,
        telemetry: &AudioCallbackTelemetry,
    ) -> IsolationGuardReport {
        let report = self.audio_guard.evaluate(telemetry);
        self.latest_audio_report = report.clone();
        report
    }

    pub fn plan_next_frame(&mut self, seq: u64, vsync_us: u64) -> Result<FrameBudgetPlan, E> {
        if let Some(prev) = self.last_planned_seq
            && seq <= prev
        {
            return Err(E::NonMonotonicSequence("渲染帧", prev, seq));
        }
        let _ = self.vsync_tracker.observe_vsync(vsync_us)?;
        let dl = self.display_profile.compute_deadline_window(seq, vsync_us);
        let res = self.allocator.allocate_frame(
            &self.display_profile,
            dl,
            self.governor.current_level,
            &self.latest_audio_report,
        );
        if res.is_ok() {
            self.last_planned_seq = Some(seq);
        } else if matches!(res, Err(E::BudgetOversubscriptionDetected(_, _))) {
            self.oversubscription_incidents = self.oversubscription_incidents.saturating_add(1);
        }
        res
    }

    pub fn commit_frame_result(
        &mut self,
        sample: FrameExecutionSample,
    ) -> Result<PacingDegradeLevel, E> {
        for (id, gpu_us) in &sample.per_surface_actual_gpu_us {
            if self.allocator.surface_record(*id).is_some() {
                self.allocator.record_surface_actual_gpu(*id, *gpu_us)?;
            }
        }
        Ok(self.governor.observe_frame(sample))
    }

    pub fn run_compliance_audit(&self) -> ComplianceAuditReport {
        use ComplianceInvariantId as I;
        let sp = &self.audio_guard.spec;
        let sum = self.governor.telemetry_summary();
        let cap = self
            .allocator
            .policy
            .max_consecutive_skips_before_starvation_relief
            .saturating_mul(2);
        let (bw, av) = (
            self.meter_bridge.audio_side_wait_events,
            self.audio_guard.total_violation_count,
        );
        let (ej, st) = (
            self.vsync_tracker.ewma_jitter_us,
            self.vsync_tracker.slip_tolerance_us,
        );
        let (pl, rc) = (
            self.meter_bridge.pending_len(),
            self.meter_bridge.ring_capacity,
        );
        let (ms, mr) = (
            self.allocator.max_observed_consecutive_skips,
            sum.deadline_miss_rate_permille,
        );
        let dj =
            sp.mode != AudioIsolationMode::StrictZeroPreemption || sp.is_core_affinity_disjoint();
        let gd = sp.forbid_blocking_gpu_fence_on_audio
            && sp.forbid_shared_mutex_with_audio
            && sp.require_lockfree_spsc_meter_ring;
        let ov = self.oversubscription_incidents;
        let mut checks = BTreeMap::new();
        let mut put = |id, passed, detail_zh| {
            checks.insert(
                id,
                ComplianceInvariantCheck {
                    invariant_id: id,
                    passed,
                    detail_zh,
                },
            );
        };
        put(
            I::AudioUiCoreDisjointness,
            dj,
            String::from("音频实时核心与界面图形核心严格隔离"),
        );
        put(
            I::ZeroAudioBlockingWaits,
            bw == 0 && av == 0,
            format!("桥等待 {} 次，违约 {} 次", bw, av),
        );
        put(
            I::GpuBudgetNonOversubscription,
            ov == 0,
            format!("预算超额 {} 次", ov),
        );
        put(
            I::AudioCircuitBreakerActiveGuard,
            gd,
            String::from("围栏禁阻、互斥锁隔离与无锁桥均已启用"),
        );
        put(
            I::VSyncPhaseJitterBounded,
            ej <= st,
            format!("抖动 {} / {} 微秒", ej, st),
        );
        put(
            I::LockFreeMeterBridgeBounded,
            pl <= rc,
            format!("队列 {} / {}", pl, rc),
        );
        put(
            I::SurfaceStarvationBounded,
            ms <= cap,
            format!("最大连续跳帧 {} / {}", ms, cap),
        );
        put(
            I::DeadlineAdherenceWithinCeiling,
            mr <= 50,
            format!("失约率 {} 千分比", mr),
        );
        ComplianceAuditReport {
            all_passed: checks.values().all(|c| c.passed),
            checks,
            governor_summary: sum,
            total_audio_violations: av,
            total_vsync_phase_slips: self.vsync_tracker.phase_slip_count,
        }
    }
}

#[cfg(test)]
mod tests;
