use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BLOCK_SIZE: u32 = 16;
const MAX_BLOCK_SIZE: u32 = 8_192;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResyncError {
    InvalidSampleRate { hz: u32 },
    InvalidBlockSize { frames: u32 },
    InvalidFadeDuration { label: &'static str, ms: u32 },
    InvalidTransition { from: String, action: String },
    ClockDomainLocked { domain: String },
    ResyncAlreadyInProgress { phase: String, tx_id: u64 },
    NoActiveTransaction,
    DuplicatePluginId { plugin_id: u64 },
    PluginNotFound { plugin_id: u64 },
    EmptyPipeline,
    InvalidPluginOrder { expected_id: u64, got_id: u64 },
    CoefficientCacheNotInvalidated { resamplers: usize, filters: usize },
    PluginPrepareFailed { plugin_id: u64, reason: String },
    RollbackFailed { plugin_id: u64, reason: String },
    ReentryLimitExceeded { depth: u32, max_depth: u32 },
    FadeOutIncomplete { remaining_frames: u64 },
    InvalidChecksum { expected: u64, actual: u64 },
}

impl fmt::Display for ResyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "无效采样率 {hz} 赫兹，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹"
                )
            }
            Self::InvalidBlockSize { frames } => {
                write!(
                    f,
                    "无效缓冲块大小 {frames} 帧，允许范围为 {MIN_BLOCK_SIZE} 至 {MAX_BLOCK_SIZE} 帧"
                )
            }
            Self::InvalidFadeDuration { label, ms } => {
                write!(f, "{label}时长无效：{ms} 毫秒，必须大于零")
            }
            Self::InvalidTransition { from, action } => {
                write!(f, "非法状态转移：当前处于 {from} 阶段，无法执行 {action}")
            }
            Self::ClockDomainLocked { domain } => {
                write!(f, "时钟域 {domain} 当前处于未锁定或禁止切换状态")
            }
            Self::ResyncAlreadyInProgress { phase, tx_id } => {
                write!(f, "重同步事务 {tx_id} 正在进行中，当前阶段为 {phase}")
            }
            Self::NoActiveTransaction => write!(f, "当前没有正在执行的重同步事务"),
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "检测到重复的插件标识：{plugin_id}")
            }
            Self::PluginNotFound { plugin_id } => {
                write!(f, "未找到插件标识：{plugin_id}")
            }
            Self::EmptyPipeline => write!(f, "插件管线为空，无法启动重建流程"),
            Self::InvalidPluginOrder {
                expected_id,
                got_id,
            } => {
                write!(
                    f,
                    "插件准备顺序错误：期望处理插件 {expected_id}，实际收到插件 {got_id}"
                )
            }
            Self::CoefficientCacheNotInvalidated {
                resamplers,
                filters,
            } => {
                write!(
                    f,
                    "系数缓存尚未全部失效：剩余重采样器 {resamplers} 个，滤波器 {filters} 个"
                )
            }
            Self::PluginPrepareFailed { plugin_id, reason } => {
                write!(f, "插件 {plugin_id} 重新准备失败：{reason}")
            }
            Self::RollbackFailed { plugin_id, reason } => {
                write!(f, "插件 {plugin_id} 回滚恢复失败：{reason}")
            }
            Self::ReentryLimitExceeded { depth, max_depth } => {
                write!(f, "重入深度 {depth} 超过上限 {max_depth}")
            }
            Self::FadeOutIncomplete { remaining_frames } => {
                write!(f, "静音淡出尚未完成，剩余 {remaining_frames} 帧")
            }
            Self::InvalidChecksum { expected, actual } => {
                write!(f, "状态校验和不匹配：期望 {expected:#x}，实际 {actual:#x}")
            }
        }
    }
}

impl Error for ResyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(u32);

