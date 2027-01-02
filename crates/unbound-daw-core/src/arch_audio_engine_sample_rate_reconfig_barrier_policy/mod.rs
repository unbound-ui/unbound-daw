use BarrierHealthSeverity as H;
use ClockContinuityMode as M;
use DegradationAction as A;
use DspNodeKind as K;
use EndpointApplyState as E;
use PluginHandshakeState as S;
use ReconfigBarrierPhase as P;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BLOCK_SIZE_FRAMES: u32 = 16;
const MAX_BLOCK_SIZE_FRAMES: u32 = 8_192;
const MIN_FADE_MS: u32 = 1;
const MAX_FADE_MS: u32 = 2_000;
const MIN_SILENCE_DBFS: f64 = -160.0;
const MAX_SILENCE_DBFS: f64 = -60.0;
const DEFAULT_SAFE_BLOCK_FRAMES: u32 = 512;
const MIN_TEMPO_BPM: f64 = 10.0;
const MAX_TEMPO_BPM: f64 = 999.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierErrorKind {
    InvalidConfig,
    InvalidFormat,
    InvalidTransition,
    ReentrantRejected,
    DrainPending,
    RebuildFailed,
    PluginHandshakeFailed,
    RollbackFailed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierPolicyError {
    pub kind: BarrierErrorKind,
    pub message: String,
}

impl BarrierPolicyError {
    pub fn new(kind: BarrierErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl fmt::Display for BarrierPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BarrierPolicyError {}
pub type BarrierResult<T> = Result<T, BarrierPolicyError>;

fn err(k: BarrierErrorKind, m: impl Into<String>) -> BarrierPolicyError {
    BarrierPolicyError::new(k, m)
}
fn ec(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::InvalidConfig, m)
}
fn ef(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::InvalidFormat, m)
}
fn et(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::InvalidTransition, m)
}
fn er(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::RebuildFailed, m)
}
fn ep(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::PluginHandshakeFailed, m)
}
fn eb(m: impl Into<String>) -> BarrierPolicyError {
    err(BarrierErrorKind::RollbackFailed, m)
}
fn rule(limit_ms: u64, action: A) -> PhaseTimeoutRule {
    PhaseTimeoutRule { limit_ms, action }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn validate(self, allow_non_std: bool) -> BarrierResult<()> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.0) {
            return Err(ef(format!("采样率 {} Hz 超出允许范围", self.0)));
        }
        let std_sr = matches!(
            self.0,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
        );
        if !allow_non_std && !std_sr {
            return Err(ef(format!("采样率 {} Hz 不在标准白名单内", self.0)));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BlockSizeFrames(pub u32);

impl BlockSizeFrames {
    pub fn validate(self, require_pow2: bool) -> BarrierResult<()> {
        if !(MIN_BLOCK_SIZE_FRAMES..=MAX_BLOCK_SIZE_FRAMES).contains(&self.0) {
            return Err(ef(format!("块长 {} 帧超出允许范围", self.0)));
        }
        if require_pow2 && !self.0.is_power_of_two() {
            return Err(ef(format!("块长 {} 帧不是 2 的整数次幂", self.0)));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRateRatio {
    pub numerator: u64,
    pub denominator: u64,
}

impl SampleRateRatio {
    pub fn from_rates(from: SampleRateHz, to: SampleRateHz) -> BarrierResult<Self> {
        if from.0 == 0 || to.0 == 0 {
            return Err(ef("采样率比率不能为零"));
        }
        let (num, den) = (u64::from(to.0), u64::from(from.0));
        let (mut a, mut b) = (num, den);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        let g = a.max(1);
        Ok(Self {
            numerator: num / g,
            denominator: den / g,
        })
    }
    pub fn scale_round(self, n: u64) -> u64 {
        let (num, den) = (
            u128::from(n) * u128::from(self.numerator),
            u128::from(self.denominator),
        );
        ((num + den / 2) / den) as u64
    }
    pub fn scale_ceil(self, n: u64) -> u64 {
        (u128::from(n) * u128::from(self.numerator)).div_ceil(u128::from(self.denominator)) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSourceKind {
    InternalMaster,
    WordClock,
    AdatOptical,
    ExternalHostSync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamFormat {
    pub sample_rate: SampleRateHz,
    pub block_size: BlockSizeFrames,
    pub input_channels: u16,
    pub output_channels: u16,
    pub clock_source: ClockSourceKind,
}

impl AudioStreamFormat {
    pub fn validate(&self, allow_non_std: bool, require_pow2: bool) -> BarrierResult<()> {
        self.sample_rate.validate(allow_non_std)?;
        self.block_size.validate(require_pow2)?;
        if self.output_channels == 0 || self.input_channels > 512 || self.output_channels > 512 {
            return Err(ef("音频通道数超出合法范围（1..=512）"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconfigBarrierPhase {
    Idle,
    FadeOutSilence,
    CallbackDrainBarrier,
    GraphAndDelayRebuild,
    PluginPrepareHandshake,
    FadeInResume,
    DegradedFallback,
    RollingBack,
    RolledBack,
    FaultHalted,
}

impl fmt::Display for ReconfigBarrierPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Idle => "空闲稳定态",
            Self::FadeOutSilence => "阶段一：淡出静默",
            Self::CallbackDrainBarrier => "阶段二：回调排空屏障",
            Self::GraphAndDelayRebuild => "阶段三：图与延迟线重算",
            Self::PluginPrepareHandshake => "阶段四：插件准备握手",
            Self::FadeInResume => "阶段五：淡入恢复",
            Self::DegradedFallback => "超时降级保护态",
            Self::RollingBack => "多端设备回滚中",
            Self::RolledBack => "已回滚至稳定配置",
            Self::FaultHalted => "安全静默停机态",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    EqualPowerCosine,
    ExponentialSteep,
}

impl FadeCurveKind {
    pub fn gain_at(self, progress: f64, is_fade_out: bool) -> f64 {
        let t = if is_fade_out {
            1.0 - progress.clamp(0.0, 1.0)
        } else {
            progress.clamp(0.0, 1.0)
        };
        match self {
            Self::Linear => t,
            Self::EqualPowerCosine => (t * core::f64::consts::FRAC_PI_2).sin(),
            Self::ExponentialSteep => t * t,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradationAction {
    ForceZeroMuteAndProceed,
    FenceDropInFlightAndProceed,
    BypassFaultyPluginsAndContinue,
    DowngradeBlockSizeToSafeFallback,
    TriggerDeviceRollback,
    SafeStopAudioEngine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockContinuityMode {
    PreserveMusicalBeat,
    PreserveWallClockSeconds,
    PreserveSampleCounter,
    FreezeDuringReconfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseTimeoutRule {
    pub limit_ms: u64,
    pub action: DegradationAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeoutDegradationPolicy {
    pub fade_out: PhaseTimeoutRule,
    pub drain_barrier: PhaseTimeoutRule,
    pub graph_rebuild: PhaseTimeoutRule,
    pub plugin_handshake: PhaseTimeoutRule,
    pub fade_in: PhaseTimeoutRule,
    pub total_reconfig_timeout_ms: u64,
    pub safe_fallback_block_size: BlockSizeFrames,
    pub max_degraded_plugin_ratio_bps: u16,
}

impl Default for TimeoutDegradationPolicy {
    fn default() -> Self {
        Self {
            fade_out: rule(80, A::ForceZeroMuteAndProceed),
            drain_barrier: rule(150, A::FenceDropInFlightAndProceed),
            graph_rebuild: rule(400, A::TriggerDeviceRollback),
            plugin_handshake: rule(1_500, A::BypassFaultyPluginsAndContinue),
            fade_in: rule(80, A::TriggerDeviceRollback),
            total_reconfig_timeout_ms: 2_500,
            safe_fallback_block_size: BlockSizeFrames(DEFAULT_SAFE_BLOCK_FRAMES),
            max_degraded_plugin_ratio_bps: 3_000,
        }
    }
}

impl TimeoutDegradationPolicy {
    pub fn validate(&self) -> BarrierResult<()> {
        let mut max_single = 0_u64;
        for r in [
            self.fade_out,
            self.drain_barrier,
            self.graph_rebuild,
            self.plugin_handshake,
            self.fade_in,
        ] {
            if r.limit_ms == 0 {
                return Err(ec("阶段超时不能为零"));
            }
            max_single = max_single.max(r.limit_ms);
        }
        if self.total_reconfig_timeout_ms < max_single {
            return Err(ec("重配置总超时小于单阶段最大超时"));
        }
        self.safe_fallback_block_size.validate(true)?;
        if self.max_degraded_plugin_ratio_bps > 10_000 {
            return Err(ec("插件旁路比例上限不能超过 10000 bps"));
        }
        Ok(())
    }

    pub fn rule_for(&self, phase: ReconfigBarrierPhase) -> Option<PhaseTimeoutRule> {
        match phase {
            P::FadeOutSilence => Some(self.fade_out),
            P::CallbackDrainBarrier => Some(self.drain_barrier),
            P::GraphAndDelayRebuild => Some(self.graph_rebuild),
            P::PluginPrepareHandshake => Some(self.plugin_handshake),
            P::FadeInResume => Some(self.fade_in),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReconfigPolicyConfig {
    pub allow_non_standard_sample_rate: bool,
    pub require_power_of_two_block_size: bool,
    pub fade_out_duration_ms: u32,
    pub fade_in_duration_ms: u32,
    pub fade_curve: FadeCurveKind,
    pub silence_threshold_dbfs: f64,
    pub max_rebuild_memory_bytes: u64,
    pub clock_continuity_mode: ClockContinuityMode,
    pub timeout_policy: TimeoutDegradationPolicy,
    pub allow_partial_auxiliary_rollback: bool,
    pub reject_reentrant_reconfig: bool,
}

impl Default for ReconfigPolicyConfig {
    fn default() -> Self {
        Self {
            allow_non_standard_sample_rate: false,
            require_power_of_two_block_size: true,
            fade_out_duration_ms: 15,
            fade_in_duration_ms: 15,
            fade_curve: FadeCurveKind::EqualPowerCosine,
            silence_threshold_dbfs: -120.0,
            max_rebuild_memory_bytes: 256 * 1024 * 1024,
            clock_continuity_mode: ClockContinuityMode::PreserveMusicalBeat,
            timeout_policy: TimeoutDegradationPolicy::default(),
            allow_partial_auxiliary_rollback: true,
            reject_reentrant_reconfig: true,
        }
    }
}

impl ReconfigPolicyConfig {
    pub fn validate(&self) -> BarrierResult<()> {
        if !(MIN_FADE_MS..=MAX_FADE_MS).contains(&self.fade_out_duration_ms)
            || !(MIN_FADE_MS..=MAX_FADE_MS).contains(&self.fade_in_duration_ms)
        {
            return Err(ec("淡入淡出时长超出允许范围"));
        }
        if !self.silence_threshold_dbfs.is_finite()
            || !(MIN_SILENCE_DBFS..=MAX_SILENCE_DBFS).contains(&self.silence_threshold_dbfs)
        {
            return Err(ec("静默底噪判定阈值超出合法范围"));
        }
        if self.max_rebuild_memory_bytes < 1_048_576 {
            return Err(ec("子系统重建内存上限至少需要 1048576 字节"));
        }
        self.timeout_policy.validate()
    }
    fn validate_fmt(&self, f: &AudioStreamFormat) -> BarrierResult<()> {
        f.validate(
            self.allow_non_standard_sample_rate,
            self.require_power_of_two_block_size,
        )
    }
    pub fn fade_samples_for_rate(&self, rate: SampleRateHz, is_fade_out: bool) -> u32 {
        let ms = if is_fade_out {
            self.fade_out_duration_ms
        } else {
            self.fade_in_duration_ms
        };
        (u64::from(rate.0) * u64::from(ms))
            .div_ceil(1_000)
            .clamp(1, u64::from(u32::MAX)) as u32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeEnvelopeState {
    pub target_samples: u32,
    pub processed_samples: u32,
    pub current_gain: f64,
    pub silence_confirmed: bool,
}

impl FadeEnvelopeState {
    pub fn new(target_samples: u32, is_fade_out: bool) -> Self {
        Self {
            target_samples: target_samples.max(1),
            processed_samples: 0,
            current_gain: if is_fade_out { 1.0 } else { 0.0 },
            silence_confirmed: false,
        }
    }
    pub fn advance(
        &mut self,
        frames: u32,
        peak_dbfs: f64,
        curve: FadeCurveKind,
        thr: f64,
        out: bool,
    ) -> BarrierResult<bool> {
        if !peak_dbfs.is_finite() {
            return Err(ef("淡入淡出实测峰值必须为有限实数"));
        }
        self.processed_samples = self
            .processed_samples
            .saturating_add(frames)
            .min(self.target_samples);
        let p = f64::from(self.processed_samples) / f64::from(self.target_samples);
        self.current_gain = curve.gain_at(p, out);
        let done = self.processed_samples >= self.target_samples && (!out || peak_dbfs <= thr);
        if done {
            self.current_gain = if out { 0.0 } else { 1.0 };
            self.silence_confirmed = out;
        }
        Ok(done)
    }
    pub fn force_silence(&mut self) {
        self.processed_samples = self.target_samples;
        self.current_gain = 0.0;
        self.silence_confirmed = true;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackDrainBarrierState {
    pub barrier_epoch: u64,
    pub in_flight_rt_callbacks: u32,
    pub in_flight_worker_jobs: u32,
    pub ring_buffer_pending_frames: u32,
    pub fence_dropped_frames: u64,
    pub drained: bool,
}

impl CallbackDrainBarrierState {
    pub fn enter(epoch: u64, rt: u32, workers: u32, pending: u32) -> Self {
        let mut s = Self {
            barrier_epoch: epoch,
            in_flight_rt_callbacks: 0,
            in_flight_worker_jobs: 0,
            ring_buffer_pending_frames: 0,
            fence_dropped_frames: 0,
            drained: false,
        };
        s.update(rt, workers, pending);
        s
    }
    pub fn update(&mut self, rt: u32, workers: u32, pending: u32) -> bool {
        (
            self.in_flight_rt_callbacks,
            self.in_flight_worker_jobs,
            self.ring_buffer_pending_frames,
        ) = (rt, workers, pending);
        self.drained = rt == 0 && workers == 0 && pending == 0;
        self.drained
    }
    pub fn fence_drop(&mut self) {
        self.fence_dropped_frames = self
            .fence_dropped_frames
            .saturating_add(u64::from(self.ring_buffer_pending_frames));
        self.update(0, 0, 0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspNodeKind {
    BiquadIirFilter,
    FirConvolver,
    DelayLine,
    ReverbTank,
    PdcCompensationLine,
    ResamplerBridge,
    FftAnalyzer,
    TempoSyncedLfo,
    MixerBus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphNodeDescriptor {
    pub node_id: String,
    pub kind: DspNodeKind,
    pub channel_count: u16,
    pub base_delay_ms: f64,
    pub cutoff_hz: Option<f64>,
    pub fft_window_ms: Option<f64>,
    pub contributes_to_pdc: bool,
}

impl GraphNodeDescriptor {
    pub fn validate(&self) -> BarrierResult<()> {
        if self.node_id.trim().is_empty() || self.channel_count == 0 || self.channel_count > 512 {
            return Err(er("图节点标识或通道数无效"));
        }
        if !self.base_delay_ms.is_finite() || self.base_delay_ms < 0.0 {
            return Err(er("图节点基础延迟非法"));
        }
        if self.cutoff_hz.is_some_and(|c| !c.is_finite() || c <= 0.0) {
            return Err(er("滤波器截止频率必须为正数"));
        }
        if self
            .fft_window_ms
            .is_some_and(|w| !w.is_finite() || w <= 0.0)
        {
            return Err(er("FFT 窗口时长必须为正数"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecomputedNodePlan {
    pub node_id: String,
    pub kind: DspNodeKind,
    pub delay_line_samples: u64,
    pub allocated_buffer_frames: u64,
    pub estimated_memory_bytes: u64,
    pub normalized_omega_rad: Option<f64>,
    pub fft_bins: Option<u32>,
    pub phase_increment_per_sample: Option<f64>,
    pub pdc_contribution_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphRebuildSummary {
    pub node_plans: BTreeMap<String, RecomputedNodePlan>,
    pub total_memory_bytes: u64,
    pub total_pdc_samples: u64,
    pub rate_ratio: SampleRateRatio,
}

pub fn compute_graph_rebuild_plan(
    nodes: &[GraphNodeDescriptor],
    from_fmt: &AudioStreamFormat,
    to_fmt: &AudioStreamFormat,
    memory_limit_bytes: u64,
) -> BarrierResult<GraphRebuildSummary> {
    let rate_ratio = SampleRateRatio::from_rates(from_fmt.sample_rate, to_fmt.sample_rate)?;
    let (sr, blk) = (
        f64::from(to_fmt.sample_rate.0),
        u64::from(to_fmt.block_size.0),
    );
    let mut node_plans = BTreeMap::new();
    let (mut total_mem, mut total_pdc) = (0_u64, 0_u64);
    for n in nodes {
        n.validate()?;
        if node_plans.contains_key(&n.node_id) {
            return Err(er(format!("图节点「{}」重复注册", n.node_id)));
        }
        let delay = ((n.base_delay_ms * sr) / 1_000.0).round() as u64;
        let omega = n
            .cutoff_hz
            .map(|c| (2.0 * core::f64::consts::PI * c.min(sr * 0.495)) / sr);
        let fft_bins = if n.kind == K::FftAnalyzer {
            Some(
                (((n.fft_window_ms.map_or(42.0, |v| v) * sr) / 1_000.0).ceil() as u32)
                    .clamp(64, 65_536)
                    .next_power_of_two(),
            )
        } else {
            None
        };
        let phase_inc = match n.kind {
            K::TempoSyncedLfo => Some(1.0 / sr),
            K::ResamplerBridge => {
                Some((rate_ratio.numerator as f64) / (rate_ratio.denominator as f64))
            }
            _ => None,
        };
        let cap = match n.kind {
            K::DelayLine | K::ReverbTank | K::PdcCompensationLine => {
                delay.saturating_add(blk * 2).max(64).next_power_of_two()
            }
            K::FirConvolver => delay.max(blk * 4).next_power_of_two(),
            K::FftAnalyzer => u64::from(fft_bins.map_or(2048, |v| v)) * 2,
            _ => blk.saturating_mul(2),
        };
        let mem = cap.saturating_mul(u64::from(n.channel_count) * 8);
        let pdc = if !n.contributes_to_pdc {
            0
        } else if n.kind == K::FirConvolver {
            delay.max(blk)
        } else if n.kind == K::ResamplerBridge {
            delay.max(32)
        } else {
            delay
        };
        total_mem = total_mem.saturating_add(mem);
        total_pdc = total_pdc.saturating_add(pdc);
        node_plans.insert(
            n.node_id.clone(),
            RecomputedNodePlan {
                node_id: n.node_id.clone(),
                kind: n.kind,
                delay_line_samples: delay,
                allocated_buffer_frames: cap,
                estimated_memory_bytes: mem,
                normalized_omega_rad: omega,
                fft_bins,
                phase_increment_per_sample: phase_inc,
                pdc_contribution_samples: pdc,
            },
        );
    }
    if total_mem > memory_limit_bytes {
        return Err(er(format!(
            "重算缓冲内存 {} 超出上限 {}",
            total_mem, memory_limit_bytes
        )));
    }
    Ok(GraphRebuildSummary {
        node_plans,
        total_memory_bytes: total_mem,
        total_pdc_samples: total_pdc,
        rate_ratio,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginFormatKind {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    BuiltinDsp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginHandshakeState {
    PendingSuspend,
    SuspendedAwaitingPrepare,
    PreparedReady,
    TimedOut,
    Failed,
    BypassedDegraded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub format: PluginFormatKind,
    pub requires_main_thread_prepare: bool,
    pub critical_for_master_bus: bool,
    pub initial_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginHandshakeRecord {
    pub descriptor: PluginDescriptor,
    pub state: PluginHandshakeState,
    pub reported_latency_samples: u32,
    pub handshake_elapsed_ms: u64,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginHandshakeOutcome {
    Prepared {
        reported_latency_samples: u32,
        elapsed_ms: u64,
    },
    TimedOut {
        elapsed_ms: u64,
    },
    Failed {
        reason: String,
        elapsed_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginHandshakeSummary {
    pub total_plugins: usize,
    pub ready_plugins: usize,
    pub bypassed_plugins: Vec<String>,
    pub total_plugin_latency_samples: u64,
    pub degraded: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportSnapshot {
    pub is_playing: bool,
    pub sample_position: u64,
    pub musical_beats: f64,
    pub tempo_bpm: f64,
    pub wall_time_us: u64,
    pub loop_enabled: bool,
    pub loop_start_beats: f64,
    pub loop_end_beats: f64,
    pub total_pdc_samples: u64,
}

impl TransportSnapshot {
    pub fn validate(&self) -> BarrierResult<()> {
        if !self.musical_beats.is_finite() || self.musical_beats < 0.0 {
            return Err(ef("音乐拍点位置必须为非负有限实数"));
        }
        if !self.tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&self.tempo_bpm)
        {
            return Err(ef("曲速 BPM 超出合法范围"));
        }
        let bad_loop = self.loop_enabled
            && (!self.loop_start_beats.is_finite()
                || !self.loop_end_beats.is_finite()
                || self.loop_start_beats < 0.0
                || self.loop_end_beats <= self.loop_start_beats);
        if bad_loop {
            return Err(ef("循环区间非法，结束拍必须大于起始拍"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportContinuityAdjustment {
    pub mode: ClockContinuityMode,
    pub previous_sample_position: u64,
    pub reconciled_sample_position: u64,
    pub previous_musical_beats: f64,
    pub reconciled_musical_beats: f64,
    pub pdc_delta_samples: i64,
    pub sub_sample_phase_error: f64,
    pub loop_wrapped: bool,
    pub monotonic_verified: bool,
}

pub fn reconcile_transport_clock(
    before: &TransportSnapshot,
    from_rate: SampleRateHz,
    to_rate: SampleRateHz,
    reconfig_window_us: u64,
    new_total_pdc_samples: u64,
    mode: ClockContinuityMode,
) -> BarrierResult<(TransportSnapshot, TransportContinuityAdjustment)> {
    before.validate()?;
    let ratio = SampleRateRatio::from_rates(from_rate, to_rate)?;
    let (sr, bps) = (f64::from(to_rate.0), before.tempo_bpm / 60.0);
    let win_sec = (reconfig_window_us as f64) / 1_000_000.0;
    let wrap = |b: f64| -> (f64, bool) {
        if before.loop_enabled && before.is_playing && b >= before.loop_end_beats {
            let len = before.loop_end_beats - before.loop_start_beats;
            (
                before.loop_start_beats + ((b - before.loop_start_beats) % len),
                true,
            )
        } else {
            (b, false)
        }
    };
    let (pos, beats, perr, wrapped) = match mode {
        M::PreserveMusicalBeat => {
            let (b, w) = wrap(
                before.musical_beats
                    + if before.is_playing {
                        win_sec * bps
                    } else {
                        0.0
                    },
            );
            let ex = (b / bps) * sr;
            let r = ex.round().max(0.0) as u64;
            (r, b, (ex - (r as f64)).abs(), w)
        }
        M::PreserveWallClockSeconds => {
            let sec = (before.sample_position as f64) / f64::from(from_rate.0)
                + if before.is_playing { win_sec } else { 0.0 };
            let ex = sec * sr;
            let r = ex.round().max(0.0) as u64;
            let (b, w) = wrap(sec * bps);
            (r, b, (ex - (r as f64)).abs(), w)
        }
        M::PreserveSampleCounter | M::FreezeDuringReconfig => {
            let s = ratio.scale_round(before.sample_position);
            let rf = (ratio.numerator as f64) / (ratio.denominator as f64);
            (
                s,
                before.musical_beats,
                ((before.sample_position as f64) * rf - (s as f64)).abs(),
                false,
            )
        }
    };
    let mut after = before.clone();
    after.wall_time_us = before.wall_time_us.saturating_add(reconfig_window_us);
    after.total_pdc_samples = new_total_pdc_samples;
    after.sample_position = pos;
    after.musical_beats = beats;
    let adj = TransportContinuityAdjustment {
        mode,
        previous_sample_position: before.sample_position,
        reconciled_sample_position: pos,
        previous_musical_beats: before.musical_beats,
        reconciled_musical_beats: beats,
        pdc_delta_samples: (new_total_pdc_samples as i64) - (before.total_pdc_samples as i64),
        sub_sample_phase_error: perr,
        loop_wrapped: wrapped,
        monotonic_verified: wrapped || (beats + 1e-9 >= before.musical_beats),
    };
    Ok((after, adj))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceDriverKind {
    Asio,
    WasapiExclusive,
    CoreAudio,
    PipeWire,
    Jack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointRole {
    MasterClockOutput,
    PrimaryInput,
    AuxiliaryMonitorOutput,
    ExternalClockFollower,
}

impl EndpointRole {
    pub fn apply_priority(self) -> u8 {
        match self {
            Self::MasterClockOutput => 0,
            Self::PrimaryInput => 1,
            Self::AuxiliaryMonitorOutput => 2,
            Self::ExternalClockFollower => 3,
        }
    }
    pub fn is_critical(self) -> bool {
        matches!(self, Self::MasterClockOutput | Self::PrimaryInput)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointApplyState {
    Pending,
    Verified,
    ApplyFailed,
    RolledBack,
    RollbackFailed,
    DetachedDegraded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEndpointBinding {
    pub endpoint_id: String,
    pub driver: DeviceDriverKind,
    pub role: EndpointRole,
    pub supported_rates: BTreeSet<SampleRateHz>,
    pub supported_blocks: BTreeSet<BlockSizeFrames>,
    pub state: EndpointApplyState,
    pub last_error: Option<String>,
}

impl AudioEndpointBinding {
    pub fn supports_format(&self, fmt: &AudioStreamFormat) -> bool {
        (self.supported_rates.is_empty() || self.supported_rates.contains(&fmt.sample_rate))
            && (self.supported_blocks.is_empty() || self.supported_blocks.contains(&fmt.block_size))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackPlan {
    pub ordered_endpoint_ids: Vec<String>,
    pub target_checkpoint_format: AudioStreamFormat,
    pub trigger_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub fully_restored: bool,
    pub restored_endpoints: Vec<String>,
    pub detached_auxiliary_endpoints: Vec<String>,
    pub failed_critical_endpoints: Vec<String>,
    pub final_phase: ReconfigBarrierPhase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierAuditEntry {
    pub timestamp_ms: u64,
    pub from_phase: ReconfigBarrierPhase,
    pub to_phase: ReconfigBarrierPhase,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveReconfigSession {
    pub request_id: u64,
    pub started_at_ms: u64,
    pub phase_entered_at_ms: u64,
    pub previous_format: AudioStreamFormat,
    pub target_format: AudioStreamFormat,
    pub fade_out: FadeEnvelopeState,
    pub drain_barrier: Option<CallbackDrainBarrierState>,
    pub rebuild_summary: Option<GraphRebuildSummary>,
    pub plugin_records: BTreeMap<String, PluginHandshakeRecord>,
    pub fade_in: Option<FadeEnvelopeState>,
    pub transport_before: TransportSnapshot,
    pub degraded_actions_taken: Vec<DegradationAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierHealthSeverity {
    Healthy,
    DegradedWarning,
    CriticalFault,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarrierDiagnosticSnapshot {
    pub config_epoch: u64,
    pub phase: ReconfigBarrierPhase,
    pub severity: BarrierHealthSeverity,
    pub active_format: AudioStreamFormat,
    pub total_pdc_samples: u64,
    pub xrun_fence_dropped_frames: u64,
    pub bypassed_plugin_count: usize,
    pub detached_endpoint_count: usize,
    pub audit_count: usize,
    pub summary_message: String,
}

#[derive(Debug, Clone)]
pub struct ReconfigBarrierOrchestrator {
    policy: ReconfigPolicyConfig,
    config_epoch: u64,
    next_request_id: u64,
    current_phase: ReconfigBarrierPhase,
    stable_format: AudioStreamFormat,
    transport: TransportSnapshot,
    graph_nodes: Vec<GraphNodeDescriptor>,
    plugins: Vec<PluginDescriptor>,
    endpoints: BTreeMap<String, AudioEndpointBinding>,
    active_session: Option<ActiveReconfigSession>,
    audit_log: Vec<BarrierAuditEntry>,
}

impl ReconfigBarrierOrchestrator {
    pub fn new(
        policy: ReconfigPolicyConfig,
        initial_format: AudioStreamFormat,
        initial_transport: TransportSnapshot,
        graph_nodes: Vec<GraphNodeDescriptor>,
        plugins: Vec<PluginDescriptor>,
        endpoints: Vec<AudioEndpointBinding>,
    ) -> BarrierResult<Self> {
        policy.validate()?;
        policy.validate_fmt(&initial_format)?;
        initial_transport.validate()?;
        let mut seen = BTreeSet::new();
        for n in &graph_nodes {
            n.validate()?;
            if !seen.insert(&n.node_id) {
                return Err(er("音频图存在重复节点标识"));
            }
        }
        seen.clear();
        for p in &plugins {
            if p.plugin_id.trim().is_empty() || !seen.insert(&p.plugin_id) {
                return Err(ec("插件清单存在空或重复标识"));
            }
        }
        let mut endpoint_map = BTreeMap::new();
        let mut has_master = false;
        for mut ep in endpoints {
            if ep.endpoint_id.trim().is_empty() {
                return Err(ec("音频端点标识不能为空"));
            }
            has_master |= ep.role == EndpointRole::MasterClockOutput;
            ep.state = E::Verified;
            ep.last_error = None;
            if endpoint_map.insert(ep.endpoint_id.clone(), ep).is_some() {
                return Err(ec("多端音频拓扑存在重复端点"));
            }
        }
        if !has_master {
            return Err(ec("缺少主时钟输出端点"));
        }
        Ok(Self {
            policy,
            config_epoch: 1,
            next_request_id: 1,
            current_phase: P::Idle,
            stable_format: initial_format,
            transport: initial_transport,
            graph_nodes,
            plugins,
            endpoints: endpoint_map,
            active_session: None,
            audit_log: Vec::new(),
        })
    }

    pub fn phase(&self) -> P {
        self.current_phase
    }
    pub fn config_epoch(&self) -> u64 {
        self.config_epoch
    }
    pub fn stable_format(&self) -> &AudioStreamFormat {
        &self.stable_format
    }

    pub fn endpoint_apply_order(&self) -> Vec<String> {
        let mut v: Vec<_> = self
            .endpoints
            .iter()
            .map(|(id, ep)| (ep.role.apply_priority(), id))
            .collect();
        v.sort();
        v.into_iter().map(|(_, id)| id.clone()).collect()
    }

    pub fn endpoint_rollback_order(&self) -> Vec<String> {
        let mut order = self.endpoint_apply_order();
        order.reverse();
        order
    }

    fn require_phase(&self, req: P, msg: &str) -> BarrierResult<()> {
        if self.current_phase != req {
            return Err(et(format!("阶段「{}」禁止：{}", self.current_phase, msg)));
        }
        Ok(())
    }

    fn session_ref(&self) -> BarrierResult<&ActiveReconfigSession> {
        self.active_session
            .as_ref()
            .ok_or_else(|| et("当前无活动重配置会话"))
    }

    fn session_mut(&mut self) -> BarrierResult<&mut ActiveReconfigSession> {
        self.active_session
            .as_mut()
            .ok_or_else(|| et("当前无活动重配置会话"))
    }

    fn transit(&mut self, ts: u64, to: P, code: &str, msg: impl Into<String>) {
        let from = self.current_phase;
        self.current_phase = to;
        self.audit_log.push(BarrierAuditEntry {
            timestamp_ms: ts,
            from_phase: from,
            to_phase: to,
            code: code.to_string(),
            message: msg.into(),
        });
    }

    fn log(&mut self, ts: u64, code: &str, msg: impl Into<String>) {
        self.transit(ts, self.current_phase, code, msg);
    }

    fn degrade(&mut self, ts: u64, to: P, act: A, code: &str, msg: &str) {
        if let Some(s) = self.active_session.as_mut() {
            s.phase_entered_at_ms = ts;
            s.degraded_actions_taken.push(act);
        }
        self.transit(ts, to, code, msg);
    }

    fn check_critical_endpoints(&self, target: &AudioStreamFormat) -> BarrierResult<()> {
        for (id, ep) in &self.endpoints {
            if ep.role.is_critical() && !ep.supports_format(target) {
                return Err(ef(format!("关键端点「{}」不支持目标格式", id)));
            }
        }
        Ok(())
    }

    pub fn preflight_plan(&self, target: &AudioStreamFormat) -> BarrierResult<GraphRebuildSummary> {
        self.policy.validate_fmt(target)?;
        self.check_critical_endpoints(target)?;
        compute_graph_rebuild_plan(
            &self.graph_nodes,
            &self.stable_format,
            target,
            self.policy.max_rebuild_memory_bytes,
        )
    }

    pub fn begin_reconfig(&mut self, target: AudioStreamFormat, now_ms: u64) -> BarrierResult<u64> {
        if self.current_phase == P::FaultHalted {
            return Err(et("引擎处于安全停机态，需先复位"));
        }
        if !matches!(self.current_phase, P::Idle | P::RolledBack) {
            let k = if self.policy.reject_reentrant_reconfig {
                BarrierErrorKind::ReentrantRejected
            } else {
                BarrierErrorKind::InvalidTransition
            };
            return Err(err(
                k,
                format!("屏障活动（{}），拒绝并发", self.current_phase),
            ));
        }
        self.policy.validate_fmt(&target)?;
        if self.stable_format == target {
            return Err(ef("目标格式与当前稳定配置一致，无需重配置"));
        }
        self.check_critical_endpoints(&target)?;
        let req_id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        let fade_samples = self
            .policy
            .fade_samples_for_rate(self.stable_format.sample_rate, true);
        let plugin_records = self
            .plugins
            .iter()
            .map(|p| {
                (
                    p.plugin_id.clone(),
                    PluginHandshakeRecord {
                        descriptor: p.clone(),
                        state: S::PendingSuspend,
                        reported_latency_samples: p.initial_latency_samples,
                        handshake_elapsed_ms: 0,
                        diagnostic: None,
                    },
                )
            })
            .collect();
        for ep in self.endpoints.values_mut() {
            ep.state = E::Pending;
            ep.last_error = None;
        }
        self.active_session = Some(ActiveReconfigSession {
            request_id: req_id,
            started_at_ms: now_ms,
            phase_entered_at_ms: now_ms,
            previous_format: self.stable_format.clone(),
            target_format: target,
            fade_out: FadeEnvelopeState::new(fade_samples, true),
            drain_barrier: None,
            rebuild_summary: None,
            plugin_records,
            fade_in: None,
            transport_before: self.transport.clone(),
            degraded_actions_taken: Vec::new(),
        });
        self.transit(
            now_ms,
            P::FadeOutSilence,
            "RECONFIG_BEGIN",
            "启动重配置屏障",
        );
        Ok(req_id)
    }

    pub fn advance_fade_out(
        &mut self,
        frames: u32,
        peak_dbfs: f64,
        rt: u32,
        workers: u32,
        pending: u32,
        now_ms: u64,
    ) -> BarrierResult<P> {
        self.require_phase(P::FadeOutSilence, "推进淡出包络")?;
        let (curve, thr, ep) = (
            self.policy.fade_curve,
            self.policy.silence_threshold_dbfs,
            self.config_epoch.saturating_add(1),
        );
        let s = self.session_mut()?;
        if s.fade_out.advance(frames, peak_dbfs, curve, thr, true)? {
            s.drain_barrier = Some(CallbackDrainBarrierState::enter(ep, rt, workers, pending));
            s.phase_entered_at_ms = now_ms;
            self.transit(
                now_ms,
                P::CallbackDrainBarrier,
                "FADE_OUT_DONE",
                "淡出静默确认",
            );
        }
        Ok(self.current_phase)
    }

    pub fn ack_callback_drain(
        &mut self,
        rt: u32,
        workers: u32,
        pending: u32,
        now_ms: u64,
    ) -> BarrierResult<P> {
        self.require_phase(P::CallbackDrainBarrier, "确认回调排空")?;
        let s = self.session_mut()?;
        let b = s
            .drain_barrier
            .as_mut()
            .ok_or_else(|| et("回调排空屏障尚未初始化"))?;
        if !b.update(rt, workers, pending) {
            return Err(err(
                BarrierErrorKind::DrainPending,
                "实时回调或环形缓冲尚未排空归零",
            ));
        }
        s.phase_entered_at_ms = now_ms;
        self.transit(
            now_ms,
            P::GraphAndDelayRebuild,
            "DRAIN_DONE",
            "排空屏障完成",
        );
        Ok(self.current_phase)
    }

    pub fn execute_graph_rebuild(&mut self, now_ms: u64) -> BarrierResult<GraphRebuildSummary> {
        self.require_phase(P::GraphAndDelayRebuild, "执行图与延迟线重算")?;
        let (from_fmt, to_fmt) = {
            let s = self.session_ref()?;
            (s.previous_format.clone(), s.target_format.clone())
        };
        let summary = match compute_graph_rebuild_plan(
            &self.graph_nodes,
            &from_fmt,
            &to_fmt,
            self.policy.max_rebuild_memory_bytes,
        ) {
            Ok(s) => s,
            Err(err_val) => {
                let _ = self.begin_rollback(format!("图重建失败：{}", err_val), now_ms);
                return Err(err_val);
            }
        };
        if let Some(s) = self.active_session.as_mut() {
            s.rebuild_summary = Some(summary.clone());
            s.phase_entered_at_ms = now_ms;
            for rec in s.plugin_records.values_mut() {
                rec.state = S::SuspendedAwaitingPrepare;
            }
        }
        self.transit(
            now_ms,
            P::PluginPrepareHandshake,
            "REBUILD_DONE",
            "图与延迟线重算完成",
        );
        Ok(summary)
    }

    pub fn submit_plugin_handshake(
        &mut self,
        pid: &str,
        out: PluginHandshakeOutcome,
        ts: u64,
    ) -> BarrierResult<S> {
        self.require_phase(P::PluginPrepareHandshake, "提交插件握手回执")?;
        let byp =
            self.policy.timeout_policy.plugin_handshake.action == A::BypassFaultyPluginsAndContinue;
        let (st, crit) = {
            let s = self.session_mut()?;
            let rec = s
                .plugin_records
                .get_mut(pid)
                .ok_or_else(|| ep(format!("插件「{}」未注册", pid)))?;
            let fail = match out {
                PluginHandshakeOutcome::Prepared {
                    reported_latency_samples,
                    elapsed_ms,
                } => {
                    (
                        rec.state,
                        rec.reported_latency_samples,
                        rec.handshake_elapsed_ms,
                        rec.diagnostic,
                    ) = (S::PreparedReady, reported_latency_samples, elapsed_ms, None);
                    None
                }
                PluginHandshakeOutcome::TimedOut { elapsed_ms } => Some((
                    S::TimedOut,
                    format!("握手超时（{} ms）", elapsed_ms),
                    elapsed_ms,
                )),
                PluginHandshakeOutcome::Failed { reason, elapsed_ms } => {
                    Some((S::Failed, reason, elapsed_ms))
                }
            };
            let mut crit = None;
            if let Some((fst, msg, ms)) = fail {
                rec.handshake_elapsed_ms = ms;
                if rec.descriptor.critical_for_master_bus || !byp {
                    (rec.state, rec.diagnostic, crit) = (fst, Some(msg.clone()), Some(msg));
                } else {
                    (rec.state, rec.reported_latency_samples, rec.diagnostic) =
                        (S::BypassedDegraded, 0, Some(msg));
                    s.degraded_actions_taken
                        .push(A::BypassFaultyPluginsAndContinue);
                }
            }
            (rec.state, crit)
        };
        if let Some(reason) = crit {
            let msg = format!("关键插件「{}」失败：{}", pid, reason);
            let _ = self.begin_rollback(msg.clone(), ts);
            return Err(ep(msg));
        }
        self.log(ts, "PLUGIN_ACK", format!("插件「{}」握手确认", pid));
        Ok(st)
    }

    pub fn complete_plugin_handshake_phase(
        &mut self,
        ts: u64,
    ) -> BarrierResult<PluginHandshakeSummary> {
        self.require_phase(P::PluginPrepareHandshake, "结算插件握手阶段")?;
        let max_bps = self.policy.timeout_policy.max_degraded_plugin_ratio_bps;
        let s = self.session_ref()?;
        let (mut ready, mut bypassed, mut lat) = (0_usize, Vec::new(), 0_u64);
        for (pid, rec) in &s.plugin_records {
            match rec.state {
                S::PreparedReady => {
                    ready += 1;
                    lat = lat.saturating_add(u64::from(rec.reported_latency_samples));
                }
                S::BypassedDegraded => bypassed.push(pid.clone()),
                S::PendingSuspend | S::SuspendedAwaitingPrepare => {
                    return Err(et(format!("插件「{}」未完成握手", pid)));
                }
                S::TimedOut | S::Failed => return Err(ep(format!("插件「{}」握手失败", pid))),
            }
        }
        let total = s.plugin_records.len();
        let bad_ratio = total > 0 && (bypassed.len() * 10_000) / total > usize::from(max_bps);
        let graph_pdc = s
            .rebuild_summary
            .as_ref()
            .map_or(0, |r| r.total_pdc_samples);
        let (from_r, to_r, start_ms) = (
            s.previous_format.sample_rate,
            s.target_format.sample_rate,
            s.started_at_ms,
        );
        let tb = s.transport_before.clone();
        let summary = PluginHandshakeSummary {
            total_plugins: total,
            ready_plugins: ready,
            degraded: !bypassed.is_empty(),
            bypassed_plugins: bypassed,
            total_plugin_latency_samples: lat,
        };
        if bad_ratio {
            let msg = format!("降级插件比例超上限（{} bps）", max_bps);
            let _ = self.begin_rollback(msg.clone(), ts);
            return Err(ep(msg));
        }
        let win_us = ts.saturating_sub(start_ms).saturating_mul(1_000);
        let pdc = graph_pdc.saturating_add(summary.total_plugin_latency_samples);
        let (reconciled, _) = reconcile_transport_clock(
            &tb,
            from_r,
            to_r,
            win_us,
            pdc,
            self.policy.clock_continuity_mode,
        )?;
        let fi = self.policy.fade_samples_for_rate(to_r, false);
        self.transport = reconciled;
        if let Some(s) = self.active_session.as_mut() {
            s.fade_in = Some(FadeEnvelopeState::new(fi, false));
            s.phase_entered_at_ms = ts;
        }
        self.transit(
            ts,
            P::FadeInResume,
            "PLUGIN_PHASE_DONE",
            "插件握手完成进入淡入",
        );
        Ok(summary)
    }

    pub fn record_endpoint_apply(
        &mut self,
        id: &str,
        ok: bool,
        detail: Option<String>,
        ts: u64,
    ) -> BarrierResult<E> {
        let _ = self.session_ref()?;
        let ep = self
            .endpoints
            .get_mut(id)
            .ok_or_else(|| ec(format!("端点「{}」未注册", id)))?;
        ep.state = if ok { E::Verified } else { E::ApplyFailed };
        ep.last_error = if ok {
            None
        } else {
            detail.or_else(|| Some("驱动拒绝目标格式".to_string()))
        };
        let (crit, st) = (ep.role.is_critical(), ep.state);
        if !ok && crit {
            let _ = self.begin_rollback(format!("关键端点「{}」应用失败", id), ts);
        } else {
            self.log(ts, "ENDPOINT_APPLY", format!("端点「{}」状态更新", id));
        }
        Ok(st)
    }

    pub fn advance_fade_in(
        &mut self,
        frames: u32,
        peak_dbfs: f64,
        now_ms: u64,
    ) -> BarrierResult<P> {
        self.require_phase(P::FadeInResume, "推进淡入恢复")?;
        let (curve, thr) = (self.policy.fade_curve, self.policy.silence_threshold_dbfs);
        let (done, target_fmt) = {
            let s = self.session_mut()?;
            let fi = s.fade_in.as_mut().ok_or_else(|| et("淡入包络未初始化"))?;
            (
                fi.advance(frames, peak_dbfs, curve, thr, false)?,
                s.target_format.clone(),
            )
        };
        if done {
            for ep in self.endpoints.values_mut() {
                if ep.state == E::Pending {
                    ep.state = E::Verified;
                }
            }
            self.stable_format = target_fmt;
            self.config_epoch = self.config_epoch.saturating_add(1);
            self.transit(now_ms, P::Idle, "RECONFIG_COMMITTED", "重配置提交生效");
        }
        Ok(self.current_phase)
    }

    pub fn evaluate_timeout(&mut self, ts: u64) -> BarrierResult<Option<A>> {
        let Some(s) = self.active_session.as_ref() else {
            return Ok(None);
        };
        if ts.saturating_sub(s.started_at_ms) > self.policy.timeout_policy.total_reconfig_timeout_ms
        {
            let _ = self.begin_rollback("重配置总耗时超上限".to_string(), ts);
            return Ok(Some(A::TriggerDeviceRollback));
        }
        let Some(r) = self.policy.timeout_policy.rule_for(self.current_phase) else {
            return Ok(None);
        };
        if ts.saturating_sub(s.phase_entered_at_ms) <= r.limit_ms {
            return Ok(None);
        }
        let prev = self.current_phase;
        match r.action {
            A::ForceZeroMuteAndProceed => {
                let ep = self.config_epoch.saturating_add(1);
                if let Some(s) = self.active_session.as_mut() {
                    s.fade_out.force_silence();
                    s.drain_barrier = Some(CallbackDrainBarrierState::enter(ep, 0, 0, 0));
                }
                self.degrade(
                    ts,
                    P::CallbackDrainBarrier,
                    r.action,
                    "TIMEOUT_MUTE",
                    "淡出超时强静音",
                );
            }
            A::FenceDropInFlightAndProceed => {
                if let Some(b) = self
                    .active_session
                    .as_mut()
                    .and_then(|s| s.drain_barrier.as_mut())
                {
                    b.fence_drop();
                }
                self.degrade(
                    ts,
                    P::GraphAndDelayRebuild,
                    r.action,
                    "TIMEOUT_FENCE",
                    "排空超时围栏丢帧",
                );
            }
            A::BypassFaultyPluginsAndContinue => {
                let (mut crit, mut cnt) = (None, 0_usize);
                if let Some(s) = self.active_session.as_mut() {
                    for (pid, rec) in s.plugin_records.iter_mut() {
                        if !matches!(rec.state, S::PendingSuspend | S::SuspendedAwaitingPrepare) {
                            continue;
                        }
                        if rec.descriptor.critical_for_master_bus {
                            rec.state = S::TimedOut;
                            crit = Some(pid.clone());
                        } else {
                            rec.state = S::BypassedDegraded;
                            rec.reported_latency_samples = 0;
                            cnt += 1;
                        }
                    }
                    if cnt > 0 {
                        s.degraded_actions_taken.push(r.action);
                    }
                }
                if let Some(cid) = crit {
                    let _ = self.begin_rollback(format!("关键插件「{}」超时", cid), ts);
                    return Ok(Some(A::TriggerDeviceRollback));
                }
                self.log(ts, "TIMEOUT_BYPASS", format!("超时旁路 {} 插件", cnt));
            }
            A::DowngradeBlockSizeToSafeFallback => {
                let fb = self.policy.timeout_policy.safe_fallback_block_size;
                if let Some(s) = self.active_session.as_mut() {
                    s.target_format.block_size = fb;
                }
                self.degrade(
                    ts,
                    P::DegradedFallback,
                    r.action,
                    "TIMEOUT_BLOCK_FB",
                    "超时降级块长",
                );
            }
            A::TriggerDeviceRollback => {
                let _ = self.begin_rollback(format!("阶段「{}」超时回滚", prev), ts);
            }
            A::SafeStopAudioEngine => {
                self.degrade(ts, P::FaultHalted, r.action, "TIMEOUT_HALT", "超时停机")
            }
        }
        Ok(Some(r.action))
    }

    pub fn resume_from_degraded_block_fallback(&mut self, now_ms: u64) -> BarrierResult<P> {
        self.require_phase(P::DegradedFallback, "从降级保护态重启节点重建")?;
        self.session_mut()?.phase_entered_at_ms = now_ms;
        self.transit(
            now_ms,
            P::GraphAndDelayRebuild,
            "FALLBACK_RETRY",
            "切换安全块长重启",
        );
        Ok(self.current_phase)
    }

    pub fn begin_rollback(&mut self, reason: String, now_ms: u64) -> BarrierResult<RollbackPlan> {
        let order = self.endpoint_rollback_order();
        let s = self.session_mut()?;
        s.phase_entered_at_ms = now_ms;
        s.degraded_actions_taken.push(A::TriggerDeviceRollback);
        let plan = RollbackPlan {
            ordered_endpoint_ids: order,
            target_checkpoint_format: s.previous_format.clone(),
            trigger_reason: reason.clone(),
        };
        self.transit(
            now_ms,
            P::RollingBack,
            "ROLLBACK_START",
            format!("启动逆序回滚：{}", reason),
        );
        Ok(plan)
    }

    pub fn record_endpoint_rollback(
        &mut self,
        id: &str,
        ok: bool,
        detail: Option<String>,
        ts: u64,
    ) -> BarrierResult<E> {
        self.require_phase(P::RollingBack, "记录端点回滚")?;
        let aux = self.policy.allow_partial_auxiliary_rollback;
        let ep = self
            .endpoints
            .get_mut(id)
            .ok_or_else(|| ec(format!("端点「{}」未注册", id)))?;
        (ep.state, ep.last_error) = if ok {
            (E::RolledBack, None)
        } else if !ep.role.is_critical() && aux {
            (
                E::DetachedDegraded,
                detail.or_else(|| Some("辅助端点回滚失败已摘除".to_string())),
            )
        } else {
            (
                E::RollbackFailed,
                detail.or_else(|| Some("关键端点回滚失败".to_string())),
            )
        };
        let st = ep.state;
        self.log(ts, "ROLLBACK_EP", format!("端点「{}」回滚记录", id));
        Ok(st)
    }

    pub fn finalize_rollback(&mut self, ts: u64) -> BarrierResult<RollbackOutcome> {
        self.require_phase(P::RollingBack, "结算多端回滚")?;
        let (pf, pt) = {
            let s = self.session_ref()?;
            (s.previous_format.clone(), s.transport_before.clone())
        };
        let (mut rest, mut det, mut fail) = (Vec::new(), Vec::new(), Vec::new());
        for (id, ep) in &self.endpoints {
            match ep.state {
                E::RolledBack | E::Verified => rest.push(id.clone()),
                E::DetachedDegraded => det.push(id.clone()),
                E::RollbackFailed => fail.push(id.clone()),
                _ if ep.role.is_critical() || !self.policy.allow_partial_auxiliary_rollback => {
                    fail.push(id.clone())
                }
                _ => det.push(id.clone()),
            }
        }
        if !fail.is_empty() {
            let msg = format!("关键端点回滚失败（{}）已停机", fail.join("、"));
            self.degrade(
                ts,
                P::FaultHalted,
                A::SafeStopAudioEngine,
                "ROLLBACK_HALT",
                &msg,
            );
            return Err(eb(msg));
        }
        let fully_restored = det.is_empty();
        (self.stable_format, self.transport) = (pf, pt);
        self.transit(ts, P::RolledBack, "ROLLBACK_OK", "多端设备回滚完成");
        Ok(RollbackOutcome {
            fully_restored,
            restored_endpoints: rest,
            detached_auxiliary_endpoints: det,
            failed_critical_endpoints: fail,
            final_phase: P::RolledBack,
        })
    }

    pub fn reset_from_fault_halt(&mut self, now_ms: u64) -> BarrierResult<()> {
        self.require_phase(P::FaultHalted, "执行故障安全复位")?;
        for ep in self.endpoints.values_mut() {
            ep.state = E::Verified;
            ep.last_error = None;
        }
        self.active_session = None;
        self.transit(now_ms, P::Idle, "FAULT_RESET", "故障安全复位完成");
        Ok(())
    }

    pub fn diagnostic_snapshot(&self) -> BarrierDiagnosticSnapshot {
        let det = self
            .endpoints
            .values()
            .filter(|e| e.state == E::DetachedDegraded)
            .count();
        let (drop, byp, deg) = self.active_session.as_ref().map_or((0, 0, false), |s| {
            (
                s.drain_barrier
                    .as_ref()
                    .map_or(0, |b| b.fence_dropped_frames),
                s.plugin_records
                    .values()
                    .filter(|r| r.state == S::BypassedDegraded)
                    .count(),
                !s.degraded_actions_taken.is_empty(),
            )
        });
        let warn = deg
            || drop > 0
            || byp > 0
            || det > 0
            || matches!(self.current_phase, P::DegradedFallback | P::RolledBack);
        let (severity, summary_message) = if self.current_phase == P::FaultHalted {
            (H::CriticalFault, "音频引擎处于安全静默停机态".to_string())
        } else if warn {
            (H::DegradedWarning, "引擎已触发降级或回滚保护".to_string())
        } else {
            (
                H::Healthy,
                format!("重配置屏障健康，纪元 #{}", self.config_epoch),
            )
        };
        BarrierDiagnosticSnapshot {
            config_epoch: self.config_epoch,
            phase: self.current_phase,
            severity,
            active_format: self.stable_format.clone(),
            total_pdc_samples: self.transport.total_pdc_samples,
            xrun_fence_dropped_frames: drop,
            bypassed_plugin_count: byp,
            detached_endpoint_count: det,
            audit_count: self.audit_log.len(),
            summary_message,
        }
    }
}

#[cfg(test)]
mod tests;
