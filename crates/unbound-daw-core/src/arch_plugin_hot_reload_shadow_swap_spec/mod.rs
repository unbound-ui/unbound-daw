use core::f64::consts::{FRAC_PI_2, PI};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MIN_CROSSFADE_FRAMES: usize = 16;
const MAX_CROSSFADE_FRAMES: usize = 65_536;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: usize = 64;
const PREWARM_PEAK_CEILING: f64 = 4.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstanceRevision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioBlockIndex(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerSineCosine,
    HannWindow,
}

impl CrossfadeCurve {
    pub fn gains(self, progress: f64) -> (f64, f64) {
        let clamped = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => (1.0 - clamped, clamped),
            Self::EqualPowerSineCosine => {
                let angle = clamped * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::HannWindow => {
                let weight = 0.5 * (1.0 - (PI * clamped).cos());
                (1.0 - weight, weight)
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡变",
            Self::EqualPowerSineCosine => "等功率正弦余弦淡变",
            Self::HannWindow => "汉宁窗平滑淡变",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginAudioFormat {
    pub sample_rate_hz: u32,
    pub block_size_frames: usize,
    pub input_channels: usize,
    pub output_channels: usize,
    pub latency_samples: u32,
}

impl PluginAudioFormat {
    pub fn validate(&self) -> Result<(), HotReloadSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(HotReloadSpecError::InvalidAudioFormat(format!(
                "采样率 {} 赫兹超出允许范围（{} 至 {} 赫兹）",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if self.block_size_frames == 0 || self.block_size_frames > MAX_CROSSFADE_FRAMES {
            return Err(HotReloadSpecError::InvalidAudioFormat(format!(
                "音频块帧数 {} 无效，必须在 1 至 {} 之间",
                self.block_size_frames, MAX_CROSSFADE_FRAMES
            )));
        }
        if self.input_channels == 0
            || self.output_channels == 0
            || self.input_channels > MAX_CHANNELS
            || self.output_channels > MAX_CHANNELS
        {
            return Err(HotReloadSpecError::InvalidAudioFormat(format!(
                "通道配置（输入 {}，输出 {}）无效，允许范围为 1 至 {}",
                self.input_channels, self.output_channels, MAX_CHANNELS
            )));
        }
        Ok(())
    }

    pub fn output_sample_count(&self) -> usize {
        self.block_size_frames * self.output_channels
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShadowPrewarmPolicy {
    pub min_prewarm_blocks: u32,
    pub max_prewarm_blocks: u32,
    pub crossfade_frames: usize,
    pub crossfade_curve: CrossfadeCurve,
    pub max_step_discontinuity: f64,
    pub max_dc_offset_delta: f64,
    pub allow_latency_delta_samples: u32,
    pub retire_drain_blocks: u64,
    pub require_state_checksum_match: bool,
    pub require_zero_alloc_audio_thread: bool,
}

impl Default for ShadowPrewarmPolicy {
    fn default() -> Self {
        Self {
            min_prewarm_blocks: 3,
            max_prewarm_blocks: 16,
            crossfade_frames: 128,
            crossfade_curve: CrossfadeCurve::HannWindow,
            max_step_discontinuity: 0.08,
            max_dc_offset_delta: 0.02,
            allow_latency_delta_samples: 0,
            retire_drain_blocks: 4,
            require_state_checksum_match: true,
            require_zero_alloc_audio_thread: true,
        }
    }
}

impl ShadowPrewarmPolicy {
    pub fn validate(&self) -> Result<(), HotReloadSpecError> {
        if self.min_prewarm_blocks == 0 {
            return Err(HotReloadSpecError::InvalidPolicy(
                "最小预热音频块数必须大于 0".to_string(),
            ));
        }
        if self.max_prewarm_blocks < self.min_prewarm_blocks {
            return Err(HotReloadSpecError::InvalidPolicy(format!(
                "最大预热音频块数 {} 不能小于最小预热音频块数 {}",
                self.max_prewarm_blocks, self.min_prewarm_blocks
            )));
        }
        if self.crossfade_frames < MIN_CROSSFADE_FRAMES
            || self.crossfade_frames > MAX_CROSSFADE_FRAMES
        {
            return Err(HotReloadSpecError::InvalidPolicy(format!(
                "跨块淡变帧数 {} 超出允许范围（{} 至 {} 帧）",
                self.crossfade_frames, MIN_CROSSFADE_FRAMES, MAX_CROSSFADE_FRAMES
            )));
        }
        if !self.max_step_discontinuity.is_finite() || self.max_step_discontinuity <= 0.0 {
            return Err(HotReloadSpecError::InvalidPolicy(
                "最大相邻采样跃变阈值必须为正有限数".to_string(),
            ));
        }
        if !self.max_dc_offset_delta.is_finite() || self.max_dc_offset_delta < 0.0 {
            return Err(HotReloadSpecError::InvalidPolicy(
                "最大直流偏置漂移阈值必须为非负有限数".to_string(),
            ));
        }
        if self.retire_drain_blocks == 0 {
            return Err(HotReloadSpecError::InvalidPolicy(
                "旧实例延迟回收等待块数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSnapshot {
    pub revision: InstanceRevision,
    pub state_checksum: u64,
    pub normalized_params: BTreeMap<String, f64>,
}

impl ParameterSnapshot {
    pub fn from_params(
        revision: InstanceRevision,
        normalized_params: BTreeMap<String, f64>,
    ) -> Result<Self, HotReloadSpecError> {
        let checksum = Self::compute_checksum(&normalized_params)?;
        Ok(Self {
            revision,
            state_checksum: checksum,
            normalized_params,
        })
    }

    pub fn validate(&self) -> Result<(), HotReloadSpecError> {
        let computed = Self::compute_checksum(&self.normalized_params)?;
        if computed != self.state_checksum {
            return Err(HotReloadSpecError::InvalidParameterSnapshot(format!(
                "参数快照校验和不匹配：记录值 {}，实际计算值 {}",
                self.state_checksum, computed
            )));
        }
        Ok(())
    }

    pub fn compute_checksum(params: &BTreeMap<String, f64>) -> Result<u64, HotReloadSpecError> {
        let mut hash = FNV_OFFSET_BASIS;
        for (name, value) in params {
            if name.trim().is_empty() {
                return Err(HotReloadSpecError::InvalidParameterSnapshot(
                    "参数名称不能为空".to_string(),
                ));
            }
            if !value.is_finite() || *value < 0.0 || *value > 1.0 {
                return Err(HotReloadSpecError::InvalidParameterSnapshot(format!(
                    "参数「{}」的归一化数值 {} 超出 [0.0, 1.0] 有效范围",
                    name, value
                )));
            }
            for byte in name.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
            let canonical_bits = if *value == 0.0 {
                0.0_f64.to_bits()
            } else {
                value.to_bits()
            };
            for byte in canonical_bits.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(FNV_PRIME);
            }
        }
        Ok(hash)
    }

    pub fn diff_keys(&self, other: &Self) -> BTreeSet<String> {
        let mut changed = BTreeSet::new();
        for (key, value) in &self.normalized_params {
            match other.normalized_params.get(key) {
                Some(other_val) if (*value - *other_val).abs() <= 1e-12 => {}
                _ => {
                    changed.insert(key.clone());
                }
            }
        }
        for key in other.normalized_params.keys() {
            if !self.normalized_params.contains_key(key) {
                changed.insert(key.clone());
            }
        }
        changed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotReloadPhase {
    Idle,
    StagingCandidate,
    HydratingState,
    PrewarmingShadow,
    ArmedForBoundary,
    Crossfading,
    Committed,
    RolledBack,
}

impl HotReloadPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲运行中",
            Self::StagingCandidate => "候选版本校验中",
            Self::HydratingState => "参数状态同步中",
            Self::PrewarmingShadow => "影子实例预热中",
            Self::ArmedForBoundary => "已武装等待块边界切换",
            Self::Crossfading => "跨块零爆音平滑切换中",
            Self::Committed => "热切换已提交完成",
            Self::RolledBack => "异常已安全回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShadowWarmupProgress {
    pub completed_blocks: u32,
    pub last_rms_delta: f64,
    pub peak_abs: f64,
    pub non_finite_detected: bool,
    pub converged: bool,
}

impl ShadowWarmupProgress {
    pub fn new() -> Self {
        Self {
            completed_blocks: 0,
            last_rms_delta: f64::INFINITY,
            peak_abs: 0.0,
            non_finite_detected: false,
            converged: false,
        }
    }
}

impl Default for ShadowWarmupProgress {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShadowCandidate {
    pub revision: InstanceRevision,
    pub format: PluginAudioFormat,
    pub snapshot: ParameterSnapshot,
    pub warmup: ShadowWarmupProgress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioThreadSwapGate {
    pub swap_start_block: AudioBlockIndex,
    pub total_fade_frames: usize,
    pub processed_fade_frames: usize,
    pub curve: CrossfadeCurve,
}

impl AudioThreadSwapGate {
    pub fn new(
        swap_start_block: AudioBlockIndex,
        total_fade_frames: usize,
        curve: CrossfadeCurve,
    ) -> Self {
        Self {
            swap_start_block,
            total_fade_frames,
            processed_fade_frames: 0,
            curve,
        }
    }

    pub fn remaining_fade_frames(&self) -> usize {
        self.total_fade_frames
            .saturating_sub(self.processed_fade_frames)
    }

    pub fn is_complete(&self) -> bool {
        self.processed_fade_frames >= self.total_fade_frames
    }

    pub fn mix_block(
        &mut self,
        block_frames: usize,
        channels: usize,
        old_block: &[f64],
        new_block: &[f64],
        out_block: &mut [f64],
    ) -> Result<usize, HotReloadSpecError> {
        let required_samples = block_frames * channels;
        if old_block.len() != required_samples
            || new_block.len() != required_samples
            || out_block.len() != required_samples
        {
            return Err(HotReloadSpecError::BufferLengthMismatch {
                required_samples,
                old_len: old_block.len(),
                new_len: new_block.len(),
                out_len: out_block.len(),
            });
        }
        let mut faded_in_block = 0usize;
        let denom = (self.total_fade_frames + 1) as f64;
        for frame_idx in 0..block_frames {
            let base = frame_idx * channels;
            if self.processed_fade_frames < self.total_fade_frames {
                let progress = (self.processed_fade_frames + 1) as f64 / denom;
                let (old_gain, new_gain) = self.curve.gains(progress);
                for ch in 0..channels {
                    let idx = base + ch;
                    out_block[idx] = old_block[idx] * old_gain + new_block[idx] * new_gain;
                }
                self.processed_fade_frames += 1;
                faded_in_block += 1;
            } else {
                for ch in 0..channels {
                    let idx = base + ch;
                    out_block[idx] = new_block[idx];
                }
            }
        }
        Ok(faded_in_block)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetiredInstanceTicket {
    pub slot_id: PluginSlotId,
    pub revision: InstanceRevision,
    pub retired_at_block: AudioBlockIndex,
    pub safe_to_reclaim_at_block: AudioBlockIndex,
    pub reclaimed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockSwapOutcome {
    pub block_index: AudioBlockIndex,
    pub phase_after: HotReloadPhase,
    pub faded_frames_this_block: usize,
    pub remaining_fade_frames: usize,
    pub committed_revision: Option<InstanceRevision>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickFreeAuditReport {
    pub max_sample_step: f64,
    pub boundary_step: f64,
    pub dc_offset_delta: f64,
    pub peak_amplitude: f64,
    pub non_finite_count: usize,
    pub passed: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HotReloadSpecError {
    InvalidPolicy(String),
    InvalidAudioFormat(String),
    InvalidParameterSnapshot(String),
    IncompatibleChannelLayout {
        active_in: usize,
        active_out: usize,
        shadow_in: usize,
        shadow_out: usize,
    },
    SampleRateMismatch {
        active_hz: u32,
        shadow_hz: u32,
    },
    LatencyDeltaExceeded {
        delta_samples: u32,
        max_allowed: u32,
    },
    NonMonotonicRevision {
        active: u64,
        candidate: u64,
    },
    RevisionBlocked {
        revision: u64,
    },
    InvalidPhaseTransition {
        current: HotReloadPhase,
        action: &'static str,
    },
    StateChecksumMismatch {
        active_checksum: u64,
        shadow_checksum: u64,
    },
    PrewarmNumericalFault {
        block_number: u32,
    },
    PrewarmTimeout {
        elapsed_blocks: u32,
        max_blocks: u32,
    },
    BufferLengthMismatch {
        required_samples: usize,
        old_len: usize,
        new_len: usize,
        out_len: usize,
    },
}

impl Display for HotReloadSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "热重载策略配置无效：{}", msg),
            Self::InvalidAudioFormat(msg) => write!(f, "音频格式规范无效：{}", msg),
            Self::InvalidParameterSnapshot(msg) => write!(f, "参数快照校验失败：{}", msg),
            Self::IncompatibleChannelLayout {
                active_in,
                active_out,
                shadow_in,
                shadow_out,
            } => write!(
                f,
                "影子实例通道布局不兼容：当前主实例为 {} 进 {} 出，候选影子实例为 {} 进 {} 出",
                active_in, active_out, shadow_in, shadow_out
            ),
            Self::SampleRateMismatch {
                active_hz,
                shadow_hz,
            } => write!(
                f,
                "采样率不匹配：主实例为 {} 赫兹，影子实例为 {} 赫兹",
                active_hz, shadow_hz
            ),
            Self::LatencyDeltaExceeded {
                delta_samples,
                max_allowed,
            } => write!(
                f,
                "延迟补偿变化量 {} 采样超出热切换允许上限 {} 采样",
                delta_samples, max_allowed
            ),
            Self::NonMonotonicRevision { active, candidate } => write!(
                f,
                "候选修订号 {} 必须严格大于当前活跃修订号 {}",
                candidate, active
            ),
            Self::RevisionBlocked { revision } => {
                write!(f, "候选修订号 {} 已被熔断隔离，禁止再次预热切换", revision)
            }
            Self::InvalidPhaseTransition { current, action } => write!(
                f,
                "当前阶段「{}」不允许执行操作「{}」",
                current.label_zh(),
                action
            ),
            Self::StateChecksumMismatch {
                active_checksum,
                shadow_checksum,
            } => write!(
                f,
                "影子实例参数状态哈希与主实例不一致：主实例 {}，影子实例 {}",
                active_checksum, shadow_checksum
            ),
            Self::PrewarmNumericalFault { block_number } => write!(
                f,
                "影子实例在第 {} 个预热块产生非有限数值或超幅尖峰，已触发保护回滚",
                block_number
            ),
            Self::PrewarmTimeout {
                elapsed_blocks,
                max_blocks,
            } => write!(
                f,
                "影子实例预热超时：已执行 {} 块仍未收敛（上限 {} 块），已中止并回滚",
                elapsed_blocks, max_blocks
            ),
            Self::BufferLengthMismatch {
                required_samples,
                old_len,
                new_len,
                out_len,
            } => write!(
                f,
                "音频块缓冲区长度不匹配：要求 {} 采样，实际旧实例 {}、新实例 {}、输出 {}",
                required_samples, old_len, new_len, out_len
            ),
        }
    }
}

impl Error for HotReloadSpecError {}

#[derive(Debug, Clone)]
pub struct PluginHotReloadCoordinator {
    slot_id: PluginSlotId,
    active_revision: InstanceRevision,
    active_format: PluginAudioFormat,
    active_snapshot: ParameterSnapshot,
    policy: ShadowPrewarmPolicy,
    phase: HotReloadPhase,
    shadow: Option<ShadowCandidate>,
    swap_gate: Option<AudioThreadSwapGate>,
    retired_queue: Vec<RetiredInstanceTicket>,
    blocked_revisions: BTreeSet<u64>,
    audit_log: Vec<String>,
}

impl PluginHotReloadCoordinator {
    pub fn new(
        slot_id: PluginSlotId,
        initial_revision: InstanceRevision,
        active_format: PluginAudioFormat,
        active_snapshot: ParameterSnapshot,
        policy: ShadowPrewarmPolicy,
    ) -> Result<Self, HotReloadSpecError> {
        policy.validate()?;
        active_format.validate()?;
        active_snapshot.validate()?;
        let mut audit_log = Vec::new();
        audit_log.push(format!(
            "槽位 {} 初始化完成，活跃修订号 {}，策略淡变曲线为{}",
            slot_id.0,
            initial_revision.0,
            policy.crossfade_curve.label_zh()
        ));
        Ok(Self {
            slot_id,
            active_revision: initial_revision,
            active_format,
            active_snapshot,
            policy,
            phase: HotReloadPhase::Idle,
            shadow: None,
            swap_gate: None,
            retired_queue: Vec::new(),
            blocked_revisions: BTreeSet::new(),
            audit_log,
        })
    }

    pub fn slot_id(&self) -> PluginSlotId {
        self.slot_id
    }

    pub fn active_revision(&self) -> InstanceRevision {
        self.active_revision
    }

    pub fn active_format(&self) -> PluginAudioFormat {
        self.active_format
    }

    pub fn active_snapshot(&self) -> &ParameterSnapshot {
        &self.active_snapshot
    }

    pub fn policy(&self) -> &ShadowPrewarmPolicy {
        &self.policy
    }

    pub fn phase(&self) -> HotReloadPhase {
        self.phase
    }

    pub fn shadow(&self) -> Option<&ShadowCandidate> {
        self.shadow.as_ref()
    }

    pub fn swap_gate(&self) -> Option<AudioThreadSwapGate> {
        self.swap_gate
    }

    pub fn retired_queue(&self) -> &[RetiredInstanceTicket] {
        &self.retired_queue
    }

    pub fn blocked_revisions(&self) -> &BTreeSet<u64> {
        &self.blocked_revisions
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn begin_reload(
        &mut self,
        target_revision: InstanceRevision,
        target_format: PluginAudioFormat,
        target_snapshot: ParameterSnapshot,
    ) -> Result<(), HotReloadSpecError> {
        if self.phase != HotReloadPhase::Idle && self.phase != HotReloadPhase::Committed {
            return Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "启动候选版本热重载",
            });
        }
        if target_revision.0 <= self.active_revision.0 {
            return Err(HotReloadSpecError::NonMonotonicRevision {
                active: self.active_revision.0,
                candidate: target_revision.0,
            });
        }
        if self.blocked_revisions.contains(&target_revision.0) {
            return Err(HotReloadSpecError::RevisionBlocked {
                revision: target_revision.0,
            });
        }
        target_format.validate()?;
        target_snapshot.validate()?;
        if target_format.sample_rate_hz != self.active_format.sample_rate_hz {
            return Err(HotReloadSpecError::SampleRateMismatch {
                active_hz: self.active_format.sample_rate_hz,
                shadow_hz: target_format.sample_rate_hz,
            });
        }
        if target_format.input_channels != self.active_format.input_channels
            || target_format.output_channels != self.active_format.output_channels
        {
            return Err(HotReloadSpecError::IncompatibleChannelLayout {
                active_in: self.active_format.input_channels,
                active_out: self.active_format.output_channels,
                shadow_in: target_format.input_channels,
                shadow_out: target_format.output_channels,
            });
        }
        let latency_delta = self
            .active_format
            .latency_samples
            .abs_diff(target_format.latency_samples);
        if latency_delta > self.policy.allow_latency_delta_samples {
            return Err(HotReloadSpecError::LatencyDeltaExceeded {
                delta_samples: latency_delta,
                max_allowed: self.policy.allow_latency_delta_samples,
            });
        }
        self.shadow = Some(ShadowCandidate {
            revision: target_revision,
            format: target_format,
            snapshot: target_snapshot,
            warmup: ShadowWarmupProgress::new(),
        });
        self.swap_gate = None;
        self.phase = HotReloadPhase::StagingCandidate;
        self.audit_log.push(format!(
            "槽位 {} 已挂载候选影子修订号 {}，进入格式与状态校验阶段",
            self.slot_id.0, target_revision.0
        ));
        Ok(())
    }

    pub fn hydrate_shadow_state(&mut self) -> Result<BTreeSet<String>, HotReloadSpecError> {
        if self.phase != HotReloadPhase::StagingCandidate {
            return Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "同步影子实例参数状态",
            });
        }
        let (shadow_rev, shadow_checksum, diff_keys) = match &self.shadow {
            Some(candidate) => (
                candidate.revision,
                candidate.snapshot.state_checksum,
                self.active_snapshot.diff_keys(&candidate.snapshot),
            ),
            None => {
                return Err(HotReloadSpecError::InvalidPhaseTransition {
                    current: self.phase,
                    action: "同步影子实例参数状态",
                });
            }
        };
        self.phase = HotReloadPhase::HydratingState;
        if self.policy.require_state_checksum_match
            && shadow_checksum != self.active_snapshot.state_checksum
        {
            self.rollback_with_block(shadow_rev, "参数状态校验和不一致");
            return Err(HotReloadSpecError::StateChecksumMismatch {
                active_checksum: self.active_snapshot.state_checksum,
                shadow_checksum,
            });
        }
        self.phase = HotReloadPhase::PrewarmingShadow;
        self.audit_log.push(format!(
            "槽位 {} 候选修订号 {} 参数状态同步完成（差异键数 {}），进入影子预热阶段",
            self.slot_id.0,
            shadow_rev.0,
            diff_keys.len()
        ));
        Ok(diff_keys)
    }

    pub fn record_prewarm_block(
        &mut self,
        rms_delta: f64,
        peak_abs: f64,
        non_finite_seen: bool,
        convergence_threshold: f64,
    ) -> Result<HotReloadPhase, HotReloadSpecError> {
        if self.phase != HotReloadPhase::PrewarmingShadow {
            return Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "记录影子实例预热块",
            });
        }
        let (shadow_rev, next_block, converged) = match self.shadow.as_mut() {
            Some(candidate) => {
                candidate.warmup.completed_blocks += 1;
                let block_num = candidate.warmup.completed_blocks;
                candidate.warmup.last_rms_delta = rms_delta;
                if peak_abs.is_finite() && peak_abs > candidate.warmup.peak_abs {
                    candidate.warmup.peak_abs = peak_abs;
                }
                if non_finite_seen
                    || !rms_delta.is_finite()
                    || !peak_abs.is_finite()
                    || peak_abs > PREWARM_PEAK_CEILING
                {
                    candidate.warmup.non_finite_detected = true;
                    let rev = candidate.revision;
                    self.rollback_with_block(rev, "预热阶段出现非有限值或超幅尖峰");
                    return Err(HotReloadSpecError::PrewarmNumericalFault {
                        block_number: block_num,
                    });
                }
                let is_converged = rms_delta <= convergence_threshold;
                candidate.warmup.converged = is_converged;
                (candidate.revision, block_num, is_converged)
            }
            None => {
                return Err(HotReloadSpecError::InvalidPhaseTransition {
                    current: self.phase,
                    action: "记录影子实例预热块",
                });
            }
        };

        if next_block >= self.policy.min_prewarm_blocks && converged {
            self.phase = HotReloadPhase::ArmedForBoundary;
            self.audit_log.push(format!(
                "槽位 {} 候选修订号 {} 完成 {} 块预热并收敛，已武装等待音频块边界原子切换",
                self.slot_id.0, shadow_rev.0, next_block
            ));
            return Ok(self.phase);
        }

        if next_block >= self.policy.max_prewarm_blocks {
            self.rollback_with_block(shadow_rev, "预热块数达到上限仍未收敛");
            return Err(HotReloadSpecError::PrewarmTimeout {
                elapsed_blocks: next_block,
                max_blocks: self.policy.max_prewarm_blocks,
            });
        }

        Ok(self.phase)
    }

    pub fn process_audio_block(
        &mut self,
        block_index: AudioBlockIndex,
        old_block: &[f64],
        new_block: &[f64],
        out_block: &mut [f64],
    ) -> Result<BlockSwapOutcome, HotReloadSpecError> {
        let required_samples = self.active_format.output_sample_count();
        if old_block.len() != required_samples
            || new_block.len() != required_samples
            || out_block.len() != required_samples
        {
            return Err(HotReloadSpecError::BufferLengthMismatch {
                required_samples,
                old_len: old_block.len(),
                new_len: new_block.len(),
                out_len: out_block.len(),
            });
        }

        match self.phase {
            HotReloadPhase::ArmedForBoundary => {
                let mut gate = AudioThreadSwapGate::new(
                    block_index,
                    self.policy.crossfade_frames,
                    self.policy.crossfade_curve,
                );
                let faded = gate.mix_block(
                    self.active_format.block_size_frames,
                    self.active_format.output_channels,
                    old_block,
                    new_block,
                    out_block,
                )?;
                let remaining = gate.remaining_fade_frames();
                let complete = gate.is_complete();
                self.swap_gate = Some(gate);
                if complete {
                    let committed = self.commit_swap(block_index)?;
                    Ok(BlockSwapOutcome {
                        block_index,
                        phase_after: self.phase,
                        faded_frames_this_block: faded,
                        remaining_fade_frames: 0,
                        committed_revision: Some(committed),
                    })
                } else {
                    self.phase = HotReloadPhase::Crossfading;
                    self.audit_log.push(format!(
                        "槽位 {} 在音频块 {} 边界触发原子切换，进入跨块平滑淡变（剩余 {} 帧）",
                        self.slot_id.0, block_index.0, remaining
                    ));
                    Ok(BlockSwapOutcome {
                        block_index,
                        phase_after: self.phase,
                        faded_frames_this_block: faded,
                        remaining_fade_frames: remaining,
                        committed_revision: None,
                    })
                }
            }
            HotReloadPhase::Crossfading => {
                let (faded, remaining, complete) = match self.swap_gate.as_mut() {
                    Some(gate) => {
                        let faded = gate.mix_block(
                            self.active_format.block_size_frames,
                            self.active_format.output_channels,
                            old_block,
                            new_block,
                            out_block,
                        )?;
                        (faded, gate.remaining_fade_frames(), gate.is_complete())
                    }
                    None => {
                        return Err(HotReloadSpecError::InvalidPhaseTransition {
                            current: self.phase,
                            action: "执行跨块淡变音频处理",
                        });
                    }
                };
                if complete {
                    let committed = self.commit_swap(block_index)?;
                    Ok(BlockSwapOutcome {
                        block_index,
                        phase_after: self.phase,
                        faded_frames_this_block: faded,
                        remaining_fade_frames: 0,
                        committed_revision: Some(committed),
                    })
                } else {
                    Ok(BlockSwapOutcome {
                        block_index,
                        phase_after: self.phase,
                        faded_frames_this_block: faded,
                        remaining_fade_frames: remaining,
                        committed_revision: None,
                    })
                }
            }
            _ => Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "执行块边界原子切换或跨块淡变",
            }),
        }
    }

    pub fn reclaim_retired_instances(
        &mut self,
        current_block: AudioBlockIndex,
    ) -> Vec<RetiredInstanceTicket> {
        let mut reclaimed_now = Vec::new();
        for ticket in &mut self.retired_queue {
            if !ticket.reclaimed && current_block.0 >= ticket.safe_to_reclaim_at_block.0 {
                ticket.reclaimed = true;
                reclaimed_now.push(*ticket);
            }
        }
        if !reclaimed_now.is_empty() {
            self.audit_log.push(format!(
                "槽位 {} 在音频块 {} 非实时线程回收 {} 个已退役旧实例",
                self.slot_id.0,
                current_block.0,
                reclaimed_now.len()
            ));
        }
        reclaimed_now
    }

    pub fn abort_and_rollback(&mut self, reason_zh: &str) -> Result<(), HotReloadSpecError> {
        if self.phase == HotReloadPhase::Idle || self.phase == HotReloadPhase::Committed {
            return Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "中止并回滚热重载",
            });
        }
        let candidate_rev = self.shadow.as_ref().map(|item| item.revision);
        self.shadow = None;
        self.swap_gate = None;
        self.phase = HotReloadPhase::RolledBack;
        match candidate_rev {
            Some(rev) => {
                self.audit_log.push(format!(
                    "槽位 {} 候选修订号 {} 已手动中止回滚，主实例修订号 {} 持续运行：{}",
                    self.slot_id.0, rev.0, self.active_revision.0, reason_zh
                ));
            }
            None => {
                self.audit_log.push(format!(
                    "槽位 {} 已中止回滚，主实例修订号 {} 持续运行：{}",
                    self.slot_id.0, self.active_revision.0, reason_zh
                ));
            }
        }
        Ok(())
    }

    pub fn acknowledge_rollback(&mut self) -> Result<(), HotReloadSpecError> {
        if self.phase != HotReloadPhase::RolledBack {
            return Err(HotReloadSpecError::InvalidPhaseTransition {
                current: self.phase,
                action: "确认回滚并恢复空闲态",
            });
        }
        self.phase = HotReloadPhase::Idle;
        self.audit_log.push(format!(
            "槽位 {} 回滚确认完毕，恢复空闲运行态（活跃修订号 {}）",
            self.slot_id.0, self.active_revision.0
        ));
        Ok(())
    }

    pub fn audit_waveform_continuity(
        &self,
        pre_swap_tail: &[f64],
        rendered_stream: &[f64],
    ) -> ClickFreeAuditReport {
        let mut diagnostics = Vec::new();
        let mut non_finite_count = 0usize;
        let mut peak_amplitude = 0.0_f64;
        let mut max_sample_step = 0.0_f64;

        for sample in pre_swap_tail.iter().chain(rendered_stream.iter()) {
            if !sample.is_finite() {
                non_finite_count += 1;
            } else {
                let abs_val = sample.abs();
                if abs_val > peak_amplitude {
                    peak_amplitude = abs_val;
                }
            }
        }

        let boundary_step = match (pre_swap_tail.last(), rendered_stream.first()) {
            (Some(prev), Some(next)) if prev.is_finite() && next.is_finite() => (next - prev).abs(),
            _ => 0.0,
        };
        if boundary_step > max_sample_step {
            max_sample_step = boundary_step;
        }

        for pair in rendered_stream.windows(2) {
            if pair[0].is_finite() && pair[1].is_finite() {
                let step = (pair[1] - pair[0]).abs();
                if step > max_sample_step {
                    max_sample_step = step;
                }
            }
        }

        let pre_dc = mean_finite(pre_swap_tail);
        let post_dc = mean_finite(rendered_stream);
        let dc_offset_delta = (post_dc - pre_dc).abs();

        if non_finite_count > 0 {
            diagnostics.push(format!(
                "检测到 {} 个非有限采样值（空值或无穷大），违反零爆音连续性规范",
                non_finite_count
            ));
        }
        if max_sample_step > self.policy.max_step_discontinuity {
            diagnostics.push(format!(
                "最大相邻采样跃变 {:.6} 超出阈值 {:.6}，存在可闻爆音风险",
                max_sample_step, self.policy.max_step_discontinuity
            ));
        }
        if dc_offset_delta > self.policy.max_dc_offset_delta {
            diagnostics.push(format!(
                "切换前后直流偏置漂移 {:.6} 超出阈值 {:.6}",
                dc_offset_delta, self.policy.max_dc_offset_delta
            ));
        }

        let passed = diagnostics.is_empty();
        if passed {
            diagnostics.push("波形连续性审计通过，未发现爆音跃变或直流漂移异常".to_string());
        }

        ClickFreeAuditReport {
            max_sample_step,
            boundary_step,
            dc_offset_delta,
            peak_amplitude,
            non_finite_count,
            passed,
            diagnostics,
        }
    }

    fn commit_swap(
        &mut self,
        block_index: AudioBlockIndex,
    ) -> Result<InstanceRevision, HotReloadSpecError> {
        let candidate = match self.shadow.take() {
            Some(item) => item,
            None => {
                return Err(HotReloadSpecError::InvalidPhaseTransition {
                    current: self.phase,
                    action: "提交影子实例转正",
                });
            }
        };
        let old_revision = self.active_revision;
        let new_revision = candidate.revision;
        self.active_revision = new_revision;
        self.active_format = candidate.format;
        self.active_snapshot = candidate.snapshot;
        self.swap_gate = None;
        self.phase = HotReloadPhase::Committed;

        let ticket = RetiredInstanceTicket {
            slot_id: self.slot_id,
            revision: old_revision,
            retired_at_block: block_index,
            safe_to_reclaim_at_block: AudioBlockIndex(
                block_index
                    .0
                    .saturating_add(self.policy.retire_drain_blocks),
            ),
            reclaimed: false,
        };
        self.retired_queue.push(ticket);
        self.audit_log.push(format!(
            "槽位 {} 在音频块 {} 提交热切换：新修订号 {} 转正，旧修订号 {} 进入延迟回收队列（安全回收块 {}）",
            self.slot_id.0,
            block_index.0,
            new_revision.0,
            old_revision.0,
            ticket.safe_to_reclaim_at_block.0
        ));
        Ok(new_revision)
    }

    fn rollback_with_block(&mut self, faulty_revision: InstanceRevision, reason_zh: &str) {
        self.blocked_revisions.insert(faulty_revision.0);
        self.shadow = None;
        self.swap_gate = None;
        self.phase = HotReloadPhase::RolledBack;
        self.audit_log.push(format!(
            "槽位 {} 候选修订号 {} 已熔断隔离并回滚：{}",
            self.slot_id.0, faulty_revision.0, reason_zh
        ));
    }
}

fn mean_finite(samples: &[f64]) -> f64 {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    for sample in samples {
        if sample.is_finite() {
            sum += *sample;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        sum / (count as f64)
    }
}

#[cfg(test)]
mod tests;
