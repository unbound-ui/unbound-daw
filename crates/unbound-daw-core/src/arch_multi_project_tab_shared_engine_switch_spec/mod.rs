use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SUPPORTED_TABS_LIMIT: usize = 64;
const MIN_SUPPORTED_SAMPLE_RATE: u32 = 8_000;
const MAX_SUPPORTED_SAMPLE_RATE: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MIN_TEMPO_BPM: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectTabId(u64);

impl ProjectTabId {
    pub fn new(raw: u64) -> Result<Self, TabEngineError> {
        if raw == 0 {
            return Err(TabEngineError::InvalidIdentifier {
                field: "标签页编号",
            });
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ProjectTabId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineEpoch(u64);

impl EngineEpoch {
    pub fn initial() -> Self {
        Self(1)
    }

    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for EngineEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(u32);

impl SampleRateHz {
    pub fn new(hz: u32) -> Result<Self, TabEngineError> {
        if !(MIN_SUPPORTED_SAMPLE_RATE..=MAX_SUPPORTED_SAMPLE_RATE).contains(&hz) {
            return Err(TabEngineError::InvalidSampleRate { hz });
        }
        Ok(Self(hz))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for SampleRateHz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Hz", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferSizeFrames(u32);

impl BufferSizeFrames {
    pub fn new(frames: u32) -> Result<Self, TabEngineError> {
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&frames) || !frames.is_power_of_two() {
            return Err(TabEngineError::InvalidBufferSize { frames });
        }
        Ok(Self(frames))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for BufferSizeFrames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 帧", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TabLifecycleState {
    Loading,
    Ready,
    Active,
    Draining,
    SuspendedMuted,
    BackgroundPlayable,
    Closing,
    Closed,
    Faulted,
}

impl TabLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Loading => "加载中",
            Self::Ready => "就绪",
            Self::Active => "前台激活",
            Self::Draining => "淡出排空",
            Self::SuspendedMuted => "后台静音挂起",
            Self::BackgroundPlayable => "后台持续播放",
            Self::Closing => "关闭中",
            Self::Closed => "已关闭",
            Self::Faulted => "异常故障",
        }
    }

    pub fn is_open(self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub fn is_audible(self) -> bool {
        matches!(
            self,
            Self::Active | Self::Draining | Self::BackgroundPlayable
        )
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::Loading => 1,
            Self::Ready => 2,
            Self::Active => 3,
            Self::Draining => 4,
            Self::SuspendedMuted => 5,
            Self::BackgroundPlayable => 6,
            Self::Closing => 7,
            Self::Closed => 8,
            Self::Faulted => 9,
        }
    }
}

impl fmt::Display for TabLifecycleState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EngineRoutingMode {
    ExclusiveForeground,
    SharedBackgroundKeepAlive,
    MultiTabMixBus,
}

impl EngineRoutingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExclusiveForeground => "前台独占引擎",
            Self::SharedBackgroundKeepAlive => "共享保活引擎",
            Self::MultiTabMixBus => "多标签混音母线",
        }
    }

    pub fn allows_concurrent_audio(self) -> bool {
        matches!(self, Self::MultiTabMixBus)
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::ExclusiveForeground => 1,
            Self::SharedBackgroundKeepAlive => 2,
            Self::MultiTabMixBus => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SuspensionPolicy {
    MuteAndFreezeDsp,
    MuteKeepMetering,
    KeepPlayingBackground,
    ReleasePluginMemory,
}

impl SuspensionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MuteAndFreezeDsp => "静音并冻结信号处理",
            Self::MuteKeepMetering => "静音但保留电平计量",
            Self::KeepPlayingBackground => "保持后台发声",
            Self::ReleasePluginMemory => "静音并释放插件内存",
        }
    }

    pub fn freezes_dsp(self) -> bool {
        matches!(self, Self::MuteAndFreezeDsp | Self::ReleasePluginMemory)
    }

    pub fn releases_memory(self) -> bool {
        matches!(self, Self::ReleasePluginMemory)
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::MuteAndFreezeDsp => 1,
            Self::MuteKeepMetering => 2,
            Self::KeepPlayingBackground => 3,
            Self::ReleasePluginMemory => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchTrigger {
    UserClickTab,
    KeyboardShortcut,
    AutoFallbackAfterClose,
    CrashRecoveryRestore,
    ApiSwitchRequest,
}

impl SwitchTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserClickTab => "点击标签切换",
            Self::KeyboardShortcut => "快捷键切换",
            Self::AutoFallbackAfterClose => "关闭后自动回退",
            Self::CrashRecoveryRestore => "崩溃恢复切换",
            Self::ApiSwitchRequest => "接口请求切换",
        }
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::UserClickTab => 1,
            Self::KeyboardShortcut => 2,
            Self::AutoFallbackAfterClose => 3,
            Self::CrashRecoveryRestore => 4,
            Self::ApiSwitchRequest => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TabPriority {
    Foreground,
    PinnedKeepWarm,
    RecentWarm,
    IdleCold,
}

