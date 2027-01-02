use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const SAFE_NYQUIST_RATIO: f64 = 0.45;
const STABILITY_EPSILON: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StandardSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl StandardSampleRate {
    pub fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn from_hz(hz: u32) -> Option<Self> {
        match hz {
            44_100 => Some(Self::Hz44100),
            48_000 => Some(Self::Hz48000),
            88_200 => Some(Self::Hz88200),
            96_000 => Some(Self::Hz96000),
            176_400 => Some(Self::Hz176400),
            192_000 => Some(Self::Hz192000),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LiveSwitchPhase {
    Idle,
    FadeOutPending,
    BarrierQuiescing,
    DrainingBuffers,
    RecalculatingDsp,
    CommitPending,
    FadeInPending,
    RolledBack,
}

impl LiveSwitchPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲稳态",
            Self::FadeOutPending => "淡出静音等待",
            Self::BarrierQuiescing => "时序屏障静默收敛",
            Self::DrainingBuffers => "缓存排空执行",
            Self::RecalculatingDsp => "数字信号处理系数重算",
            Self::CommitPending => "原子提交待生效",
            Self::FadeInPending => "淡入恢复等待",
            Self::RolledBack => "已回滚至原采样率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarrierParticipantKind {
    AudioCallbackThread,
    DspWorkerPool,
    DiskStreamReader,
    MidiClockSync,
    PluginHostBridge,
}

impl BarrierParticipantKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioCallbackThread => "音频回调实时线程",
            Self::DspWorkerPool => "数字信号处理工作池",
            Self::DiskStreamReader => "磁盘流式读取线程",
            Self::MidiClockSync => "乐器数字接口时钟同步器",
            Self::PluginHostBridge => "插件宿主桥接器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierAckRecord {
    pub participant: BarrierParticipantKind,
    pub epoch: u64,
    pub quiescent_frame: u64,
    pub pending_frames_after_quiesce: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarrierBudget {
    pub max_fade_out_ms: u32,
    pub max_fade_in_ms: u32,
    pub max_quiesce_cycles: u32,
    pub max_total_latency_us: u64,
    pub max_allowed_xruns: u32,
}

impl Default for BarrierBudget {
    fn default() -> Self {
        Self {
            max_fade_out_ms: 8,
            max_fade_in_ms: 8,
            max_quiesce_cycles: 4,
            max_total_latency_us: 35_000,
            max_allowed_xruns: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    EqualPowerCosine,
    RaisedCosineHann,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FadeRampSpec {
    pub curve: FadeCurveKind,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub zero_crossing_aligned: bool,
}

impl FadeRampSpec {
    pub fn compute(
        source_rate_hz: u32,
        target_rate_hz: u32,
        budget: &BarrierBudget,
        curve: FadeCurveKind,
        zero_crossing_aligned: bool,
    ) -> Result<Self, LiveSwitchError> {
        validate_sample_rate(source_rate_hz)?;
        validate_sample_rate(target_rate_hz)?;
        if budget.max_fade_out_ms == 0 || budget.max_fade_in_ms == 0 {
            return Err(LiveSwitchError::InvalidBudget(
                "淡出与淡入时长预算必须大于零毫秒".to_string(),
            ));
        }
        let fade_out_frames = ms_to_frames_ceil(budget.max_fade_out_ms, source_rate_hz);
        let fade_in_frames = ms_to_frames_ceil(budget.max_fade_in_ms, target_rate_hz);
        Ok(Self {
            curve,
            fade_out_frames,
            fade_in_frames,
            zero_crossing_aligned,
        })
    }

    pub fn gain_at_step(&self, step: u32, total_frames: u32, is_fade_out: bool) -> f64 {
        if total_frames == 0 {
            return if is_fade_out { 0.0 } else { 1.0 };
        }
        let clamped = step.min(total_frames) as f64 / total_frames as f64;
        let progress = if is_fade_out { 1.0 - clamped } else { clamped };
        match self.curve {
            FadeCurveKind::Linear => progress,
            FadeCurveKind::EqualPowerCosine => (progress * 0.5 * PI).sin(),
            FadeCurveKind::RaisedCosineHann => 0.5 * (1.0 - (PI * progress).cos()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NyquistClampPolicy {
    RejectSwitch,
    ClampToSafeRatio,
    BypassNode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DspNodeSpec {
    BiquadLowPass {
        cutoff_hz: f64,
        q_factor: f64,
    },
    BiquadHighPass {
        cutoff_hz: f64,
        q_factor: f64,
    },
    BiquadPeakingEq {
        center_hz: f64,
        q_factor: f64,
        gain_db: f64,
    },
    OnePoleSmoother {
        time_constant_ms: f64,
    },
    DelayLine {
        delay_ms: f64,
        max_capacity_frames: u32,
    },
    DynamicsEnvelope {
        attack_ms: f64,
        release_ms: f64,
    },
    ResamplerBridge {
        source_stream_rate_hz: u32,
        sinc_taps: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspNodeRegistration {
    pub node_id: String,
    pub spec: DspNodeSpec,
    pub nyquist_policy: NyquistClampPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ComputedDspCoefficients {
    Biquad {
        b0: f64,
        b1: f64,
        b2: f64,
        a1: f64,
        a2: f64,
        effective_freq_hz: f64,
        clamped: bool,
    },
    OnePole {
        alpha: f64,
    },
    Delay {
        delay_frames: u32,
        fractional_offset: f64,
    },
    Dynamics {
        attack_coeff: f64,
        release_coeff: f64,
    },
    Resampler {
        ratio: f64,
        phase_step: f64,
        sinc_taps: u32,
    },
    Bypassed {
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspCoefficientBank {
    pub sample_rate_hz: u32,
    pub epoch: u64,
    pub entries: BTreeMap<String, ComputedDspCoefficients>,
    pub clamped_nodes: BTreeSet<String>,
    pub bypassed_nodes: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioBufferKind {
    RingBuffer,
    DelayHistory,
    FftOverlapWindow,
    ConvolutionPartition,
    LookaheadQueue,
    PluginSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferDrainPolicy {
    ZeroFill,
    DrainToEmpty,
    ResampleCarryover,
    ReallocateAndZero,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBufferRegistration {
    pub buffer_id: String,
    pub kind: AudioBufferKind,
    pub channels: u16,
    pub bytes_per_sample: u16,
    pub capacity_frames: u32,
    pub pending_frames: u32,
    pub drain_policy: BufferDrainPolicy,
    pub requires_dc_clear: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferDrainOutcome {
    pub buffer_id: String,
    pub policy: BufferDrainPolicy,
    pub drained_frames: u32,
    pub new_capacity_frames: u32,
    pub memory_delta_bytes: i64,
    pub dc_offset_cleared: bool,
    pub residual_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferDrainSummary {
    pub epoch: u64,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub outcomes: BTreeMap<String, BufferDrainOutcome>,
    pub total_drained_frames: u64,
    pub total_memory_delta_bytes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchDiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchDiagnosticEntry {
    pub epoch: u64,
    pub phase: LiveSwitchPhase,
    pub severity: SwitchDiagnosticSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveSwitchError {
    InvalidSampleRate(u32),
    IdenticalSampleRate(u32),
    InvalidBudget(String),
    InvalidPhaseTransition {
        current: LiveSwitchPhase,
        required: LiveSwitchPhase,
    },
    StaleEpoch {
        current_epoch: u64,
        provided_epoch: u64,
    },
    ParticipantNotRegistered(BarrierParticipantKind),
    BarrierIncomplete {
        missing: BTreeSet<BarrierParticipantKind>,
    },
    BarrierQuiesceTimeout {
        cycles_elapsed: u32,
        limit: u32,
    },
    BufferDrainIncomplete {
        buffer_id: String,
        residual_frames: u32,
    },
    InvalidDspParameter {
        node_id: String,
        detail_zh: String,
    },
    NyquistViolation {
        node_id: String,
        requested_hz: u32,
        nyquist_hz: u32,
    },
    UnstableBiquadFilter {
        node_id: String,
    },
    DelayCapacityExceeded {
        node_id: String,
        required_frames: u32,
        max_capacity_frames: u32,
    },
    DuplicateIdentifier(String),
    InvalidBufferSpec {
        buffer_id: String,
        detail_zh: String,
    },
    LatencyBudgetExceeded {
        estimated_us: u64,
        budget_us: u64,
    },
}

impl fmt::Display for LiveSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率数值无效：{}赫兹，允许范围为{}至{}赫兹",
                    rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::IdenticalSampleRate(rate) => {
                write!(
                    f,
                    "目标采样率与当前采样率相同：{}赫兹，无需执行热切换",
                    rate
                )
            }
            Self::InvalidBudget(detail) => write!(f, "时序预算配置无效：{}", detail),
            Self::InvalidPhaseTransition { current, required } => write!(
                f,
                "热切换状态迁移非法：当前处于「{}」，要求处于「{}」",
                current.label_zh(),
                required.label_zh()
            ),
            Self::StaleEpoch {
                current_epoch,
                provided_epoch,
            } => write!(
                f,
                "时序屏障纪元过期：当前纪元为{}，收到过年纪元{}",
                current_epoch, provided_epoch
            ),
            Self::ParticipantNotRegistered(kind) => {
                write!(f, "时序屏障参与者未注册：{}", kind.label_zh())
            }
            Self::BarrierIncomplete { missing } => {
                let names: Vec<&'static str> = missing.iter().map(|item| item.label_zh()).collect();
                write!(f, "时序屏障尚未收敛，缺少确认方：{}", names.join("、"))
            }
            Self::BarrierQuiesceTimeout {
                cycles_elapsed,
                limit,
            } => write!(
                f,
                "时序屏障静默收敛超时：已等待{}个回调周期，上限为{}个周期",
                cycles_elapsed, limit
            ),
            Self::BufferDrainIncomplete {
                buffer_id,
                residual_frames,
            } => write!(
                f,
                "缓存排空未完成：缓存「{}」仍残留{}采样帧",
                buffer_id, residual_frames
            ),
            Self::InvalidDspParameter { node_id, detail_zh } => {
                write!(f, "数字信号处理节点「{}」参数非法：{}", node_id, detail_zh)
            }
            Self::NyquistViolation {
                node_id,
                requested_hz,
                nyquist_hz,
            } => write!(
                f,
                "数字信号处理节点「{}」目标频率{}赫兹超过安全奈奎斯特上限{}赫兹",
                node_id, requested_hz, nyquist_hz
            ),
            Self::UnstableBiquadFilter { node_id } => {
                write!(f, "双二阶滤波器节点「{}」重算系数未通过稳定性判据", node_id)
            }
            Self::DelayCapacityExceeded {
                node_id,
                required_frames,
                max_capacity_frames,
            } => write!(
                f,
                "延迟线节点「{}」新采样率下需要{}采样帧，超出最大容量{}采样帧",
                node_id, required_frames, max_capacity_frames
            ),
            Self::DuplicateIdentifier(id) => write!(f, "注册标识符重复：「{}」", id),
            Self::InvalidBufferSpec {
                buffer_id,
                detail_zh,
            } => write!(f, "缓存「{}」规格非法：{}", buffer_id, detail_zh),
            Self::LatencyBudgetExceeded {
                estimated_us,
                budget_us,
            } => write!(
                f,
                "预估热切换总耗时{}微秒超出预算上限{}微秒",
                estimated_us, budget_us
            ),
        }
    }
}

impl std::error::Error for LiveSwitchError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSwitchAuditReport {
    pub epoch: u64,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub final_phase: LiveSwitchPhase,
    pub barrier_participants_acked: usize,
    pub recalculated_nodes: usize,
    pub clamped_nodes: usize,
    pub bypassed_nodes: usize,
    pub drained_buffers: usize,
    pub total_drained_frames: u64,
    pub total_memory_delta_bytes: i64,
    pub estimated_switch_latency_us: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct LiveSwitchCoordinator {
    active_rate_hz: u32,
    pending_target_rate_hz: Option<u32>,
    phase: LiveSwitchPhase,
    epoch: u64,
    budget: BarrierBudget,
    quiesce_cycles_elapsed: u32,
    required_participants: BTreeSet<BarrierParticipantKind>,
    acked_participants: BTreeMap<BarrierParticipantKind, BarrierAckRecord>,
    dsp_nodes: BTreeMap<String, DspNodeRegistration>,
    active_bank: DspCoefficientBank,
    staged_bank: Option<DspCoefficientBank>,
    buffers: BTreeMap<String, AudioBufferRegistration>,
    last_drain_summary: Option<BufferDrainSummary>,
    active_fade_spec: Option<FadeRampSpec>,
    diagnostics: Vec<SwitchDiagnosticEntry>,
}

impl LiveSwitchCoordinator {
    pub fn new(initial_rate_hz: u32, budget: BarrierBudget) -> Result<Self, LiveSwitchError> {
        validate_sample_rate(initial_rate_hz)?;
        validate_budget(&budget)?;
        let mut required_participants = BTreeSet::new();
        required_participants.insert(BarrierParticipantKind::AudioCallbackThread);
        required_participants.insert(BarrierParticipantKind::DspWorkerPool);
        required_participants.insert(BarrierParticipantKind::DiskStreamReader);
        required_participants.insert(BarrierParticipantKind::MidiClockSync);
        required_participants.insert(BarrierParticipantKind::PluginHostBridge);

        Ok(Self {
            active_rate_hz: initial_rate_hz,
            pending_target_rate_hz: None,
            phase: LiveSwitchPhase::Idle,
            epoch: 0,
            budget,
            quiesce_cycles_elapsed: 0,
            required_participants,
            acked_participants: BTreeMap::new(),
            dsp_nodes: BTreeMap::new(),
            active_bank: DspCoefficientBank {
                sample_rate_hz: initial_rate_hz,
                epoch: 0,
                entries: BTreeMap::new(),
                clamped_nodes: BTreeSet::new(),
                bypassed_nodes: BTreeSet::new(),
            },
            staged_bank: None,
            buffers: BTreeMap::new(),
            last_drain_summary: None,
            active_fade_spec: None,
            diagnostics: Vec::new(),
        })
    }

    pub fn active_rate_hz(&self) -> u32 {
        self.active_rate_hz
    }

    pub fn pending_target_rate_hz(&self) -> Option<u32> {
        self.pending_target_rate_hz
    }

    pub fn phase(&self) -> LiveSwitchPhase {
        self.phase
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn active_bank(&self) -> &DspCoefficientBank {
        &self.active_bank
    }

    pub fn staged_bank(&self) -> Option<&DspCoefficientBank> {
        self.staged_bank.as_ref()
    }

    pub fn active_fade_spec(&self) -> Option<&FadeRampSpec> {
        self.active_fade_spec.as_ref()
    }

    pub fn last_drain_summary(&self) -> Option<&BufferDrainSummary> {
        self.last_drain_summary.as_ref()
    }

    pub fn diagnostics(&self) -> &[SwitchDiagnosticEntry] {
        &self.diagnostics
    }

    pub fn set_required_participants(
        &mut self,
        participants: BTreeSet<BarrierParticipantKind>,
    ) -> Result<(), LiveSwitchError> {
        if self.phase != LiveSwitchPhase::Idle && self.phase != LiveSwitchPhase::RolledBack {
            return Err(LiveSwitchError::InvalidPhaseTransition {
                current: self.phase,
                required: LiveSwitchPhase::Idle,
            });
        }
        if participants.is_empty() {
            return Err(LiveSwitchError::InvalidBudget(
                "时序屏障必须至少包含一个参与者".to_string(),
            ));
        }
        self.required_participants = participants;
        Ok(())
    }

    pub fn register_dsp_node(
        &mut self,
        registration: DspNodeRegistration,
    ) -> Result<(), LiveSwitchError> {
        if registration.node_id.trim().is_empty() {
            return Err(LiveSwitchError::InvalidDspParameter {
                node_id: registration.node_id,
                detail_zh: "节点标识符不能为空".to_string(),
            });
        }
        if self.dsp_nodes.contains_key(&registration.node_id) {
            return Err(LiveSwitchError::DuplicateIdentifier(registration.node_id));
        }
        let coeff = compute_node_coefficients(&registration, self.active_rate_hz)?;
        if let ComputedDspCoefficients::Biquad { clamped: true, .. } = coeff {
            self.active_bank
                .clamped_nodes
                .insert(registration.node_id.clone());
        }
        if let ComputedDspCoefficients::Bypassed { .. } = coeff {
            self.active_bank
                .bypassed_nodes
                .insert(registration.node_id.clone());
        }
        self.active_bank
            .entries
            .insert(registration.node_id.clone(), coeff);
        self.dsp_nodes
            .insert(registration.node_id.clone(), registration);
        Ok(())
    }

    pub fn register_buffer(
        &mut self,
        registration: AudioBufferRegistration,
    ) -> Result<(), LiveSwitchError> {
        if registration.buffer_id.trim().is_empty() {
            return Err(LiveSwitchError::InvalidBufferSpec {
                buffer_id: registration.buffer_id,
                detail_zh: "缓存标识符不能为空".to_string(),
            });
        }
        if registration.channels == 0 || registration.bytes_per_sample == 0 {
            return Err(LiveSwitchError::InvalidBufferSpec {
                buffer_id: registration.buffer_id,
                detail_zh: "声道数与单采样字节数必须大于零".to_string(),
            });
        }
        if registration.capacity_frames == 0 {
            return Err(LiveSwitchError::InvalidBufferSpec {
                buffer_id: registration.buffer_id,
                detail_zh: "缓存容量帧数必须大于零".to_string(),
            });
        }
        if registration.pending_frames > registration.capacity_frames {
            return Err(LiveSwitchError::InvalidBufferSpec {
                buffer_id: registration.buffer_id,
                detail_zh: "待排空帧数不能超过缓存总容量".to_string(),
            });
        }
        if self.buffers.contains_key(&registration.buffer_id) {
            return Err(LiveSwitchError::DuplicateIdentifier(registration.buffer_id));
        }
        self.buffers
            .insert(registration.buffer_id.clone(), registration);
        Ok(())
    }

    pub fn begin_switch(
        &mut self,
        target_rate_hz: u32,
        fade_curve: FadeCurveKind,
        zero_crossing_aligned: bool,
    ) -> Result<u64, LiveSwitchError> {
        if self.phase != LiveSwitchPhase::Idle && self.phase != LiveSwitchPhase::RolledBack {
            return Err(LiveSwitchError::InvalidPhaseTransition {
                current: self.phase,
                required: LiveSwitchPhase::Idle,
            });
        }
        validate_sample_rate(target_rate_hz)?;
        if target_rate_hz == self.active_rate_hz {
            return Err(LiveSwitchError::IdenticalSampleRate(target_rate_hz));
        }
        let fade_spec = FadeRampSpec::compute(
            self.active_rate_hz,
            target_rate_hz,
            &self.budget,
            fade_curve,
            zero_crossing_aligned,
        )?;
        let estimated_us = estimate_switch_latency_us(
            self.active_rate_hz,
            target_rate_hz,
            &fade_spec,
            self.dsp_nodes.len(),
            self.buffers.len(),
        );
        if estimated_us > self.budget.max_total_latency_us {
            return Err(LiveSwitchError::LatencyBudgetExceeded {
                estimated_us,
                budget_us: self.budget.max_total_latency_us,
            });
        }

        self.epoch = self.epoch.saturating_add(1);
        self.pending_target_rate_hz = Some(target_rate_hz);
        self.phase = LiveSwitchPhase::FadeOutPending;
        self.quiesce_cycles_elapsed = 0;
        self.acked_participants.clear();
        self.staged_bank = None;
        self.last_drain_summary = None;
        self.active_fade_spec = Some(fade_spec);
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!(
                "启动采样率热切换：由{}赫兹切换至{}赫兹，纪元编号{}",
                self.active_rate_hz, target_rate_hz, self.epoch
            ),
        );
        Ok(self.epoch)
    }

    pub fn complete_fade_out(&mut self, epoch: u64) -> Result<(), LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::FadeOutPending)?;
        self.phase = LiveSwitchPhase::BarrierQuiescing;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            "淡出静音已完成，进入时序屏障静默收敛阶段".to_string(),
        );
        Ok(())
    }

    pub fn acknowledge_barrier(&mut self, record: BarrierAckRecord) -> Result<(), LiveSwitchError> {
        self.verify_epoch(record.epoch)?;
        self.require_phase(LiveSwitchPhase::BarrierQuiescing)?;
        if !self.required_participants.contains(&record.participant) {
            return Err(LiveSwitchError::ParticipantNotRegistered(
                record.participant,
            ));
        }
        let participant = record.participant;
        self.acked_participants.insert(participant, record);
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!("收到屏障确认：{}", participant.label_zh()),
        );
        Ok(())
    }

    pub fn tick_quiesce_cycle(&mut self, epoch: u64) -> Result<(), LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::BarrierQuiescing)?;
        self.quiesce_cycles_elapsed = self.quiesce_cycles_elapsed.saturating_add(1);
        if self.quiesce_cycles_elapsed > self.budget.max_quiesce_cycles {
            let err = LiveSwitchError::BarrierQuiesceTimeout {
                cycles_elapsed: self.quiesce_cycles_elapsed,
                limit: self.budget.max_quiesce_cycles,
            };
            self.record_diagnostic(SwitchDiagnosticSeverity::Error, err.to_string());
            return Err(err);
        }
        Ok(())
    }

    pub fn is_barrier_sealed(&self) -> bool {
        self.required_participants
            .iter()
            .all(|participant| self.acked_participants.contains_key(participant))
    }

    pub fn advance_to_drain(&mut self, epoch: u64) -> Result<(), LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::BarrierQuiescing)?;
        let missing: BTreeSet<BarrierParticipantKind> = self
            .required_participants
            .iter()
            .copied()
            .filter(|participant| !self.acked_participants.contains_key(participant))
            .collect();
        if !missing.is_empty() {
            return Err(LiveSwitchError::BarrierIncomplete { missing });
        }
        self.phase = LiveSwitchPhase::DrainingBuffers;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            "全部时序屏障参与方已确认静默，进入缓存排空阶段".to_string(),
        );
        Ok(())
    }

    pub fn execute_buffer_drain(
        &mut self,
        epoch: u64,
        max_drain_frames_per_buffer: Option<u32>,
    ) -> Result<BufferDrainSummary, LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::DrainingBuffers)?;
        let target_rate_hz = match self.pending_target_rate_hz {
            Some(rate) => rate,
            None => {
                return Err(LiveSwitchError::InvalidPhaseTransition {
                    current: self.phase,
                    required: LiveSwitchPhase::DrainingBuffers,
                });
            }
        };

        let mut outcomes = BTreeMap::new();
        let mut total_drained_frames: u64 = 0;
        let mut total_memory_delta_bytes: i64 = 0;

        for (buffer_id, buffer) in &mut self.buffers {
            let drain_limit = match max_drain_frames_per_buffer {
                Some(limit) => limit,
                None => buffer.pending_frames,
            };
            let drained = match buffer.drain_policy {
                BufferDrainPolicy::ZeroFill | BufferDrainPolicy::ReallocateAndZero => {
                    buffer.pending_frames
                }
                BufferDrainPolicy::DrainToEmpty | BufferDrainPolicy::ResampleCarryover => {
                    buffer.pending_frames.min(drain_limit)
                }
            };
            let residual = buffer.pending_frames.saturating_sub(drained);
            if residual > 0 {
                let err = LiveSwitchError::BufferDrainIncomplete {
                    buffer_id: buffer_id.clone(),
                    residual_frames: residual,
                };
                self.record_diagnostic(SwitchDiagnosticSeverity::Error, err.to_string());
                return Err(err);
            }

            let new_capacity_frames = match buffer.drain_policy {
                BufferDrainPolicy::ReallocateAndZero | BufferDrainPolicy::ResampleCarryover => {
                    scale_frames_ceil(buffer.capacity_frames, self.active_rate_hz, target_rate_hz)
                }
                BufferDrainPolicy::ZeroFill | BufferDrainPolicy::DrainToEmpty => {
                    buffer.capacity_frames
                }
            };
            let old_bytes = i64::from(buffer.capacity_frames)
                * i64::from(buffer.channels)
                * i64::from(buffer.bytes_per_sample);
            let new_bytes = i64::from(new_capacity_frames)
                * i64::from(buffer.channels)
                * i64::from(buffer.bytes_per_sample);
            let delta_bytes = new_bytes - old_bytes;

            buffer.pending_frames = 0;
            buffer.capacity_frames = new_capacity_frames;
            total_drained_frames = total_drained_frames.saturating_add(u64::from(drained));
            total_memory_delta_bytes = total_memory_delta_bytes.saturating_add(delta_bytes);

            outcomes.insert(
                buffer_id.clone(),
                BufferDrainOutcome {
                    buffer_id: buffer_id.clone(),
                    policy: buffer.drain_policy,
                    drained_frames: drained,
                    new_capacity_frames,
                    memory_delta_bytes: delta_bytes,
                    dc_offset_cleared: buffer.requires_dc_clear,
                    residual_frames: 0,
                },
            );
        }

        let summary = BufferDrainSummary {
            epoch,
            source_rate_hz: self.active_rate_hz,
            target_rate_hz,
            outcomes,
            total_drained_frames,
            total_memory_delta_bytes,
        };
        self.last_drain_summary = Some(summary.clone());
        self.phase = LiveSwitchPhase::RecalculatingDsp;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!(
                "缓存排空完成：共排空{}采样帧，内存净变化{}字节",
                total_drained_frames, total_memory_delta_bytes
            ),
        );
        Ok(summary)
    }

    pub fn recalculate_dsp_coefficients(
        &mut self,
        epoch: u64,
    ) -> Result<DspCoefficientBank, LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::RecalculatingDsp)?;
        let target_rate_hz = match self.pending_target_rate_hz {
            Some(rate) => rate,
            None => {
                return Err(LiveSwitchError::InvalidPhaseTransition {
                    current: self.phase,
                    required: LiveSwitchPhase::RecalculatingDsp,
                });
            }
        };

        let mut entries = BTreeMap::new();
        let mut clamped_nodes = BTreeSet::new();
        let mut bypassed_nodes = BTreeSet::new();
        let mut warnings = Vec::new();

        for (node_id, node) in &self.dsp_nodes {
            let computed = compute_node_coefficients(node, target_rate_hz)?;
            match &computed {
                ComputedDspCoefficients::Biquad {
                    clamped: true,
                    effective_freq_hz,
                    ..
                } => {
                    clamped_nodes.insert(node_id.clone());
                    warnings.push(format!(
                        "节点「{}」频率已钳位至安全奈奎斯特频率{}赫兹",
                        node_id,
                        effective_freq_hz.round() as u32
                    ));
                }
                ComputedDspCoefficients::Bypassed { reason_zh } => {
                    bypassed_nodes.insert(node_id.clone());
                    warnings.push(format!("节点「{}」已旁路：{}", node_id, reason_zh));
                }
                _ => {}
            }
            entries.insert(node_id.clone(), computed);
        }

        for warning in warnings {
            self.record_diagnostic(SwitchDiagnosticSeverity::Warning, warning);
        }

        let bank = DspCoefficientBank {
            sample_rate_hz: target_rate_hz,
            epoch,
            entries,
            clamped_nodes,
            bypassed_nodes,
        };
        self.staged_bank = Some(bank.clone());
        self.phase = LiveSwitchPhase::CommitPending;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!(
                "数字信号处理系数重算完成：共生成{}组新系数，等待原子提交",
                bank.entries.len()
            ),
        );
        Ok(bank)
    }

    pub fn commit_switch(&mut self, epoch: u64) -> Result<(), LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::CommitPending)?;
        let target_rate_hz = match self.pending_target_rate_hz {
            Some(rate) => rate,
            None => {
                return Err(LiveSwitchError::InvalidPhaseTransition {
                    current: self.phase,
                    required: LiveSwitchPhase::CommitPending,
                });
            }
        };
        let staged = match self.staged_bank.take() {
            Some(bank) => bank,
            None => {
                return Err(LiveSwitchError::InvalidPhaseTransition {
                    current: self.phase,
                    required: LiveSwitchPhase::CommitPending,
                });
            }
        };
        self.active_rate_hz = target_rate_hz;
        self.active_bank = staged;
        self.phase = LiveSwitchPhase::FadeInPending;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!(
                "原子提交成功：引擎已切换至{}赫兹，进入淡入恢复阶段",
                target_rate_hz
            ),
        );
        Ok(())
    }

    pub fn complete_fade_in(
        &mut self,
        epoch: u64,
    ) -> Result<LiveSwitchAuditReport, LiveSwitchError> {
        self.verify_epoch(epoch)?;
        self.require_phase(LiveSwitchPhase::FadeInPending)?;
        let drain_summary = self.last_drain_summary.clone();
        let source_rate_hz = drain_summary
            .as_ref()
            .map_or(self.active_rate_hz, |summary| summary.source_rate_hz);
        let target_rate_hz = self.active_rate_hz;
        let fade_spec = self.active_fade_spec.clone();
        let estimated_switch_latency_us = match fade_spec {
            Some(ref spec) => estimate_switch_latency_us(
                source_rate_hz,
                target_rate_hz,
                spec,
                self.dsp_nodes.len(),
                self.buffers.len(),
            ),
            None => 0,
        };

        self.phase = LiveSwitchPhase::Idle;
        self.pending_target_rate_hz = None;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Info,
            format!(
                "淡入恢复完成：采样率热切换至{}赫兹已稳定运行",
                target_rate_hz
            ),
        );

        let drained_buffers = drain_summary
            .as_ref()
            .map_or(0, |summary| summary.outcomes.len());
        let total_drained_frames = drain_summary
            .as_ref()
            .map_or(0, |summary| summary.total_drained_frames);
        let total_memory_delta_bytes = drain_summary
            .as_ref()
            .map_or(0, |summary| summary.total_memory_delta_bytes);

        let summary_zh = format!(
            "热切换已完成：{}赫兹至{}赫兹，纪元{}，重算节点{}个，排空缓存{}个",
            source_rate_hz,
            target_rate_hz,
            epoch,
            self.active_bank.entries.len(),
            drained_buffers
        );

        Ok(LiveSwitchAuditReport {
            epoch,
            source_rate_hz,
            target_rate_hz,
            final_phase: self.phase,
            barrier_participants_acked: self.acked_participants.len(),
            recalculated_nodes: self.active_bank.entries.len(),
            clamped_nodes: self.active_bank.clamped_nodes.len(),
            bypassed_nodes: self.active_bank.bypassed_nodes.len(),
            drained_buffers,
            total_drained_frames,
            total_memory_delta_bytes,
            estimated_switch_latency_us,
            summary_zh,
        })
    }

    pub fn rollback_switch(&mut self, epoch: u64, reason_zh: &str) -> Result<(), LiveSwitchError> {
        self.verify_epoch(epoch)?;
        if self.phase == LiveSwitchPhase::Idle {
            return Err(LiveSwitchError::InvalidPhaseTransition {
                current: self.phase,
                required: LiveSwitchPhase::BarrierQuiescing,
            });
        }
        self.pending_target_rate_hz = None;
        self.staged_bank = None;
        self.acked_participants.clear();
        self.quiesce_cycles_elapsed = 0;
        self.phase = LiveSwitchPhase::RolledBack;
        self.record_diagnostic(
            SwitchDiagnosticSeverity::Warning,
            format!(
                "采样率热切换已回滚，维持原采样率{}赫兹，原因：{}",
                self.active_rate_hz, reason_zh
            ),
        );
        Ok(())
    }

    fn verify_epoch(&self, provided_epoch: u64) -> Result<(), LiveSwitchError> {
        if provided_epoch != self.epoch {
            return Err(LiveSwitchError::StaleEpoch {
                current_epoch: self.epoch,
                provided_epoch,
            });
        }
        Ok(())
    }

    fn require_phase(&self, required: LiveSwitchPhase) -> Result<(), LiveSwitchError> {
        if self.phase != required {
            return Err(LiveSwitchError::InvalidPhaseTransition {
                current: self.phase,
                required,
            });
        }
        Ok(())
    }

    fn record_diagnostic(&mut self, severity: SwitchDiagnosticSeverity, message_zh: String) {
        self.diagnostics.push(SwitchDiagnosticEntry {
            epoch: self.epoch,
            phase: self.phase,
            severity,
            message_zh,
        });
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), LiveSwitchError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(LiveSwitchError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_budget(budget: &BarrierBudget) -> Result<(), LiveSwitchError> {
    if budget.max_fade_out_ms == 0 || budget.max_fade_in_ms == 0 {
        return Err(LiveSwitchError::InvalidBudget(
            "淡出与淡入时长预算必须大于零毫秒".to_string(),
        ));
    }
    if budget.max_quiesce_cycles == 0 {
        return Err(LiveSwitchError::InvalidBudget(
            "静默收敛周期上限必须大于零".to_string(),
        ));
    }
    if budget.max_total_latency_us == 0 {
        return Err(LiveSwitchError::InvalidBudget(
            "总耗时预算必须大于零微秒".to_string(),
        ));
    }
    Ok(())
}

fn ms_to_frames_ceil(duration_ms: u32, sample_rate_hz: u32) -> u32 {
    let numerator = u64::from(duration_ms)
        .saturating_mul(u64::from(sample_rate_hz))
        .saturating_add(999);
    let frames = numerator / 1_000;
    frames.min(u64::from(u32::MAX)) as u32
}

fn scale_frames_ceil(frames: u32, source_rate_hz: u32, target_rate_hz: u32) -> u32 {
    let numerator = u64::from(frames)
        .saturating_mul(u64::from(target_rate_hz))
        .saturating_add(u64::from(source_rate_hz).saturating_sub(1));
    let scaled = numerator / u64::from(source_rate_hz);
    scaled.max(1).min(u64::from(u32::MAX)) as u32
}

fn estimate_switch_latency_us(
    source_rate_hz: u32,
    target_rate_hz: u32,
    fade_spec: &FadeRampSpec,
    dsp_node_count: usize,
    buffer_count: usize,
) -> u64 {
    let fade_out_us =
        u64::from(fade_spec.fade_out_frames).saturating_mul(1_000_000) / u64::from(source_rate_hz);
    let fade_in_us =
        u64::from(fade_spec.fade_in_frames).saturating_mul(1_000_000) / u64::from(target_rate_hz);
    let dsp_overhead_us = (dsp_node_count as u64).saturating_mul(15);
    let drain_overhead_us = (buffer_count as u64).saturating_mul(25);
    fade_out_us
        .saturating_add(fade_in_us)
        .saturating_add(dsp_overhead_us)
        .saturating_add(drain_overhead_us)
}

fn resolve_nyquist_frequency(
    node_id: &str,
    requested_hz: f64,
    sample_rate_hz: u32,
    policy: NyquistClampPolicy,
) -> Result<Option<(f64, bool)>, LiveSwitchError> {
    if !requested_hz.is_finite() || requested_hz <= 0.0 {
        return Err(LiveSwitchError::InvalidDspParameter {
            node_id: node_id.to_string(),
            detail_zh: "频率参数必须为有限正数".to_string(),
        });
    }
    let safe_limit_hz = f64::from(sample_rate_hz) * SAFE_NYQUIST_RATIO;
    if requested_hz <= safe_limit_hz {
        return Ok(Some((requested_hz, false)));
    }
    match policy {
        NyquistClampPolicy::RejectSwitch => Err(LiveSwitchError::NyquistViolation {
            node_id: node_id.to_string(),
            requested_hz: requested_hz.round() as u32,
            nyquist_hz: safe_limit_hz.floor() as u32,
        }),
        NyquistClampPolicy::ClampToSafeRatio => Ok(Some((safe_limit_hz, true))),
        NyquistClampPolicy::BypassNode => Ok(None),
    }
}

fn verify_biquad_stability(
    node_id: &str,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
) -> Result<(), LiveSwitchError> {
    let all_finite =
        b0.is_finite() && b1.is_finite() && b2.is_finite() && a1.is_finite() && a2.is_finite();
    if !all_finite {
        return Err(LiveSwitchError::UnstableBiquadFilter {
            node_id: node_id.to_string(),
        });
    }
    let stable = a2.abs() < 1.0 - STABILITY_EPSILON
        && (1.0 + a1 + a2) > STABILITY_EPSILON
        && (1.0 - a1 + a2) > STABILITY_EPSILON;
    if !stable {
        return Err(LiveSwitchError::UnstableBiquadFilter {
            node_id: node_id.to_string(),
        });
    }
    Ok(())
}

pub fn compute_node_coefficients(
    registration: &DspNodeRegistration,
    sample_rate_hz: u32,
) -> Result<ComputedDspCoefficients, LiveSwitchError> {
    validate_sample_rate(sample_rate_hz)?;
    let fs = f64::from(sample_rate_hz);
    match registration.spec {
        DspNodeSpec::BiquadLowPass {
            cutoff_hz,
            q_factor,
        } => {
            if !q_factor.is_finite() || q_factor <= 0.0 {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "品质因数必须为有限正数".to_string(),
                });
            }
            let resolved = match resolve_nyquist_frequency(
                &registration.node_id,
                cutoff_hz,
                sample_rate_hz,
                registration.nyquist_policy,
            )? {
                Some(pair) => pair,
                None => {
                    return Ok(ComputedDspCoefficients::Bypassed {
                        reason_zh: "低通截止频率超过安全奈奎斯特上限".to_string(),
                    });
                }
            };
            let (freq_hz, clamped) = resolved;
            let omega = 2.0 * PI * freq_hz / fs;
            let cos_w = omega.cos();
            let alpha = omega.sin() / (2.0 * q_factor);
            let a0 = 1.0 + alpha;
            let b0 = ((1.0 - cos_w) * 0.5) / a0;
            let b1 = (1.0 - cos_w) / a0;
            let b2 = ((1.0 - cos_w) * 0.5) / a0;
            let a1 = (-2.0 * cos_w) / a0;
            let a2 = (1.0 - alpha) / a0;
            verify_biquad_stability(&registration.node_id, b0, b1, b2, a1, a2)?;
            Ok(ComputedDspCoefficients::Biquad {
                b0,
                b1,
                b2,
                a1,
                a2,
                effective_freq_hz: freq_hz,
                clamped,
            })
        }
        DspNodeSpec::BiquadHighPass {
            cutoff_hz,
            q_factor,
        } => {
            if !q_factor.is_finite() || q_factor <= 0.0 {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "品质因数必须为有限正数".to_string(),
                });
            }
            let resolved = match resolve_nyquist_frequency(
                &registration.node_id,
                cutoff_hz,
                sample_rate_hz,
                registration.nyquist_policy,
            )? {
                Some(pair) => pair,
                None => {
                    return Ok(ComputedDspCoefficients::Bypassed {
                        reason_zh: "高通截止频率超过安全奈奎斯特上限".to_string(),
                    });
                }
            };
            let (freq_hz, clamped) = resolved;
            let omega = 2.0 * PI * freq_hz / fs;
            let cos_w = omega.cos();
            let alpha = omega.sin() / (2.0 * q_factor);
            let a0 = 1.0 + alpha;
            let b0 = ((1.0 + cos_w) * 0.5) / a0;
            let b1 = -(1.0 + cos_w) / a0;
            let b2 = ((1.0 + cos_w) * 0.5) / a0;
            let a1 = (-2.0 * cos_w) / a0;
            let a2 = (1.0 - alpha) / a0;
            verify_biquad_stability(&registration.node_id, b0, b1, b2, a1, a2)?;
            Ok(ComputedDspCoefficients::Biquad {
                b0,
                b1,
                b2,
                a1,
                a2,
                effective_freq_hz: freq_hz,
                clamped,
            })
        }
        DspNodeSpec::BiquadPeakingEq {
            center_hz,
            q_factor,
            gain_db,
        } => {
            if !q_factor.is_finite() || q_factor <= 0.0 || !gain_db.is_finite() {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "峰值均衡器的品质因数或增益分贝非法".to_string(),
                });
            }
            let resolved = match resolve_nyquist_frequency(
                &registration.node_id,
                center_hz,
                sample_rate_hz,
                registration.nyquist_policy,
            )? {
                Some(pair) => pair,
                None => {
                    return Ok(ComputedDspCoefficients::Bypassed {
                        reason_zh: "峰值均衡中心频率超过安全奈奎斯特上限".to_string(),
                    });
                }
            };
            let (freq_hz, clamped) = resolved;
            let amp = 10.0_f64.powf(gain_db / 40.0);
            let omega = 2.0 * PI * freq_hz / fs;
            let cos_w = omega.cos();
            let alpha = omega.sin() / (2.0 * q_factor);
            let a0 = 1.0 + alpha / amp;
            let b0 = (1.0 + alpha * amp) / a0;
            let b1 = (-2.0 * cos_w) / a0;
            let b2 = (1.0 - alpha * amp) / a0;
            let a1 = (-2.0 * cos_w) / a0;
            let a2 = (1.0 - alpha / amp) / a0;
            verify_biquad_stability(&registration.node_id, b0, b1, b2, a1, a2)?;
            Ok(ComputedDspCoefficients::Biquad {
                b0,
                b1,
                b2,
                a1,
                a2,
                effective_freq_hz: freq_hz,
                clamped,
            })
        }
        DspNodeSpec::OnePoleSmoother { time_constant_ms } => {
            if !time_constant_ms.is_finite() || time_constant_ms <= 0.0 {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "一阶平滑时间常数必须为有限正数".to_string(),
                });
            }
            let tau_samples = (time_constant_ms * 0.001) * fs;
            let alpha = 1.0 - (-1.0 / tau_samples).exp();
            Ok(ComputedDspCoefficients::OnePole { alpha })
        }
        DspNodeSpec::DelayLine {
            delay_ms,
            max_capacity_frames,
        } => {
            if !delay_ms.is_finite() || delay_ms < 0.0 || max_capacity_frames == 0 {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "延迟时长或最大容量帧数非法".to_string(),
                });
            }
            let exact_frames = (delay_ms * 0.001) * fs;
            let whole_frames = exact_frames.floor() as u32;
            let fractional_offset = exact_frames - f64::from(whole_frames);
            let required_frames = exact_frames.ceil() as u32;
            if required_frames > max_capacity_frames {
                return Err(LiveSwitchError::DelayCapacityExceeded {
                    node_id: registration.node_id.clone(),
                    required_frames,
                    max_capacity_frames,
                });
            }
            Ok(ComputedDspCoefficients::Delay {
                delay_frames: whole_frames,
                fractional_offset,
            })
        }
        DspNodeSpec::DynamicsEnvelope {
            attack_ms,
            release_ms,
        } => {
            if !attack_ms.is_finite()
                || attack_ms <= 0.0
                || !release_ms.is_finite()
                || release_ms <= 0.0
            {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "动态包络起音与释音时长必须为有限正数".to_string(),
                });
            }
            let attack_coeff = (-1.0 / ((attack_ms * 0.001) * fs)).exp();
            let release_coeff = (-1.0 / ((release_ms * 0.001) * fs)).exp();
            Ok(ComputedDspCoefficients::Dynamics {
                attack_coeff,
                release_coeff,
            })
        }
        DspNodeSpec::ResamplerBridge {
            source_stream_rate_hz,
            sinc_taps,
        } => {
            validate_sample_rate(source_stream_rate_hz)?;
            if sinc_taps == 0 || !sinc_taps.is_multiple_of(2) {
                return Err(LiveSwitchError::InvalidDspParameter {
                    node_id: registration.node_id.clone(),
                    detail_zh: "重采样滤波器抽头数必须为正偶数".to_string(),
                });
            }
            let ratio = f64::from(source_stream_rate_hz) / fs;
            let phase_step = ratio;
            Ok(ComputedDspCoefficients::Resampler {
                ratio,
                phase_step,
                sinc_taps,
            })
        }
    }
}

#[cfg(test)]
mod tests;