impl SampleRateHz {
    pub fn new(hz: u32) -> Result<Self, ResyncError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&hz) {
            return Err(ResyncError::InvalidSampleRate { hz });
        }
        Ok(Self(hz))
    }

    pub fn get(self) -> u32 {
        self.0
    }

    pub fn nyquist(self) -> f64 {
        f64::from(self.0) * 0.5
    }

    pub fn is_standard(self) -> bool {
        matches!(
            self.0,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
        )
    }

    pub fn ms_to_frames(self, ms: u32) -> u64 {
        let frames = (u64::from(self.0).saturating_mul(u64::from(ms))) / 1_000;
        frames.max(1)
    }

    pub fn ratio_to(self, target: Self) -> f64 {
        f64::from(target.0) / f64::from(self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockSize(u32);

impl BlockSize {
    pub fn new(frames: u32) -> Result<Self, ResyncError> {
        if !(MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE).contains(&frames) {
            return Err(ResyncError::InvalidBlockSize { frames });
        }
        Ok(Self(frames))
    }

    pub fn get(self) -> u32 {
        self.0
    }

    pub fn is_power_of_two(self) -> bool {
        self.0.is_power_of_two()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDomainKind {
    InternalCrystal,
    ExternalWordClock,
    AdatOptical,
    AesEbu,
    NetworkPtp,
    UsbIsochronous,
}

impl ClockDomainKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InternalCrystal => "内部晶振",
            Self::ExternalWordClock => "外部字时钟",
            Self::AdatOptical => "光纤时钟",
            Self::AesEbu => "专业数字时钟",
            Self::NetworkPtp => "网络精确时钟",
            Self::UsbIsochronous => "通用总线同步时钟",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainState {
    pub kind: ClockDomainKind,
    pub sample_rate: SampleRateHz,
    pub block_size: BlockSize,
    pub drift_ppm: f64,
    pub locked: bool,
    pub revision: u64,
}

impl ClockDomainState {
    pub fn new(
        kind: ClockDomainKind,
        sample_rate: SampleRateHz,
        block_size: BlockSize,
        locked: bool,
    ) -> Self {
        Self {
            kind,
            sample_rate,
            block_size,
            drift_ppm: 0.0,
            locked,
            revision: 1,
        }
    }

    pub fn with_drift(mut self, drift_ppm: f64) -> Self {
        self.drift_ppm = if drift_ppm.is_finite() {
            drift_ppm.clamp(-500.0, 500.0)
        } else {
            0.0
        };
        self
    }

    pub fn effective_rate_hz(&self) -> f64 {
        f64::from(self.sample_rate.get()) * (1.0 + self.drift_ppm * 1.0e-6)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResyncPhase {
    Idle,
    FadingOut,
    Suspended,
    SwitchingClock,
    InvalidatingCoefficients,
    RebuildingPipeline,
    RollingBack,
    FadingIn,
    Faulted,
}

impl ResyncPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲就绪",
            Self::FadingOut => "静音淡出中",
            Self::Suspended => "管线已挂起",
            Self::SwitchingClock => "时钟域切换中",
            Self::InvalidatingCoefficients => "系数缓存失效中",
            Self::RebuildingPipeline => "插件管线重建中",
            Self::RollingBack => "顺序回滚恢复中",
            Self::FadingIn => "静音淡入恢复中",
            Self::Faulted => "故障锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
    Exponential,
}

impl FadeCurve {
    pub fn gain_at(self, progress: f64, fade_in: bool) -> f64 {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let shaped = match self {
            Self::Linear => t,
            Self::EqualPower => (t * PI * 0.5).sin(),
            Self::RaisedCosine => 0.5 - 0.5 * (t * PI).cos(),
            Self::Exponential => t * t,
        };
        if fade_in {
            shaped.clamp(0.0, 1.0)
        } else {
            (1.0 - shaped).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeConfig {
    pub fade_out_ms: u32,
    pub fade_in_ms: u32,
    pub curve: FadeCurve,
    pub zero_crossing_guard: bool,
}

impl FadeConfig {
    pub fn new(
        fade_out_ms: u32,
        fade_in_ms: u32,
        curve: FadeCurve,
        zero_crossing_guard: bool,
    ) -> Result<Self, ResyncError> {
        if fade_out_ms == 0 {
            return Err(ResyncError::InvalidFadeDuration {
                label: "静音淡出",
                ms: fade_out_ms,
            });
        }
        if fade_in_ms == 0 {
            return Err(ResyncError::InvalidFadeDuration {
                label: "静音淡入",
                ms: fade_in_ms,
            });
        }
        Ok(Self {
            fade_out_ms,
            fade_in_ms,
            curve,
            zero_crossing_guard,
        })
    }

    pub fn studio_default() -> Self {
        Self {
            fade_out_ms: 10,
            fade_in_ms: 15,
            curve: FadeCurve::RaisedCosine,
            zero_crossing_guard: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeState {
    pub target_frames: u64,
    pub elapsed_frames: u64,
    pub current_gain: f64,
    pub fade_in: bool,
    pub curve: FadeCurve,
}

impl FadeState {
    pub fn new(target_frames: u64, curve: FadeCurve, fade_in: bool) -> Self {
        let safe_target = target_frames.max(1);
        Self {
            target_frames: safe_target,
            elapsed_frames: 0,
            current_gain: if fade_in { 0.0 } else { 1.0 },
            fade_in,
            curve,
        }
    }

    pub fn advance(&mut self, frames: u64) -> bool {
        self.elapsed_frames = self
            .elapsed_frames
            .saturating_add(frames)
            .min(self.target_frames);
        let progress = self.elapsed_frames as f64 / self.target_frames as f64;
        self.current_gain = self.curve.gain_at(progress, self.fade_in);
        self.is_complete()
    }

    pub fn is_complete(&self) -> bool {
        self.elapsed_frames >= self.target_frames
    }

    pub fn remaining_frames(&self) -> u64 {
        self.target_frames.saturating_sub(self.elapsed_frames)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplerSlot {
    pub slot_id: u64,
    pub source_rate: SampleRateHz,
    pub target_rate: SampleRateHz,
    pub taps: u32,
    pub ratio: f64,
    pub valid: bool,
    pub invalidated_revision: u64,
    pub coeff_version: u64,
}

impl ResamplerSlot {
    pub fn new(
        slot_id: u64,
        source_rate: SampleRateHz,
        target_rate: SampleRateHz,
        taps: u32,
    ) -> Self {
        Self {
            slot_id,
            source_rate,
            target_rate,
            taps: taps.max(8),
            ratio: source_rate.ratio_to(target_rate),
            valid: true,
            invalidated_revision: 0,
            coeff_version: 1,
        }
    }

    pub fn invalidate(&mut self, revision: u64) {
        self.valid = false;
        self.invalidated_revision = revision;
    }

    pub fn rebuild_for_target(&mut self, new_target: SampleRateHz) {
        self.target_rate = new_target;
        self.ratio = self.source_rate.ratio_to(new_target);
        self.valid = true;
        self.coeff_version = self.coeff_version.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterSlot {
    pub slot_id: u64,
    pub cutoff_hz: f64,
    pub q_factor: f64,
    pub sample_rate: SampleRateHz,
    pub nyquist_clamped: bool,
    pub valid: bool,
    pub invalidated_revision: u64,
    pub coeff_version: u64,
}

impl FilterSlot {
    pub fn new(slot_id: u64, cutoff_hz: f64, q_factor: f64, sample_rate: SampleRateHz) -> Self {
        let max_cutoff = (sample_rate.nyquist() * 0.95).max(20.0);
        let safe_cutoff = if cutoff_hz.is_finite() {
            cutoff_hz.max(20.0)
        } else {
            1_000.0
        };
        let clamped = safe_cutoff > max_cutoff;
        let final_cutoff = if clamped { max_cutoff } else { safe_cutoff };
        let safe_q = if q_factor.is_finite() && q_factor > 0.05 {
            q_factor.min(40.0)
        } else {
            0.707_106_78
        };
        Self {
            slot_id,
            cutoff_hz: final_cutoff,
            q_factor: safe_q,
            sample_rate,
            nyquist_clamped: clamped,
            valid: true,
            invalidated_revision: 0,
            coeff_version: 1,
        }
    }

    pub fn invalidate(&mut self, revision: u64) {
        self.valid = false;
        self.invalidated_revision = revision;
    }

    pub fn rebuild_for_rate(&mut self, new_rate: SampleRateHz) {
        let max_cutoff = (new_rate.nyquist() * 0.95).max(20.0);
        self.sample_rate = new_rate;
        if self.cutoff_hz > max_cutoff {
            self.cutoff_hz = max_cutoff;
            self.nyquist_clamped = true;
        } else {
            self.nyquist_clamped = false;
        }
        self.valid = true;
        self.coeff_version = self.coeff_version.saturating_add(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginState {
    Prepared,
    Suspended,
    Preparing,
    Bypassed,
    Failed,
    RolledBack,
}

impl PluginState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Prepared => "已就绪",
            Self::Suspended => "已挂起",
            Self::Preparing => "准备中",
            Self::Bypassed => "已旁通",
            Self::Failed => "准备失败",
            Self::RolledBack => "已回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginNode {
    pub plugin_id: u64,
    pub label: String,
    pub order_index: u32,
    pub active_rate: SampleRateHz,
    pub active_block_size: BlockSize,
    pub latency_samples: u32,
    pub bypass_on_fail: bool,
    pub state: PluginState,
    pub prepare_attempts: u32,
    pub last_error: Option<String>,
}

impl PluginNode {
    pub fn new(
        plugin_id: u64,
        label: impl Into<String>,
        order_index: u32,
        active_rate: SampleRateHz,
        active_block_size: BlockSize,
        latency_samples: u32,
        bypass_on_fail: bool,
    ) -> Self {
        Self {
            plugin_id,
            label: label.into(),
            order_index,
            active_rate,
            active_block_size,
            latency_samples,
            bypass_on_fail,
            state: PluginState::Prepared,
            prepare_attempts: 0,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginPrepareSnapshot {
    pub plugin_id: u64,
    pub prior_rate: SampleRateHz,
    pub prior_block_size: BlockSize,
    pub prior_latency_samples: u32,
    pub prior_state: PluginState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionReason {
    UserSelection,
    HardwareHotPlug,
    ExternalClockDrift,
    SessionLoad,
    DriverRecovery,
}

impl TransitionReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserSelection => "用户手动切换",
            Self::HardwareHotPlug => "硬件热插拔",
            Self::ExternalClockDrift => "外部时钟漂移",
            Self::SessionLoad => "工程会话加载",
            Self::DriverRecovery => "驱动异常恢复",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResyncPolicy {
    pub allow_bypass_on_plugin_fail: bool,
    pub max_reentry_depth: u32,
    pub require_clock_lock: bool,
    pub auto_fade_in_on_commit: bool,
    pub strict_order_check: bool,
    pub max_audit_entries: usize,
}

impl ResyncPolicy {
    pub fn strict_studio() -> Self {
        Self {
            allow_bypass_on_plugin_fail: false,
            max_reentry_depth: 1,
            require_clock_lock: true,
            auto_fade_in_on_commit: true,
            strict_order_check: true,
            max_audit_entries: 256,
        }
    }

    pub fn live_resilient() -> Self {
        Self {
            allow_bypass_on_plugin_fail: true,
            max_reentry_depth: 2,
            require_clock_lock: false,
            auto_fade_in_on_commit: true,
            strict_order_check: true,
            max_audit_entries: 512,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub from: ResyncPhase,
    pub to: ResyncPhase,
    pub timestamp_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResyncTransaction {
    pub tx_id: u64,
    pub reason: TransitionReason,
    pub old_clock: ClockDomainState,
    pub target_clock: ClockDomainState,
    pub fade_out: FadeState,
    pub fade_in: Option<FadeState>,
    pub resampler_snapshots: BTreeMap<u64, ResamplerSlot>,
    pub filter_snapshots: BTreeMap<u64, FilterSlot>,
    pub plugin_snapshots: BTreeMap<u64, PluginPrepareSnapshot>,
    pub invalidated_resamplers: BTreeSet<u64>,
    pub invalidated_filters: BTreeSet<u64>,
    pub prepare_order: Vec<u64>,
    pub next_prepare_index: usize,
    pub prepared_plugins: Vec<u64>,
    pub bypassed_plugins: BTreeSet<u64>,
    pub rolled_back_plugins: Vec<u64>,
    pub rollback_reason: Option<String>,
    pub committed: bool,
    pub rolled_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineRebuildReport {
    pub tx_id: u64,
    pub committed: bool,
    pub rolled_back: bool,
    pub final_rate_hz: u32,
    pub final_block_size: u32,
    pub invalidated_resampler_count: usize,
    pub invalidated_filter_count: usize,
    pub prepared_count: usize,
    pub bypassed_count: usize,
    pub rolled_back_count: usize,
    pub total_latency_samples: u32,
    pub rollback_reason: Option<String>,
    pub state_checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleRateResyncMachine {
    phase: ResyncPhase,
    clock: ClockDomainState,
    policy: ResyncPolicy,
    fade_config: FadeConfig,
    plugins: BTreeMap<u64, PluginNode>,
    resamplers: BTreeMap<u64, ResamplerSlot>,
    filters: BTreeMap<u64, FilterSlot>,
    active_tx: Option<ResyncTransaction>,
    next_tx_id: u64,
    next_audit_seq: u64,
    reentry_depth: u32,
    audio_muted: bool,
    audit_log: Vec<AuditEntry>,
    completed_reports: Vec<PipelineRebuildReport>,
}

impl SampleRateResyncMachine {
    pub fn new(clock: ClockDomainState, policy: ResyncPolicy, fade_config: FadeConfig) -> Self {
        Self {
            phase: ResyncPhase::Idle,
            clock,
            policy,
            fade_config,
            plugins: BTreeMap::new(),
            resamplers: BTreeMap::new(),
            filters: BTreeMap::new(),
            active_tx: None,
            next_tx_id: 1,
            next_audit_seq: 1,
            reentry_depth: 0,
            audio_muted: false,
            audit_log: Vec::new(),
            completed_reports: Vec::new(),
        }
    }

    pub fn phase(&self) -> ResyncPhase {
        self.phase
    }

    pub fn clock(&self) -> &ClockDomainState {
        &self.clock
    }

    pub fn is_audio_muted(&self) -> bool {
        self.audio_muted
    }

    pub fn active_tx(&self) -> Option<&ResyncTransaction> {
        self.active_tx.as_ref()
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn completed_reports(&self) -> &[PipelineRebuildReport] {
        &self.completed_reports
    }

    pub fn plugin(&self, plugin_id: u64) -> Option<&PluginNode> {
        self.plugins.get(&plugin_id)
    }

    pub fn resampler(&self, slot_id: u64) -> Option<&ResamplerSlot> {
        self.resamplers.get(&slot_id)
    }

    pub fn filter(&self, slot_id: u64) -> Option<&FilterSlot> {
        self.filters.get(&slot_id)
    }

    pub fn register_plugin(&mut self, node: PluginNode) -> Result<(), ResyncError> {
        if self.plugins.contains_key(&node.plugin_id) {
            return Err(ResyncError::DuplicatePluginId {
                plugin_id: node.plugin_id,
            });
        }
        self.plugins.insert(node.plugin_id, node);
        Ok(())
    }

    pub fn register_resampler(&mut self, slot: ResamplerSlot) {
        self.resamplers.insert(slot.slot_id, slot);
    }

    pub fn register_filter(&mut self, slot: FilterSlot) {
        self.filters.insert(slot.slot_id, slot);
    }

    pub fn ordered_plugin_ids(&self) -> Vec<u64> {
        let mut pairs: Vec<(u32, u64)> = self
            .plugins
            .values()
            .map(|p| (p.order_index, p.plugin_id))
            .collect();
        pairs.sort();
        pairs.into_iter().map(|(_, id)| id).collect()
    }

    pub fn total_latency_samples(&self) -> u32 {
        self.plugins
            .values()
            .filter(|p| p.state != PluginState::Bypassed)
            .fold(0u32, |acc, p| acc.saturating_add(p.latency_samples))
    }

    fn record_transition(&mut self, to: ResyncPhase, timestamp_ms: u64, detail: impl Into<String>) {
        let from = self.phase;
        self.phase = to;
        let entry = AuditEntry {
            sequence: self.next_audit_seq,
            from,
            to,
            timestamp_ms,
            detail: detail.into(),
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(entry);
        if self.audit_log.len() > self.policy.max_audit_entries.max(16) {
            let overflow = self.audit_log.len() - self.policy.max_audit_entries.max(16);
            self.audit_log.drain(0..overflow);
        }
    }

    pub fn begin_resync(
        &mut self,
        target_clock: ClockDomainState,
        reason: TransitionReason,
        timestamp_ms: u64,
    ) -> Result<u64, ResyncError> {
        if let Some(tx) = &self.active_tx {
            return Err(ResyncError::ResyncAlreadyInProgress {
                phase: self.phase.label_zh().to_string(),
                tx_id: tx.tx_id,
            });
        }
        if self.phase != ResyncPhase::Idle {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "启动采样率重同步".to_string(),
            });
        }
        if self.plugins.is_empty() {
            return Err(ResyncError::EmptyPipeline);
        }
        if self.reentry_depth >= self.policy.max_reentry_depth {
            return Err(ResyncError::ReentryLimitExceeded {
                depth: self.reentry_depth.saturating_add(1),
                max_depth: self.policy.max_reentry_depth,
            });
        }
        if self.policy.require_clock_lock && !target_clock.locked {
            return Err(ResyncError::ClockDomainLocked {
                domain: target_clock.kind.label_zh().to_string(),
            });
        }

        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.reentry_depth = self.reentry_depth.saturating_add(1);

        let fade_frames = self
            .clock
            .sample_rate
            .ms_to_frames(self.fade_config.fade_out_ms);
        let fade_out = FadeState::new(fade_frames, self.fade_config.curve, false);

        let mut plugin_snapshots = BTreeMap::new();
        for node in self.plugins.values() {
            plugin_snapshots.insert(
                node.plugin_id,
                PluginPrepareSnapshot {
                    plugin_id: node.plugin_id,
                    prior_rate: node.active_rate,
                    prior_block_size: node.active_block_size,
                    prior_latency_samples: node.latency_samples,
                    prior_state: node.state,
                },
            );
        }

        let prepare_order = self.ordered_plugin_ids();
        let tx = ResyncTransaction {
            tx_id,
            reason,
            old_clock: self.clock.clone(),
            target_clock,
            fade_out,
            fade_in: None,
            resampler_snapshots: self.resamplers.clone(),
            filter_snapshots: self.filters.clone(),
            plugin_snapshots,
            invalidated_resamplers: BTreeSet::new(),
            invalidated_filters: BTreeSet::new(),
            prepare_order,
            next_prepare_index: 0,
            prepared_plugins: Vec::new(),
            bypassed_plugins: BTreeSet::new(),
            rolled_back_plugins: Vec::new(),
            rollback_reason: None,
            committed: false,
            rolled_back: false,
        };
        self.active_tx = Some(tx);
        self.record_transition(
            ResyncPhase::FadingOut,
            timestamp_ms,
            format!("启动事务 {tx_id}，原因：{}", reason.label_zh()),
        );
        Ok(tx_id)
    }

    pub fn advance_fade_out(
        &mut self,
        frames: u64,
        timestamp_ms: u64,
    ) -> Result<bool, ResyncError> {
        if self.phase != ResyncPhase::FadingOut {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "推进静音淡出".to_string(),
            });
        }
        let complete = match self.active_tx.as_mut() {
            Some(tx) => tx.fade_out.advance(frames),
            None => return Err(ResyncError::NoActiveTransaction),
        };
        if complete {
            self.audio_muted = true;
            for node in self.plugins.values_mut() {
                node.state = PluginState::Suspended;
            }
            self.record_transition(
                ResyncPhase::Suspended,
                timestamp_ms,
                "静音淡出完成并挂起管线",
            );
        }
        Ok(complete)
    }

    pub fn verify_suspended(&self) -> Result<(), ResyncError> {
        if self.phase != ResyncPhase::Suspended {
            let remaining = self
                .active_tx
                .as_ref()
                .map(|tx| tx.fade_out.remaining_frames())
                .unwrap_or(0);
            if self.phase == ResyncPhase::FadingOut && remaining > 0 {
                return Err(ResyncError::FadeOutIncomplete {
                    remaining_frames: remaining,
                });
            }
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "确认挂起状态".to_string(),
            });
        }
        Ok(())
    }

    pub fn switch_clock_domain(&mut self, timestamp_ms: u64) -> Result<(), ResyncError> {
        self.verify_suspended()?;
        let (kind, new_rate, new_block, drift_ppm, locked, next_rev) = match self.active_tx.as_ref()
        {
            Some(tx) => (
                tx.target_clock.kind,
                tx.target_clock.sample_rate,
                tx.target_clock.block_size,
                tx.target_clock.drift_ppm,
                tx.target_clock.locked,
                self.clock.revision.saturating_add(1),
            ),
            None => return Err(ResyncError::NoActiveTransaction),
        };
        if self.policy.require_clock_lock && !locked {
            return Err(ResyncError::ClockDomainLocked {
                domain: kind.label_zh().to_string(),
            });
        }
        self.clock = ClockDomainState {
            kind,
            sample_rate: new_rate,
            block_size: new_block,
            drift_ppm,
            locked,
            revision: next_rev,
        };
        self.record_transition(
            ResyncPhase::SwitchingClock,
            timestamp_ms,
            format!(
                "已切换至 {}，采样率 {} 赫兹，块大小 {} 帧",
                kind.label_zh(),
                new_rate.get(),
                new_block.get()
            ),
        );
        Ok(())
    }

    pub fn invalidate_coefficients(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<(usize, usize), ResyncError> {
        if self.phase != ResyncPhase::SwitchingClock {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "失效重采样器与滤波器系数".to_string(),
            });
        }
        let rev = self.clock.revision;
        let mut r_ids = BTreeSet::new();
        for (id, slot) in &mut self.resamplers {
            slot.invalidate(rev);
            r_ids.insert(*id);
        }
        let mut f_ids = BTreeSet::new();
        for (id, slot) in &mut self.filters {
            slot.invalidate(rev);
            f_ids.insert(*id);
        }
        let r_count = r_ids.len();
        let f_count = f_ids.len();
        if let Some(tx) = self.active_tx.as_mut() {
            tx.invalidated_resamplers = r_ids;
            tx.invalidated_filters = f_ids;
        } else {
            return Err(ResyncError::NoActiveTransaction);
        }
        self.record_transition(
            ResyncPhase::InvalidatingCoefficients,
            timestamp_ms,
            format!("已失效重采样器 {r_count} 个、滤波器 {f_count} 个"),
        );
        Ok((r_count, f_count))
    }

    pub fn begin_pipeline_rebuild(&mut self, timestamp_ms: u64) -> Result<(), ResyncError> {
        if self.phase != ResyncPhase::InvalidatingCoefficients {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "进入插件管线重建阶段".to_string(),
            });
        }
        let valid_resamplers = self.resamplers.values().filter(|s| s.valid).count();
        let valid_filters = self.filters.values().filter(|s| s.valid).count();
        if valid_resamplers > 0 || valid_filters > 0 {
            return Err(ResyncError::CoefficientCacheNotInvalidated {
                resamplers: valid_resamplers,
                filters: valid_filters,
            });
        }
        self.record_transition(
            ResyncPhase::RebuildingPipeline,
            timestamp_ms,
            "系数缓存全部失效，开始按序准备插件",
        );
        Ok(())
    }

    pub fn prepare_next_plugin(
        &mut self,
        plugin_id: u64,
        new_latency_samples: u32,
        outcome: Result<(), String>,
        timestamp_ms: u64,
    ) -> Result<(), ResyncError> {
        if self.phase != ResyncPhase::RebuildingPipeline {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "执行插件重准备".to_string(),
            });
        }
        let (expected_id, new_rate, new_block) = match self.active_tx.as_ref() {
            Some(tx) => {
                let expected = tx.prepare_order.get(tx.next_prepare_index).copied().ok_or(
                    ResyncError::InvalidTransition {
                        from: self.phase.label_zh().to_string(),
                        action: "所有插件已完成准备".to_string(),
                    },
                )?;
                (
                    expected,
                    tx.target_clock.sample_rate,
                    tx.target_clock.block_size,
                )
            }
            None => return Err(ResyncError::NoActiveTransaction),
        };
        if self.policy.strict_order_check && plugin_id != expected_id {
            return Err(ResyncError::InvalidPluginOrder {
                expected_id,
                got_id: plugin_id,
            });
        }
        let bypass_allowed = {
            let node = self
                .plugins
                .get_mut(&plugin_id)
                .ok_or(ResyncError::PluginNotFound { plugin_id })?;
            node.state = PluginState::Preparing;
            node.prepare_attempts = node.prepare_attempts.saturating_add(1);
            self.policy.allow_bypass_on_plugin_fail && node.bypass_on_fail
        };

        match outcome {
            Ok(()) => {
                if let Some(node) = self.plugins.get_mut(&plugin_id) {
                    node.active_rate = new_rate;
                    node.active_block_size = new_block;
                    node.latency_samples = new_latency_samples;
                    node.state = PluginState::Prepared;
                    node.last_error = None;
                }
                if let Some(tx) = self.active_tx.as_mut() {
                    tx.prepared_plugins.push(plugin_id);
                    tx.next_prepare_index = tx.next_prepare_index.saturating_add(1);
                }
                Ok(())
            }
            Err(reason) => {
                if bypass_allowed {
                    if let Some(node) = self.plugins.get_mut(&plugin_id) {
                        node.state = PluginState::Bypassed;
                        node.latency_samples = 0;
                        node.last_error = Some(reason);
                    }
                    if let Some(tx) = self.active_tx.as_mut() {
                        tx.bypassed_plugins.insert(plugin_id);
                        tx.next_prepare_index = tx.next_prepare_index.saturating_add(1);
                    }
                    Ok(())
                } else {
                    if let Some(node) = self.plugins.get_mut(&plugin_id) {
                        node.state = PluginState::Failed;
                        node.last_error = Some(reason.clone());
                    }
                    if let Some(tx) = self.active_tx.as_mut() {
                        tx.rollback_reason = Some(reason.clone());
                    }
                    self.record_transition(
                        ResyncPhase::RollingBack,
                        timestamp_ms,
                        format!("插件 {plugin_id} 准备失败，触发顺序回滚：{reason}"),
                    );
                    Err(ResyncError::PluginPrepareFailed { plugin_id, reason })
                }
            }
        }
    }

    pub fn step_rollback(&mut self, timestamp_ms: u64) -> Result<Option<u64>, ResyncError> {
        if self.phase != ResyncPhase::RollingBack {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "执行单步逆序回滚".to_string(),
            });
        }
        let popped = match self.active_tx.as_mut() {
            Some(tx) => tx.prepared_plugins.pop(),
            None => return Err(ResyncError::NoActiveTransaction),
        };
        let Some(plugin_id) = popped else {
            return Ok(None);
        };
        let snap =
            match self.active_tx.as_ref() {
                Some(tx) => tx.plugin_snapshots.get(&plugin_id).cloned().ok_or(
                    ResyncError::RollbackFailed {
                        plugin_id,
                        reason: "缺少回滚快照".to_string(),
                    },
                )?,
                None => return Err(ResyncError::NoActiveTransaction),
            };
        let node = self
            .plugins
            .get_mut(&plugin_id)
            .ok_or(ResyncError::PluginNotFound { plugin_id })?;
        node.active_rate = snap.prior_rate;
        node.active_block_size = snap.prior_block_size;
        node.latency_samples = snap.prior_latency_samples;
        node.state = PluginState::RolledBack;
        if let Some(tx) = self.active_tx.as_mut() {
            tx.rolled_back_plugins.push(plugin_id);
        }
        self.record_transition(
            ResyncPhase::RollingBack,
            timestamp_ms,
            format!(
                "已逆序回滚插件 {plugin_id} 至采样率 {} 赫兹",
                snap.prior_rate.get()
            ),
        );
        Ok(Some(plugin_id))
    }

    pub fn finalize_rollback(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<PipelineRebuildReport, ResyncError> {
        if self.phase != ResyncPhase::RollingBack {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "完成管线回滚".to_string(),
            });
        }
        while self.step_rollback(timestamp_ms)?.is_some() {}

        let tx = self
            .active_tx
            .take()
            .ok_or(ResyncError::NoActiveTransaction)?;
        let old_rev = self.clock.revision;
        self.clock = tx.old_clock.clone();
        self.clock.revision = old_rev.saturating_add(1);
        self.resamplers = tx.resampler_snapshots;
        self.filters = tx.filter_snapshots;

        for (id, snap) in &tx.plugin_snapshots {
            if let Some(node) = self.plugins.get_mut(id) {
                node.active_rate = snap.prior_rate;
                node.active_block_size = snap.prior_block_size;
                node.latency_samples = snap.prior_latency_samples;
                node.state = if node.state == PluginState::Failed {
                    PluginState::Failed
                } else {
                    snap.prior_state
                };
            }
        }

        self.audio_muted = false;
        self.reentry_depth = self.reentry_depth.saturating_sub(1);
        let checksum = self.compute_state_checksum();
        let report = PipelineRebuildReport {
            tx_id: tx.tx_id,
            committed: false,
            rolled_back: true,
            final_rate_hz: self.clock.sample_rate.get(),
            final_block_size: self.clock.block_size.get(),
            invalidated_resampler_count: tx.invalidated_resamplers.len(),
            invalidated_filter_count: tx.invalidated_filters.len(),
            prepared_count: tx.prepared_plugins.len(),
            bypassed_count: tx.bypassed_plugins.len(),
            rolled_back_count: tx.rolled_back_plugins.len(),
            total_latency_samples: self.total_latency_samples(),
            rollback_reason: tx.rollback_reason,
            state_checksum: checksum,
        };
        self.completed_reports.push(report.clone());
        self.record_transition(
            ResyncPhase::Idle,
            timestamp_ms,
            format!(
                "事务 {} 回滚完成，已恢复原采样率 {} 赫兹",
                tx.tx_id,
                self.clock.sample_rate.get()
            ),
        );
        Ok(report)
    }

    pub fn commit_pipeline(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<PipelineRebuildReport, ResyncError> {
        if self.phase != ResyncPhase::RebuildingPipeline {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "提交重建管线".to_string(),
            });
        }
        let tx_ref = self
            .active_tx
            .as_ref()
            .ok_or(ResyncError::NoActiveTransaction)?;
        if tx_ref.next_prepare_index < tx_ref.prepare_order.len() {
            let pending_id = tx_ref.prepare_order[tx_ref.next_prepare_index];
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: format!("尚有未准备插件 {pending_id}"),
            });
        }

        let new_rate = tx_ref.target_clock.sample_rate;
        for slot in self.resamplers.values_mut() {
            slot.rebuild_for_target(new_rate);
        }
        for slot in self.filters.values_mut() {
            slot.rebuild_for_rate(new_rate);
        }

        let mut tx = self
            .active_tx
            .take()
            .ok_or(ResyncError::NoActiveTransaction)?;
        tx.committed = true;
        let checksum = self.compute_state_checksum();
        let report = PipelineRebuildReport {
            tx_id: tx.tx_id,
            committed: true,
            rolled_back: false,
            final_rate_hz: self.clock.sample_rate.get(),
            final_block_size: self.clock.block_size.get(),
            invalidated_resampler_count: tx.invalidated_resamplers.len(),
            invalidated_filter_count: tx.invalidated_filters.len(),
            prepared_count: tx.prepared_plugins.len(),
            bypassed_count: tx.bypassed_plugins.len(),
            rolled_back_count: tx.rolled_back_plugins.len(),
            total_latency_samples: self.total_latency_samples(),
            rollback_reason: None,
            state_checksum: checksum,
        };
        self.completed_reports.push(report.clone());

        if self.policy.auto_fade_in_on_commit {
            let fade_in_frames = self
                .clock
                .sample_rate
                .ms_to_frames(self.fade_config.fade_in_ms);
            tx.fade_in = Some(FadeState::new(fade_in_frames, self.fade_config.curve, true));
            self.active_tx = Some(tx);
            self.record_transition(
                ResyncPhase::FadingIn,
                timestamp_ms,
                format!(
                    "管线已提交，开始淡入恢复（目标采样率 {} 赫兹）",
                    new_rate.get()
                ),
            );
        } else {
            self.audio_muted = false;
            self.reentry_depth = self.reentry_depth.saturating_sub(1);
            self.record_transition(
                ResyncPhase::Idle,
                timestamp_ms,
                format!("管线已提交并直接恢复音频（采样率 {} 赫兹）", new_rate.get()),
            );
        }
        Ok(report)
    }

    pub fn advance_fade_in(&mut self, frames: u64, timestamp_ms: u64) -> Result<bool, ResyncError> {
        if self.phase != ResyncPhase::FadingIn {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "推进静音淡入".to_string(),
            });
        }
        let complete = match self.active_tx.as_mut() {
            Some(tx) => match tx.fade_in.as_mut() {
                Some(fade) => fade.advance(frames),
                None => true,
            },
            None => return Err(ResyncError::NoActiveTransaction),
        };
        if complete {
            self.active_tx = None;
            self.audio_muted = false;
            self.reentry_depth = self.reentry_depth.saturating_sub(1);
            self.record_transition(
                ResyncPhase::Idle,
                timestamp_ms,
                "静音淡入完成，重同步闭环结束",
            );
        }
        Ok(complete)
    }

    pub fn mark_faulted(&mut self, timestamp_ms: u64, reason: impl Into<String>) {
        self.audio_muted = true;
        self.record_transition(ResyncPhase::Faulted, timestamp_ms, reason.into());
    }

    pub fn clear_fault(&mut self, timestamp_ms: u64) -> Result<(), ResyncError> {
        if self.phase != ResyncPhase::Faulted {
            return Err(ResyncError::InvalidTransition {
                from: self.phase.label_zh().to_string(),
                action: "解除故障锁定".to_string(),
            });
        }
        self.active_tx = None;
        self.reentry_depth = 0;
        self.audio_muted = false;
        self.record_transition(
            ResyncPhase::Idle,
            timestamp_ms,
            "人工解除故障锁定，回到空闲就绪",
        );
        Ok(())
    }

    pub fn compute_state_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        let feed_u64 = |h: &mut u64, val: u64| {
            for b in val.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(FNV_PRIME);
            }
        };
        feed_u64(&mut hash, self.phase as u64);
        feed_u64(&mut hash, u64::from(self.clock.sample_rate.get()));
        feed_u64(&mut hash, u64::from(self.clock.block_size.get()));
        feed_u64(&mut hash, self.clock.revision);
        feed_u64(&mut hash, u64::from(self.audio_muted));
        for node in self.plugins.values() {
            feed_u64(&mut hash, node.plugin_id);
            feed_u64(&mut hash, u64::from(node.order_index));
            feed_u64(&mut hash, u64::from(node.active_rate.get()));
            feed_u64(&mut hash, u64::from(node.latency_samples));
            feed_u64(&mut hash, node.state as u64);
        }
        for slot in self.resamplers.values() {
            feed_u64(&mut hash, slot.slot_id);
            feed_u64(&mut hash, u64::from(slot.target_rate.get()));
            feed_u64(&mut hash, u64::from(slot.valid));
            feed_u64(&mut hash, slot.coeff_version);
        }
        for slot in self.filters.values() {
            feed_u64(&mut hash, slot.slot_id);
            feed_u64(&mut hash, u64::from(slot.sample_rate.get()));
            feed_u64(&mut hash, u64::from(slot.valid));
            feed_u64(&mut hash, slot.coeff_version);
        }
        hash
    }

    pub fn verify_checksum(&self, expected: u64) -> Result<(), ResyncError> {
        let actual = self.compute_state_checksum();
        if actual != expected {
            return Err(ResyncError::InvalidChecksum { expected, actual });
        }
        Ok(())
    }

    pub fn audit_invariants(&self) -> Result<(), ResyncError> {
        if self.phase == ResyncPhase::Idle {
            if self.active_tx.is_some() {
                return Err(ResyncError::InvalidTransition {
                    from: self.phase.label_zh().to_string(),
                    action: "空闲阶段不应存在活跃事务".to_string(),
                });
            }
            if self.reentry_depth > 0 {
                return Err(ResyncError::ReentryLimitExceeded {
                    depth: self.reentry_depth,
                    max_depth: self.policy.max_reentry_depth,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