impl TabPriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Foreground => "前台优先",
            Self::PinnedKeepWarm => "置顶常驻热备",
            Self::RecentWarm => "近期热备",
            Self::IdleCold => "空闲冷备",
        }
    }

    pub fn eviction_rank(self) -> u8 {
        match self {
            Self::IdleCold => 0,
            Self::RecentWarm => 1,
            Self::PinnedKeepWarm => 2,
            Self::Foreground => 3,
        }
    }

    pub fn is_evictable(self) -> bool {
        matches!(self, Self::IdleCold | Self::RecentWarm)
    }

    pub fn tag_code(self) -> u8 {
        match self {
            Self::Foreground => 4,
            Self::PinnedKeepWarm => 3,
            Self::RecentWarm => 2,
            Self::IdleCold => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabEngineError {
    InvalidIdentifier {
        field: &'static str,
    },
    InvalidTextField {
        field: &'static str,
        reason: &'static str,
    },
    InvalidSampleRate {
        hz: u32,
    },
    InvalidBufferSize {
        frames: u32,
    },
    InvalidChannelCount {
        label: &'static str,
        count: u16,
    },
    InvalidBudgetValue {
        field: &'static str,
        reason: &'static str,
    },
    InvalidTempo {
        bpm_display: String,
    },
    InvalidIndex {
        index: usize,
        len: usize,
    },
    TabNotFound {
        tab_id: ProjectTabId,
    },
    DuplicateProjectUri {
        uri: String,
    },
    MaxOpenTabsReached {
        limit: usize,
    },
    BudgetMemoryExceeded {
        required_mb: u32,
        budget_mb: u32,
    },
    BudgetCpuExceeded {
        required_pct: u32,
        budget_pct: u32,
    },
    InvalidStateTransition {
        tab_id: ProjectTabId,
        from: TabLifecycleState,
        action: &'static str,
    },
    SwitchAlreadyPending {
        from_tab: ProjectTabId,
        to_tab: ProjectTabId,
    },
    NoPendingSwitch,
    DirtyTabCloseDenied {
        tab_id: ProjectTabId,
    },
    ExclusiveHardwareConflict {
        active_tab: ProjectTabId,
        target_tab: ProjectTabId,
    },
    UnsupportedSampleRate {
        hz: u32,
    },
}

impl fmt::Display for TabEngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field } => write!(f, "无效的{}：必须大于零", field),
            Self::InvalidTextField { field, reason } => write!(f, "{}校验失败：{}", field, reason),
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "不支持的采样率 {} Hz（有效范围 {}-{} Hz）",
                    hz, MIN_SUPPORTED_SAMPLE_RATE, MAX_SUPPORTED_SAMPLE_RATE
                )
            }
            Self::InvalidBufferSize { frames } => {
                write!(
                    f,
                    "无效的缓冲区大小 {} 帧（必须为 {} 至 {} 之间的二次幂）",
                    frames, MIN_BUFFER_FRAMES, MAX_BUFFER_FRAMES
                )
            }
            Self::InvalidChannelCount { label, count } => {
                write!(f, "无效的{}声道数：{}", label, count)
            }
            Self::InvalidBudgetValue { field, reason } => {
                write!(f, "资源预算参数{}无效：{}", field, reason)
            }
            Self::InvalidTempo { bpm_display } => {
                write!(f, "无效的速度值 {}（有效范围 10.0-999.0 BPM）", bpm_display)
            }
            Self::InvalidIndex { index, len } => {
                write!(f, "标签页索引 {} 越界（当前数量 {}）", index, len)
            }
            Self::TabNotFound { tab_id } => write!(f, "未找到编号为 {} 的工程标签页", tab_id),
            Self::DuplicateProjectUri { uri } => write!(f, "工程路径已打开：{}", uri),
            Self::MaxOpenTabsReached { limit } => {
                write!(f, "已达到同时打开工程标签页上限（{} 个）", limit)
            }
            Self::BudgetMemoryExceeded {
                required_mb,
                budget_mb,
            } => write!(
                f,
                "内存预算不足：需要 {} MB，可用上限 {} MB",
                required_mb, budget_mb
            ),
            Self::BudgetCpuExceeded {
                required_pct,
                budget_pct,
            } => write!(
                f,
                "处理器负载预算不足：需要 {}%，可用上限 {}%",
                required_pct, budget_pct
            ),
            Self::InvalidStateTransition {
                tab_id,
                from,
                action,
            } => write!(
                f,
                "标签页 {} 当前处于「{}」状态，不允许执行「{}」",
                tab_id, from, action
            ),
            Self::SwitchAlreadyPending { from_tab, to_tab } => {
                write!(f, "当前已有正在进行的切换事务：{} -> {}", from_tab, to_tab)
            }
            Self::NoPendingSwitch => write!(f, "当前没有待提交或待取消的切换事务"),
            Self::DirtyTabCloseDenied { tab_id } => {
                write!(f, "标签页 {} 存在未保存修改，已拒绝直接关闭", tab_id)
            }
            Self::ExclusiveHardwareConflict {
                active_tab,
                target_tab,
            } => write!(
                f,
                "标签页 {} 与目标标签页 {} 存在独占硬件冲突，禁止后台并发发声",
                active_tab, target_tab
            ),
            Self::UnsupportedSampleRate { hz } => {
                write!(f, "共享引擎配置未允许采样率 {} Hz", hz)
            }
        }
    }
}

impl Error for TabEngineError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDeviceProfile {
    pub sample_rate: SampleRateHz,
    pub buffer_size: BufferSizeFrames,
    pub output_channels: u16,
    pub input_channels: u16,
    pub exclusive_mode: bool,
}

impl AudioDeviceProfile {
    pub fn new(
        sample_rate: SampleRateHz,
        buffer_size: BufferSizeFrames,
        output_channels: u16,
        input_channels: u16,
        exclusive_mode: bool,
    ) -> Result<Self, TabEngineError> {
        if output_channels == 0 || output_channels > 128 {
            return Err(TabEngineError::InvalidChannelCount {
                label: "输出",
                count: output_channels,
            });
        }
        if input_channels > 128 {
            return Err(TabEngineError::InvalidChannelCount {
                label: "输入",
                count: input_channels,
            });
        }
        Ok(Self {
            sample_rate,
            buffer_size,
            output_channels,
            input_channels,
            exclusive_mode,
        })
    }

    pub fn latency_ms_estimate(&self) -> f64 {
        (f64::from(self.buffer_size.get()) / f64::from(self.sample_rate.get())) * 1000.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineResourceBudget {
    pub max_open_tabs: usize,
    pub max_warm_dsp_tabs: usize,
    pub max_total_memory_mb: u32,
    pub max_active_cpu_percent: u32,
    pub drain_timeout_ms: u32,
    pub tail_fade_ms: u32,
}

impl EngineResourceBudget {
    pub fn default_desktop() -> Self {
        Self {
            max_open_tabs: 12,
            max_warm_dsp_tabs: 3,
            max_total_memory_mb: 8_192,
            max_active_cpu_percent: 85,
            drain_timeout_ms: 250,
            tail_fade_ms: 40,
        }
    }

    pub fn validate(&self) -> Result<(), TabEngineError> {
        if self.max_open_tabs == 0 || self.max_open_tabs > MAX_SUPPORTED_TABS_LIMIT {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "最大打开标签页数",
                reason: "必须在 1 至 64 之间",
            });
        }
        if self.max_warm_dsp_tabs == 0 || self.max_warm_dsp_tabs > self.max_open_tabs {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "最大热备信号处理页数",
                reason: "必须大于零且不超过最大打开标签页数",
            });
        }
        if self.max_total_memory_mb < 256 {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "总内存上限",
                reason: "不得低于 256 MB",
            });
        }
        if self.max_active_cpu_percent == 0 || self.max_active_cpu_percent > 100 {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "处理器负载上限",
                reason: "必须在 1% 至 100% 之间",
            });
        }
        if self.drain_timeout_ms == 0 || self.drain_timeout_ms > 10_000 {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "排空超时时间",
                reason: "必须在 1 至 10000 毫秒之间",
            });
        }
        if self.tail_fade_ms > self.drain_timeout_ms {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "尾音淡出时间",
                reason: "不得大于排空超时时间",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectResourceFootprint {
    pub track_count: u32,
    pub plugin_count: u32,
    pub estimated_memory_mb: u32,
    pub estimated_cpu_percent: u32,
    pub tail_duration_ms: u32,
    pub requires_exclusive_hardware: bool,
}

impl ProjectResourceFootprint {
    pub fn new(
        track_count: u32,
        plugin_count: u32,
        estimated_memory_mb: u32,
        estimated_cpu_percent: u32,
        tail_duration_ms: u32,
        requires_exclusive_hardware: bool,
    ) -> Result<Self, TabEngineError> {
        if estimated_cpu_percent > 100 {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "工程预估处理器负载",
                reason: "不得超过 100%",
            });
        }
        Ok(Self {
            track_count,
            plugin_count,
            estimated_memory_mb,
            estimated_cpu_percent,
            tail_duration_ms,
            requires_exclusive_hardware,
        })
    }

    pub fn lightweight_stereo() -> Self {
        Self {
            track_count: 8,
            plugin_count: 4,
            estimated_memory_mb: 256,
            estimated_cpu_percent: 12,
            tail_duration_ms: 80,
            requires_exclusive_hardware: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabEngineSwitchConfig {
    pub budget: EngineResourceBudget,
    pub allowed_sample_rates: BTreeSet<SampleRateHz>,
    pub default_routing_mode: EngineRoutingMode,
    pub default_suspension_policy: SuspensionPolicy,
    pub crossfade_ms: u32,
    pub max_switch_history: usize,
    pub auto_suspend_idle_ms: u64,
    pub enforce_device_reconfig_on_mismatch: bool,
    pub allow_dirty_eviction: bool,
}

impl TabEngineSwitchConfig {
    pub fn default_studio() -> Result<Self, TabEngineError> {
        let mut allowed_sample_rates = BTreeSet::new();
        allowed_sample_rates.insert(SampleRateHz::new(44_100)?);
        allowed_sample_rates.insert(SampleRateHz::new(48_000)?);
        allowed_sample_rates.insert(SampleRateHz::new(88_200)?);
        allowed_sample_rates.insert(SampleRateHz::new(96_000)?);
        allowed_sample_rates.insert(SampleRateHz::new(192_000)?);
        let config = Self {
            budget: EngineResourceBudget::default_desktop(),
            allowed_sample_rates,
            default_routing_mode: EngineRoutingMode::SharedBackgroundKeepAlive,
            default_suspension_policy: SuspensionPolicy::MuteAndFreezeDsp,
            crossfade_ms: 30,
            max_switch_history: 128,
            auto_suspend_idle_ms: 300_000,
            enforce_device_reconfig_on_mismatch: true,
            allow_dirty_eviction: false,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), TabEngineError> {
        self.budget.validate()?;
        if self.allowed_sample_rates.is_empty() {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "允许采样率集合",
                reason: "至少需要包含一个有效采样率",
            });
        }
        if self.max_switch_history == 0 || self.max_switch_history > 4_096 {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "切换历史保留条数",
                reason: "必须在 1 至 4096 之间",
            });
        }
        if self.crossfade_ms > self.budget.drain_timeout_ms {
            return Err(TabEngineError::InvalidBudgetValue {
                field: "交叉淡化时长",
                reason: "不得超过排空超时时间",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportSnapshot {
    pub playhead_frame: u64,
    pub playing: bool,
    pub loop_enabled: bool,
    pub tempo_bpm: f64,
}

impl TransportSnapshot {
    pub fn stopped_default() -> Self {
        Self {
            playhead_frame: 0,
            playing: false,
            loop_enabled: false,
            tempo_bpm: 120.0,
        }
    }

    pub fn validated(
        playhead_frame: u64,
        playing: bool,
        loop_enabled: bool,
        tempo_bpm: f64,
    ) -> Result<Self, TabEngineError> {
        if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
            return Err(TabEngineError::InvalidTempo {
                bpm_display: format!("{:.2}", tempo_bpm),
            });
        }
        Ok(Self {
            playhead_frame,
            playing,
            loop_enabled,
            tempo_bpm,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTabRecord {
    pub tab_id: ProjectTabId,
    pub title: String,
    pub project_uri: String,
    pub state: TabLifecycleState,
    pub priority: TabPriority,
    pub routing_mode: EngineRoutingMode,
    pub suspension_policy: SuspensionPolicy,
    pub sample_rate: SampleRateHz,
    pub buffer_size: BufferSizeFrames,
    pub gain_attenuation_db: f64,
    pub dsp_frozen: bool,
    pub plugin_memory_released: bool,
    pub metering_enabled: bool,
    pub dirty: bool,
    pub last_active_ms: u64,
    pub drain_elapsed_ms: u32,
    pub switch_in_count: u64,
    pub attached_epoch: Option<EngineEpoch>,
    pub transport: TransportSnapshot,
    pub footprint: ProjectResourceFootprint,
    pub needs_device_reconfig: bool,
    pub last_notice_zh: String,
}

impl ProjectTabRecord {
    pub fn effective_memory_mb(&self) -> u32 {
        if self.state == TabLifecycleState::Closed {
            return 0;
        }
        if self.plugin_memory_released {
            return self.footprint.estimated_memory_mb / 4;
        }
        self.footprint.estimated_memory_mb
    }

    pub fn effective_cpu_percent(&self) -> u32 {
        match self.state {
            TabLifecycleState::Active | TabLifecycleState::Draining => {
                self.footprint.estimated_cpu_percent
            }
            TabLifecycleState::BackgroundPlayable => self.footprint.estimated_cpu_percent,
            TabLifecycleState::SuspendedMuted if self.metering_enabled => {
                (self.footprint.estimated_cpu_percent / 8).max(1)
            }
            TabLifecycleState::SuspendedMuted if !self.dsp_frozen => {
                (self.footprint.estimated_cpu_percent / 4).max(1)
            }
            _ => 0,
        }
    }

    pub fn is_warm_dsp(&self) -> bool {
        self.state.is_open()
            && !self.dsp_frozen
            && !self.plugin_memory_released
            && matches!(
                self.state,
                TabLifecycleState::Active
                    | TabLifecycleState::Draining
                    | TabLifecycleState::BackgroundPlayable
                    | TabLifecycleState::SuspendedMuted
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchStage {
    Planned,
    DrainingOutgoing,
    ReconfiguringDevice,
    ActivatingIncoming,
    Committed,
    Cancelled,
}

impl SwitchStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Planned => "已规划",
            Self::DrainingOutgoing => "旧工程淡出排空",
            Self::ReconfiguringDevice => "音频设备重配",
            Self::ActivatingIncoming => "新工程激活中",
            Self::Committed => "已提交完成",
            Self::Cancelled => "已取消回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineReconfigAction {
    pub sample_rate_changed: bool,
    pub buffer_size_changed: bool,
    pub target_sample_rate: SampleRateHz,
    pub target_buffer_size: BufferSizeFrames,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchPlan {
    pub from_tab: Option<ProjectTabId>,
    pub to_tab: ProjectTabId,
    pub trigger: SwitchTrigger,
    pub drain_duration_ms: u32,
    pub outgoing_policy: Option<SuspensionPolicy>,
    pub reconfig: EngineReconfigAction,
    pub projected_epoch: EngineEpoch,
    pub eviction_candidates: Vec<ProjectTabId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingSwitch {
    pub plan: SwitchPlan,
    pub stage: SwitchStage,
    pub elapsed_ms: u32,
    pub started_at_ms: u64,
    pub outgoing_was_playing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchAuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub from_tab: Option<ProjectTabId>,
    pub to_tab: ProjectTabId,
    pub trigger: SwitchTrigger,
    pub epoch: EngineEpoch,
    pub drain_used_ms: u32,
    pub device_reconfigured: bool,
    pub outgoing_final_state: Option<TabLifecycleState>,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionCandidate {
    pub tab_id: ProjectTabId,
    pub priority: TabPriority,
    pub last_active_ms: u64,
    pub memory_mb: u32,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineHealthReport {
    pub total_open_tabs: usize,
    pub active_tab: Option<ProjectTabId>,
    pub suspended_tabs: usize,
    pub background_playable_tabs: usize,
    pub warm_dsp_tabs: usize,
    pub total_memory_mb: u32,
    pub memory_budget_mb: u32,
    pub active_cpu_percent: u32,
    pub cpu_budget_percent: u32,
    pub pending_switch_present: bool,
    pub device_reconfig_pending_tabs: Vec<ProjectTabId>,
    pub violations_zh: Vec<String>,
}

impl EngineHealthReport {
    pub fn is_healthy(&self) -> bool {
        self.violations_zh.is_empty()
    }
}

pub fn compute_drain_gain_db(elapsed_ms: u32, duration_ms: u32) -> f64 {
    if duration_ms == 0 || elapsed_ms >= duration_ms {
        return MIN_GAIN_DB;
    }
    if elapsed_ms == 0 {
        return 0.0;
    }
    let ratio = f64::from(elapsed_ms) / f64::from(duration_ms);
    let remaining = (1.0 - ratio).clamp(0.0, 1.0);
    if remaining <= 0.000_001 {
        return MIN_GAIN_DB;
    }
    let curved = remaining.sqrt();
    let db = 20.0 * curved.log10();
    db.max(MIN_GAIN_DB)
}

fn validate_non_empty_text(value: &str, field: &'static str) -> Result<String, TabEngineError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(TabEngineError::InvalidTextField {
            field,
            reason: "不能为空",
        });
    }
    if trimmed.chars().count() > 256 {
        return Err(TabEngineError::InvalidTextField {
            field,
            reason: "长度不得超过 256 个字符",
        });
    }
    Ok(trimmed.to_string())
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Debug, Clone)]
pub struct MultiProjectTabCoordinator {
    config: TabEngineSwitchConfig,
    device_profile: AudioDeviceProfile,
    engine_epoch: EngineEpoch,
    next_tab_raw_id: u64,
    next_audit_seq: u64,
    clock_ms: u64,
    tabs: BTreeMap<ProjectTabId, ProjectTabRecord>,
    tab_order: Vec<ProjectTabId>,
    uri_index: BTreeMap<String, ProjectTabId>,
    active_tab: Option<ProjectTabId>,
    background_audio_tabs: BTreeSet<ProjectTabId>,
    pending_switch: Option<PendingSwitch>,
    switch_history: Vec<SwitchAuditEntry>,
}

impl MultiProjectTabCoordinator {
    pub fn new(
        config: TabEngineSwitchConfig,
        device_profile: AudioDeviceProfile,
    ) -> Result<Self, TabEngineError> {
        config.validate()?;
        if !config
            .allowed_sample_rates
            .contains(&device_profile.sample_rate)
        {
            return Err(TabEngineError::UnsupportedSampleRate {
                hz: device_profile.sample_rate.get(),
            });
        }
        Ok(Self {
            config,
            device_profile,
            engine_epoch: EngineEpoch::initial(),
            next_tab_raw_id: 1,
            next_audit_seq: 1,
            clock_ms: 0,
            tabs: BTreeMap::new(),
            tab_order: Vec::new(),
            uri_index: BTreeMap::new(),
            active_tab: None,
            background_audio_tabs: BTreeSet::new(),
            pending_switch: None,
            switch_history: Vec::new(),
        })
    }

    pub fn config(&self) -> &TabEngineSwitchConfig {
        &self.config
    }

    pub fn device_profile(&self) -> &AudioDeviceProfile {
        &self.device_profile
    }

    pub fn engine_epoch(&self) -> EngineEpoch {
        self.engine_epoch
    }

    pub fn clock_ms(&self) -> u64 {
        self.clock_ms
    }

    pub fn advance_clock(&mut self, delta_ms: u64) {
        self.clock_ms = self.clock_ms.saturating_add(delta_ms);
    }

    pub fn active_tab(&self) -> Option<ProjectTabId> {
        self.active_tab
    }

    pub fn pending_switch(&self) -> Option<&PendingSwitch> {
        self.pending_switch.as_ref()
    }

    pub fn tab_order(&self) -> &[ProjectTabId] {
        &self.tab_order
    }

    pub fn tab(&self, tab_id: ProjectTabId) -> Option<&ProjectTabRecord> {
        self.tabs.get(&tab_id)
    }

    pub fn open_tab_count(&self) -> usize {
        self.tab_order.len()
    }

    pub fn background_audio_tabs(&self) -> &BTreeSet<ProjectTabId> {
        &self.background_audio_tabs
    }

    pub fn switch_history(&self) -> &[SwitchAuditEntry] {
        &self.switch_history
    }

    pub fn total_memory_mb(&self) -> u32 {
        self.tabs.values().fold(0u32, |acc, rec| {
            acc.saturating_add(rec.effective_memory_mb())
        })
    }

    pub fn total_active_cpu_percent(&self) -> u32 {
        self.tabs.values().fold(0u32, |acc, rec| {
            acc.saturating_add(rec.effective_cpu_percent())
        })
    }

    pub fn warm_dsp_tab_count(&self) -> usize {
        self.tabs.values().filter(|rec| rec.is_warm_dsp()).count()
    }

    pub fn open_tab(
        &mut self,
        title: &str,
        project_uri: &str,
        footprint: ProjectResourceFootprint,
        sample_rate: SampleRateHz,
        buffer_size: BufferSizeFrames,
        priority: TabPriority,
    ) -> Result<ProjectTabId, TabEngineError> {
        let title = validate_non_empty_text(title, "工程标题")?;
        let uri = validate_non_empty_text(project_uri, "工程路径")?;
        if self.uri_index.contains_key(&uri) {
            return Err(TabEngineError::DuplicateProjectUri { uri });
        }
        if !self.config.allowed_sample_rates.contains(&sample_rate) {
            return Err(TabEngineError::UnsupportedSampleRate {
                hz: sample_rate.get(),
            });
        }
        if self.tab_order.len() >= self.config.budget.max_open_tabs {
            return Err(TabEngineError::MaxOpenTabsReached {
                limit: self.config.budget.max_open_tabs,
            });
        }
        let required_memory = self
            .total_memory_mb()
            .saturating_add(footprint.estimated_memory_mb);
        if required_memory > self.config.budget.max_total_memory_mb {
            return Err(TabEngineError::BudgetMemoryExceeded {
                required_mb: required_memory,
                budget_mb: self.config.budget.max_total_memory_mb,
            });
        }
        let tab_id = ProjectTabId::new(self.next_tab_raw_id)?;
        self.next_tab_raw_id = self.next_tab_raw_id.saturating_add(1);
        let effective_priority = if priority == TabPriority::Foreground {
            TabPriority::RecentWarm
        } else {
            priority
        };
        let needs_device_reconfig = sample_rate != self.device_profile.sample_rate
            || buffer_size != self.device_profile.buffer_size;
        let record = ProjectTabRecord {
            tab_id,
            title,
            project_uri: uri.clone(),
            state: TabLifecycleState::Loading,
            priority: effective_priority,
            routing_mode: self.config.default_routing_mode,
            suspension_policy: self.config.default_suspension_policy,
            sample_rate,
            buffer_size,
            gain_attenuation_db: MIN_GAIN_DB,
            dsp_frozen: true,
            plugin_memory_released: false,
            metering_enabled: false,
            dirty: false,
            last_active_ms: self.clock_ms,
            drain_elapsed_ms: 0,
            switch_in_count: 0,
            attached_epoch: None,
            transport: TransportSnapshot::stopped_default(),
            footprint,
            needs_device_reconfig,
            last_notice_zh: String::from("工程已创建并进入加载队列"),
        };
        self.tabs.insert(tab_id, record);
        self.tab_order.push(tab_id);
        self.uri_index.insert(uri, tab_id);
        Ok(tab_id)
    }

    pub fn mark_tab_ready(&mut self, tab_id: ProjectTabId) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        if rec.state != TabLifecycleState::Loading && rec.state != TabLifecycleState::Faulted {
            return Err(TabEngineError::InvalidStateTransition {
                tab_id,
                from: rec.state,
                action: "标记就绪",
            });
        }
        rec.state = TabLifecycleState::Ready;
        rec.gain_attenuation_db = MIN_GAIN_DB;
        rec.dsp_frozen = true;
        rec.drain_elapsed_ms = 0;
        rec.last_notice_zh = String::from("工程加载完成，等待激活");
        Ok(())
    }

    pub fn mark_tab_faulted(
        &mut self,
        tab_id: ProjectTabId,
        reason_zh: &str,
    ) -> Result<(), TabEngineError> {
        let reason = validate_non_empty_text(reason_zh, "故障说明")?;
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        if rec.state == TabLifecycleState::Closed {
            return Err(TabEngineError::InvalidStateTransition {
                tab_id,
                from: rec.state,
                action: "标记故障",
            });
        }
        rec.state = TabLifecycleState::Faulted;
        rec.gain_attenuation_db = MIN_GAIN_DB;
        rec.dsp_frozen = true;
        rec.transport.playing = false;
        rec.last_notice_zh = reason;
        self.background_audio_tabs.remove(&tab_id);
        if self.active_tab == Some(tab_id) {
            self.active_tab = None;
        }
        Ok(())
    }

    pub fn set_tab_dirty(
        &mut self,
        tab_id: ProjectTabId,
        dirty: bool,
    ) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        rec.dirty = dirty;
        Ok(())
    }

    pub fn set_tab_priority(
        &mut self,
        tab_id: ProjectTabId,
        priority: TabPriority,
    ) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        if rec.state == TabLifecycleState::Active && priority != TabPriority::Foreground {
            return Err(TabEngineError::InvalidStateTransition {
                tab_id,
                from: rec.state,
                action: "降低前台激活页优先级",
            });
        }
        rec.priority = priority;
        Ok(())
    }

    pub fn set_tab_routing_mode(
        &mut self,
        tab_id: ProjectTabId,
        mode: EngineRoutingMode,
    ) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        rec.routing_mode = mode;
        Ok(())
    }

    pub fn set_tab_background_policy(
        &mut self,
        tab_id: ProjectTabId,
        policy: SuspensionPolicy,
    ) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        rec.suspension_policy = policy;
        if rec.state == TabLifecycleState::BackgroundPlayable
            && policy != SuspensionPolicy::KeepPlayingBackground
        {
            rec.state = TabLifecycleState::SuspendedMuted;
            rec.gain_attenuation_db = MIN_GAIN_DB;
            rec.dsp_frozen = policy.freezes_dsp();
            rec.plugin_memory_released = policy.releases_memory();
            rec.metering_enabled = policy == SuspensionPolicy::MuteKeepMetering;
            rec.last_notice_zh = String::from("策略变更，已由后台发声切换为静音挂起");
            self.background_audio_tabs.remove(&tab_id);
        }
        Ok(())
    }

    pub fn update_tab_transport(
        &mut self,
        tab_id: ProjectTabId,
        snapshot: TransportSnapshot,
    ) -> Result<(), TabEngineError> {
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        rec.transport = snapshot;
        Ok(())
    }

    pub fn update_tab_footprint(
        &mut self,
        tab_id: ProjectTabId,
        footprint: ProjectResourceFootprint,
    ) -> Result<(), TabEngineError> {
        let current_mem = self
            .tabs
            .get(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?
            .effective_memory_mb();
        let projected_mem = self
            .total_memory_mb()
            .saturating_sub(current_mem)
            .saturating_add(footprint.estimated_memory_mb);
        if projected_mem > self.config.budget.max_total_memory_mb {
            return Err(TabEngineError::BudgetMemoryExceeded {
                required_mb: projected_mem,
                budget_mb: self.config.budget.max_total_memory_mb,
            });
        }
        let rec = self
            .tabs
            .get_mut(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        rec.footprint = footprint;
        Ok(())
    }

    pub fn reorder_tab(
        &mut self,
        tab_id: ProjectTabId,
        new_index: usize,
    ) -> Result<(), TabEngineError> {
        let len = self.tab_order.len();
        if new_index >= len {
            return Err(TabEngineError::InvalidIndex {
                index: new_index,
                len,
            });
        }
        let current_pos = self
            .tab_order
            .iter()
            .position(|id| *id == tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?;
        let item = self.tab_order.remove(current_pos);
        self.tab_order.insert(new_index, item);
        Ok(())
    }

    pub fn plan_switch(
        &self,
        target_id: ProjectTabId,
        trigger: SwitchTrigger,
    ) -> Result<SwitchPlan, TabEngineError> {
        let target = self
            .tabs
            .get(&target_id)
            .ok_or(TabEngineError::TabNotFound { tab_id: target_id })?;
        if !matches!(
            target.state,
            TabLifecycleState::Ready
                | TabLifecycleState::SuspendedMuted
                | TabLifecycleState::BackgroundPlayable
        ) {
            return Err(TabEngineError::InvalidStateTransition {
                tab_id: target_id,
                from: target.state,
                action: "切换激活",
            });
        }
        let outgoing_id = self.active_tab;
        if let Some(active_id) = outgoing_id {
            if active_id == target_id {
                return Err(TabEngineError::InvalidStateTransition {
                    tab_id: target_id,
                    from: target.state,
                    action: "重复切换至当前前台工程",
                });
            }
            if let Some(active_rec) = self.tabs.get(&active_id)
                && target.suspension_policy == SuspensionPolicy::KeepPlayingBackground
                && (active_rec.footprint.requires_exclusive_hardware
                    || target.footprint.requires_exclusive_hardware)
            {
                return Err(TabEngineError::ExclusiveHardwareConflict {
                    active_tab: active_id,
                    target_tab: target_id,
                });
            }
        }
        let sample_rate_changed = self.config.enforce_device_reconfig_on_mismatch
            && target.sample_rate != self.device_profile.sample_rate;
        let buffer_size_changed = self.config.enforce_device_reconfig_on_mismatch
            && target.buffer_size != self.device_profile.buffer_size;
        let drain_duration_ms = if let Some(active_id) = outgoing_id {
            if let Some(active_rec) = self.tabs.get(&active_id) {
                if active_rec.transport.playing {
                    let desired = active_rec
                        .footprint
                        .tail_duration_ms
                        .max(self.config.budget.tail_fade_ms)
                        .max(self.config.crossfade_ms);
                    desired.min(self.config.budget.drain_timeout_ms)
                } else {
                    self.config.budget.tail_fade_ms
                }
            } else {
                0
            }
        } else {
            0
        };
        let outgoing_policy = outgoing_id
            .and_then(|id| self.tabs.get(&id))
            .map(|rec| rec.suspension_policy);
        let eviction_candidates = self.collect_warm_eviction_candidates(outgoing_id, target_id);
        Ok(SwitchPlan {
            from_tab: outgoing_id,
            to_tab: target_id,
            trigger,
            drain_duration_ms,
            outgoing_policy,
            reconfig: EngineReconfigAction {
                sample_rate_changed,
                buffer_size_changed,
                target_sample_rate: target.sample_rate,
                target_buffer_size: target.buffer_size,
            },
            projected_epoch: self.engine_epoch.next(),
            eviction_candidates,
        })
    }

    pub fn request_switch(
        &mut self,
        target_id: ProjectTabId,
        trigger: SwitchTrigger,
    ) -> Result<SwitchPlan, TabEngineError> {
        if let Some(pending) = &self.pending_switch {
            let from_tab = pending.plan.from_tab.unwrap_or(pending.plan.to_tab);
            return Err(TabEngineError::SwitchAlreadyPending {
                from_tab,
                to_tab: pending.plan.to_tab,
            });
        }
        let plan = self.plan_switch(target_id, trigger)?;
        let outgoing_was_playing = plan
            .from_tab
            .and_then(|id| self.tabs.get(&id))
            .is_some_and(|rec| rec.transport.playing);
        let projected_cpu = self.projected_cpu_after_switch(plan.from_tab, target_id);
        if projected_cpu > self.config.budget.max_active_cpu_percent {
            return Err(TabEngineError::BudgetCpuExceeded {
                required_pct: projected_cpu,
                budget_pct: self.config.budget.max_active_cpu_percent,
            });
        }
        if let Some(from_id) = plan.from_tab
            && plan.drain_duration_ms > 0
            && let Some(from_rec) = self.tabs.get_mut(&from_id)
        {
            from_rec.state = TabLifecycleState::Draining;
            from_rec.drain_elapsed_ms = 0;
            from_rec.gain_attenuation_db = compute_drain_gain_db(0, plan.drain_duration_ms);
            from_rec.last_notice_zh = String::from("正在淡出排空以准备切换至新工程");
            self.pending_switch = Some(PendingSwitch {
                plan: plan.clone(),
                stage: SwitchStage::DrainingOutgoing,
                elapsed_ms: 0,
                started_at_ms: self.clock_ms,
                outgoing_was_playing,
            });
            return Ok(plan);
        }
        self.pending_switch = Some(PendingSwitch {
            plan: plan.clone(),
            stage: SwitchStage::ActivatingIncoming,
            elapsed_ms: 0,
            started_at_ms: self.clock_ms,
            outgoing_was_playing,
        });
        self.finalize_pending_switch()?;
        Ok(plan)
    }

    pub fn advance_drain_tick(&mut self, delta_ms: u32) -> Result<SwitchStage, TabEngineError> {
        let Some(mut pending) = self.pending_switch.take() else {
            return Err(TabEngineError::NoPendingSwitch);
        };
        self.advance_clock(u64::from(delta_ms));
        pending.elapsed_ms = pending.elapsed_ms.saturating_add(delta_ms);
        let duration = pending.plan.drain_duration_ms;
        if let Some(from_id) = pending.plan.from_tab
            && let Some(from_rec) = self.tabs.get_mut(&from_id)
        {
            from_rec.drain_elapsed_ms = pending.elapsed_ms.min(duration);
            from_rec.gain_attenuation_db = compute_drain_gain_db(pending.elapsed_ms, duration);
        }
        if pending.elapsed_ms >= duration {
            if pending.plan.reconfig.sample_rate_changed
                || pending.plan.reconfig.buffer_size_changed
            {
                pending.stage = SwitchStage::ReconfiguringDevice;
            } else {
                pending.stage = SwitchStage::ActivatingIncoming;
            }
            self.pending_switch = Some(pending);
            self.finalize_pending_switch()?;
            return Ok(SwitchStage::Committed);
        }
        let current_stage = pending.stage;
        self.pending_switch = Some(pending);
        Ok(current_stage)
    }

    pub fn commit_switch_immediately(&mut self) -> Result<SwitchAuditEntry, TabEngineError> {
        if self.pending_switch.is_none() {
            return Err(TabEngineError::NoPendingSwitch);
        }
        self.finalize_pending_switch()
    }

    pub fn cancel_pending_switch(&mut self) -> Result<(), TabEngineError> {
        let Some(pending) = self.pending_switch.take() else {
            return Err(TabEngineError::NoPendingSwitch);
        };
        if let Some(from_id) = pending.plan.from_tab
            && let Some(from_rec) = self.tabs.get_mut(&from_id)
        {
            from_rec.state = TabLifecycleState::Active;
            from_rec.gain_attenuation_db = 0.0;
            from_rec.drain_elapsed_ms = 0;
            from_rec.transport.playing = pending.outgoing_was_playing;
            from_rec.last_notice_zh = String::from("切换已取消，已恢复当前前台工程");
            self.active_tab = Some(from_id);
        }
        Ok(())
    }

    pub fn suspend_idle_tabs(&mut self, idle_threshold_ms: u64) -> Vec<ProjectTabId> {
        let threshold = if idle_threshold_ms == 0 {
            self.config.auto_suspend_idle_ms
        } else {
            idle_threshold_ms
        };
        let now = self.clock_ms;
        let active = self.active_tab;
        let mut suspended = Vec::new();
        for (&tab_id, rec) in &mut self.tabs {
            if Some(tab_id) == active {
                continue;
            }
            if !rec.priority.is_evictable() {
                continue;
            }
            if matches!(
                rec.state,
                TabLifecycleState::Ready | TabLifecycleState::BackgroundPlayable
            ) && now.saturating_sub(rec.last_active_ms) >= threshold
            {
                rec.state = TabLifecycleState::SuspendedMuted;
                rec.gain_attenuation_db = MIN_GAIN_DB;
                rec.dsp_frozen = true;
                rec.metering_enabled = false;
                rec.transport.playing = false;
                rec.last_notice_zh = String::from("长时间空闲，已自动静音挂起并冻结信号处理");
                self.background_audio_tabs.remove(&tab_id);
                suspended.push(tab_id);
            }
        }
        suspended
    }

    pub fn rank_eviction_candidates(&self) -> Vec<EvictionCandidate> {
        let active = self.active_tab;
        let mut candidates = Vec::new();
        for (&tab_id, rec) in &self.tabs {
            if Some(tab_id) == active || !rec.state.is_open() {
                continue;
            }
            if !rec.priority.is_evictable() {
                continue;
            }
            if rec.dirty && !self.config.allow_dirty_eviction {
                continue;
            }
            if rec.plugin_memory_released {
                continue;
            }
            candidates.push(EvictionCandidate {
                tab_id,
                priority: rec.priority,
                last_active_ms: rec.last_active_ms,
                memory_mb: rec.effective_memory_mb(),
                dirty: rec.dirty,
            });
        }
        candidates.sort_by(|a, b| {
            a.priority
                .eviction_rank()
                .cmp(&b.priority.eviction_rank())
                .then_with(|| a.last_active_ms.cmp(&b.last_active_ms))
                .then_with(|| b.memory_mb.cmp(&a.memory_mb))
                .then_with(|| a.tab_id.cmp(&b.tab_id))
        });
        candidates
    }

    pub fn release_cold_tabs_for_memory(&mut self, target_total_mb: u32) -> Vec<ProjectTabId> {
        let mut released = Vec::new();
        let candidates = self.rank_eviction_candidates();
        for candidate in candidates {
            if self.total_memory_mb() <= target_total_mb {
                break;
            }
            if let Some(rec) = self.tabs.get_mut(&candidate.tab_id) {
                rec.state = TabLifecycleState::SuspendedMuted;
                rec.suspension_policy = SuspensionPolicy::ReleasePluginMemory;
                rec.gain_attenuation_db = MIN_GAIN_DB;
                rec.dsp_frozen = true;
                rec.plugin_memory_released = true;
                rec.metering_enabled = false;
                rec.transport.playing = false;
                rec.last_notice_zh = String::from("内存压力回收，已静音并释放插件内存");
                self.background_audio_tabs.remove(&candidate.tab_id);
                released.push(candidate.tab_id);
            }
        }
        released
    }

    pub fn close_tab(
        &mut self,
        tab_id: ProjectTabId,
        allow_discard_dirty: bool,
    ) -> Result<Option<ProjectTabId>, TabEngineError> {
        let is_dirty = self
            .tabs
            .get(&tab_id)
            .ok_or(TabEngineError::TabNotFound { tab_id })?
            .dirty;
        if is_dirty && !allow_discard_dirty {
            return Err(TabEngineError::DirtyTabCloseDenied { tab_id });
        }
        if let Some(pending) = &self.pending_switch
            && (pending.plan.from_tab == Some(tab_id) || pending.plan.to_tab == tab_id)
        {
            self.pending_switch = None;
        }
        let was_active = self.active_tab == Some(tab_id);
        let fallback_candidate = if was_active {
            self.select_fallback_tab(tab_id)
        } else {
            None
        };
        if let Some(rec) = self.tabs.get_mut(&tab_id) {
            rec.state = TabLifecycleState::Closed;
            rec.gain_attenuation_db = MIN_GAIN_DB;
            rec.dsp_frozen = true;
            rec.plugin_memory_released = true;
            rec.metering_enabled = false;
            rec.transport.playing = false;
            rec.attached_epoch = None;
            rec.last_notice_zh = String::from("工程标签页已关闭并回收资源");
            self.uri_index.remove(&rec.project_uri);
        }
        self.tab_order.retain(|id| *id != tab_id);
        self.background_audio_tabs.remove(&tab_id);
        if was_active {
            self.active_tab = None;
            if let Some(fallback_id) = fallback_candidate {
                let _ = self.request_switch(fallback_id, SwitchTrigger::AutoFallbackAfterClose);
                if self.pending_switch.is_some() {
                    let _ = self.finalize_pending_switch();
                }
            }
        }
        Ok(self.active_tab)
    }

    pub fn apply_device_profile(
        &mut self,
        new_profile: AudioDeviceProfile,
    ) -> Result<Vec<ProjectTabId>, TabEngineError> {
        if !self
            .config
            .allowed_sample_rates
            .contains(&new_profile.sample_rate)
        {
            return Err(TabEngineError::UnsupportedSampleRate {
                hz: new_profile.sample_rate.get(),
            });
        }
        self.device_profile = new_profile;
        self.engine_epoch = self.engine_epoch.next();
        let mut mismatched = Vec::new();
        for (&tab_id, rec) in &mut self.tabs {
            if !rec.state.is_open() {
                continue;
            }
            let mismatch = rec.sample_rate != self.device_profile.sample_rate
                || rec.buffer_size != self.device_profile.buffer_size;
            rec.needs_device_reconfig = mismatch;
            if mismatch {
                mismatched.push(tab_id);
            }
        }
        Ok(mismatched)
    }

    pub fn audit_health(&self) -> EngineHealthReport {
        let mut suspended_tabs = 0usize;
        let mut background_playable_tabs = 0usize;
        let mut warm_dsp_tabs = 0usize;
        let mut device_reconfig_pending_tabs = Vec::new();
        let mut violations_zh = Vec::new();

        for (&tab_id, rec) in &self.tabs {
            if !rec.state.is_open() {
                continue;
            }
            if rec.state == TabLifecycleState::SuspendedMuted {
                suspended_tabs = suspended_tabs.saturating_add(1);
                if rec.gain_attenuation_db > -60.0 {
                    violations_zh.push(format!(
                        "标签页 {} 处于静音挂起状态但增益衰减不足（{:.1} dB）",
                        tab_id, rec.gain_attenuation_db
                    ));
                }
            }
            if rec.state == TabLifecycleState::BackgroundPlayable {
                background_playable_tabs = background_playable_tabs.saturating_add(1);
            }
            if rec.is_warm_dsp() {
                warm_dsp_tabs = warm_dsp_tabs.saturating_add(1);
            }
            if rec.needs_device_reconfig {
                device_reconfig_pending_tabs.push(tab_id);
            }
        }

        let total_memory_mb = self.total_memory_mb();
        let active_cpu_percent = self.total_active_cpu_percent();
        if total_memory_mb > self.config.budget.max_total_memory_mb {
            violations_zh.push(format!(
                "总内存占用 {} MB 超过上限 {} MB",
                total_memory_mb, self.config.budget.max_total_memory_mb
            ));
        }
        if active_cpu_percent > self.config.budget.max_active_cpu_percent {
            violations_zh.push(format!(
                "活动处理器负载 {}% 超过上限 {}%",
                active_cpu_percent, self.config.budget.max_active_cpu_percent
            ));
        }
        if warm_dsp_tabs > self.config.budget.max_warm_dsp_tabs {
            violations_zh.push(format!(
                "热备信号处理页数 {} 超过上限 {}",
                warm_dsp_tabs, self.config.budget.max_warm_dsp_tabs
            ));
        }

        EngineHealthReport {
            total_open_tabs: self.tab_order.len(),
            active_tab: self.active_tab,
            suspended_tabs,
            background_playable_tabs,
            warm_dsp_tabs,
            total_memory_mb,
            memory_budget_mb: self.config.budget.max_total_memory_mb,
            active_cpu_percent,
            cpu_budget_percent: self.config.budget.max_active_cpu_percent,
            pending_switch_present: self.pending_switch.is_some(),
            device_reconfig_pending_tabs,
            violations_zh,
        }
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_u64(&mut hash, self.engine_epoch.get());
        fnv1a_update_u64(&mut hash, u64::from(self.device_profile.sample_rate.get()));
        fnv1a_update_u64(&mut hash, u64::from(self.device_profile.buffer_size.get()));
        fnv1a_update_u64(&mut hash, self.active_tab.map_or(0, ProjectTabId::get));
        for &tab_id in &self.tab_order {
            fnv1a_update_u64(&mut hash, tab_id.get());
            if let Some(rec) = self.tabs.get(&tab_id) {
                fnv1a_update_bytes(&mut hash, rec.project_uri.as_bytes());
                fnv1a_update_bytes(
                    &mut hash,
                    &[
                        rec.state.tag_code(),
                        rec.priority.tag_code(),
                        rec.routing_mode.tag_code(),
                        rec.suspension_policy.tag_code(),
                        u8::from(rec.dsp_frozen),
                        u8::from(rec.plugin_memory_released),
                        u8::from(rec.dirty),
                    ],
                );
                fnv1a_update_u64(&mut hash, rec.last_active_ms);
                fnv1a_update_u64(&mut hash, rec.switch_in_count);
            }
        }
        hash
    }

    pub fn export_switch_summary(&self) -> String {
        let report = self.audit_health();
        let active_label = match report.active_tab {
            Some(id) => id.to_string(),
            None => String::from("无"),
        };
        let health_label = if report.is_healthy() {
            "健康"
        } else {
            "告警"
        };
        format!(
            "多工程共享引擎摘要：代际={}，已打开={}，前台={}，后台发声={}，静音挂起={}，内存={}MB/{}MB，负载={}%/{}%，状态={}",
            self.engine_epoch,
            report.total_open_tabs,
            active_label,
            report.background_playable_tabs,
            report.suspended_tabs,
            report.total_memory_mb,
            report.memory_budget_mb,
            report.active_cpu_percent,
            report.cpu_budget_percent,
            health_label
        )
    }

    fn collect_warm_eviction_candidates(
        &self,
        outgoing_id: Option<ProjectTabId>,
        incoming_id: ProjectTabId,
    ) -> Vec<ProjectTabId> {
        let warm_now = self.warm_dsp_tab_count();
        let projected_warm = warm_now.saturating_add(1);
        if projected_warm <= self.config.budget.max_warm_dsp_tabs {
            return Vec::new();
        }
        let needed = projected_warm.saturating_sub(self.config.budget.max_warm_dsp_tabs);
        self.rank_eviction_candidates()
            .into_iter()
            .filter(|cand| Some(cand.tab_id) != outgoing_id && cand.tab_id != incoming_id)
            .filter(|cand| {
                self.tabs
                    .get(&cand.tab_id)
                    .is_some_and(ProjectTabRecord::is_warm_dsp)
            })
            .take(needed)
            .map(|cand| cand.tab_id)
            .collect()
    }

    fn projected_cpu_after_switch(
        &self,
        outgoing_id: Option<ProjectTabId>,
        incoming_id: ProjectTabId,
    ) -> u32 {
        let mut total = 0u32;
        for (&tab_id, rec) in &self.tabs {
            if !rec.state.is_open() {
                continue;
            }
            if tab_id == incoming_id {
                total = total.saturating_add(rec.footprint.estimated_cpu_percent);
            } else if Some(tab_id) == outgoing_id {
                match rec.suspension_policy {
                    SuspensionPolicy::KeepPlayingBackground => {
                        total = total.saturating_add(rec.footprint.estimated_cpu_percent);
                    }
                    SuspensionPolicy::MuteKeepMetering => {
                        total =
                            total.saturating_add((rec.footprint.estimated_cpu_percent / 8).max(1));
                    }
                    SuspensionPolicy::MuteAndFreezeDsp | SuspensionPolicy::ReleasePluginMemory => {}
                }
            } else {
                total = total.saturating_add(rec.effective_cpu_percent());
            }
        }
        total
    }

    fn select_fallback_tab(&self, closing_id: ProjectTabId) -> Option<ProjectTabId> {
        let mut candidates: Vec<&ProjectTabRecord> = self
            .tabs
            .values()
            .filter(|rec| rec.tab_id != closing_id)
            .filter(|rec| {
                matches!(
                    rec.state,
                    TabLifecycleState::Ready
                        | TabLifecycleState::BackgroundPlayable
                        | TabLifecycleState::SuspendedMuted
                )
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.last_active_ms
                .cmp(&a.last_active_ms)
                .then_with(|| a.tab_id.cmp(&b.tab_id))
        });
        candidates.first().map(|rec| rec.tab_id)
    }

    fn finalize_pending_switch(&mut self) -> Result<SwitchAuditEntry, TabEngineError> {
        let Some(pending) = self.pending_switch.take() else {
            return Err(TabEngineError::NoPendingSwitch);
        };
        let mut outgoing_final_state = None;
        if let Some(from_id) = pending.plan.from_tab
            && let Some(from_rec) = self.tabs.get_mut(&from_id)
        {
            match from_rec.suspension_policy {
                SuspensionPolicy::KeepPlayingBackground => {
                    from_rec.state = TabLifecycleState::BackgroundPlayable;
                    from_rec.gain_attenuation_db = 0.0;
                    from_rec.dsp_frozen = false;
                    from_rec.plugin_memory_released = false;
                    from_rec.metering_enabled = true;
                    from_rec.last_notice_zh = String::from("已退入后台并保持持续播放");
                    self.background_audio_tabs.insert(from_id);
                }
                SuspensionPolicy::MuteKeepMetering => {
                    from_rec.state = TabLifecycleState::SuspendedMuted;
                    from_rec.gain_attenuation_db = MIN_GAIN_DB;
                    from_rec.dsp_frozen = false;
                    from_rec.plugin_memory_released = false;
                    from_rec.metering_enabled = true;
                    from_rec.transport.playing = false;
                    from_rec.last_notice_zh = String::from("已静音挂起并保留电平计量");
                    self.background_audio_tabs.remove(&from_id);
                }
                SuspensionPolicy::MuteAndFreezeDsp => {
                    from_rec.state = TabLifecycleState::SuspendedMuted;
                    from_rec.gain_attenuation_db = MIN_GAIN_DB;
                    from_rec.dsp_frozen = true;
                    from_rec.plugin_memory_released = false;
                    from_rec.metering_enabled = false;
                    from_rec.transport.playing = false;
                    from_rec.last_notice_zh = String::from("已静音挂起并冻结信号处理");
                    self.background_audio_tabs.remove(&from_id);
                }
                SuspensionPolicy::ReleasePluginMemory => {
                    from_rec.state = TabLifecycleState::SuspendedMuted;
                    from_rec.gain_attenuation_db = MIN_GAIN_DB;
                    from_rec.dsp_frozen = true;
                    from_rec.plugin_memory_released = true;
                    from_rec.metering_enabled = false;
                    from_rec.transport.playing = false;
                    from_rec.last_notice_zh = String::from("已静音挂起并释放插件内存");
                    self.background_audio_tabs.remove(&from_id);
                }
            }
            if from_rec.priority == TabPriority::Foreground {
                from_rec.priority = TabPriority::RecentWarm;
            }
            from_rec.drain_elapsed_ms = 0;
            from_rec.last_active_ms = self.clock_ms;
            outgoing_final_state = Some(from_rec.state);
        }

        for evict_id in &pending.plan.eviction_candidates {
            if let Some(evict_rec) = self.tabs.get_mut(evict_id) {
                evict_rec.state = TabLifecycleState::SuspendedMuted;
                evict_rec.gain_attenuation_db = MIN_GAIN_DB;
                evict_rec.dsp_frozen = true;
                evict_rec.metering_enabled = false;
                evict_rec.transport.playing = false;
                evict_rec.last_notice_zh = String::from("超出热备上限，已自动冻结为冷备");
                self.background_audio_tabs.remove(evict_id);
            }
        }

        let device_reconfigured =
            pending.plan.reconfig.sample_rate_changed || pending.plan.reconfig.buffer_size_changed;
        if device_reconfigured {
            self.device_profile.sample_rate = pending.plan.reconfig.target_sample_rate;
            self.device_profile.buffer_size = pending.plan.reconfig.target_buffer_size;
            for (&tab_id, rec) in &mut self.tabs {
                if !rec.state.is_open() {
                    continue;
                }
                rec.needs_device_reconfig = tab_id != pending.plan.to_tab
                    && (rec.sample_rate != self.device_profile.sample_rate
                        || rec.buffer_size != self.device_profile.buffer_size);
            }
        }

        self.engine_epoch = self.engine_epoch.next();
        if let Some(to_rec) = self.tabs.get_mut(&pending.plan.to_tab) {
            to_rec.state = TabLifecycleState::Active;
            to_rec.priority = TabPriority::Foreground;
            to_rec.gain_attenuation_db = 0.0;
            to_rec.dsp_frozen = false;
            to_rec.plugin_memory_released = false;
            to_rec.metering_enabled = true;
            to_rec.needs_device_reconfig = false;
            to_rec.attached_epoch = Some(self.engine_epoch);
            to_rec.last_active_ms = self.clock_ms;
            to_rec.switch_in_count = to_rec.switch_in_count.saturating_add(1);
            to_rec.drain_elapsed_ms = 0;
            to_rec.last_notice_zh = String::from("已挂载共享音频引擎并恢复前台发声");
        }
        self.background_audio_tabs.remove(&pending.plan.to_tab);
        self.active_tab = Some(pending.plan.to_tab);

        let entry = SwitchAuditEntry {
            sequence: self.next_audit_seq,
            timestamp_ms: self.clock_ms,
            from_tab: pending.plan.from_tab,
            to_tab: pending.plan.to_tab,
            trigger: pending.plan.trigger,
            epoch: self.engine_epoch,
            drain_used_ms: pending.elapsed_ms,
            device_reconfigured,
            outgoing_final_state,
            note_zh: if device_reconfigured {
                String::from("完成共享引擎切换并重配采样率与缓冲区")
            } else {
                String::from("完成共享引擎无重配切换")
            },
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.switch_history.push(entry.clone());
        if self.switch_history.len() > self.config.max_switch_history {
            let overflow = self
                .switch_history
                .len()
                .saturating_sub(self.config.max_switch_history);
            self.switch_history.drain(0..overflow);
        }
        Ok(entry)
    }
}

#[cfg(test)]
mod tests;
