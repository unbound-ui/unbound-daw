use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipStreamMode {
    RamPreload,
    DiskStream,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchTiming {
    Immediate,
    QuantizedBarBoundary,
    WhenClipStopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnderrunSeverity {
    Healthy,
    Warning,
    Critical,
    Starved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtectionAction {
    None,
    BoostReadAhead,
    PromoteToRamFallback,
    FadeOutAndMute,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamPolicySpec {
    pub ram_budget_bytes: u64,
    pub ram_preload_threshold_bytes: u64,
    pub hysteresis_margin_bytes: u64,
    pub disk_ring_buffer_frames: u64,
    pub warning_watermark_bps: u16,
    pub critical_watermark_bps: u16,
    pub recovery_watermark_bps: u16,
    pub max_consecutive_underruns: u32,
    pub recovery_stable_cycles: u32,
    pub min_preload_frames_before_stream: u64,
    pub allow_live_switch_when_playing: bool,
    pub default_switch_timing: SwitchTiming,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipProfile {
    pub clip_id: String,
    pub size_bytes: u64,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub active_mode: ClipStreamMode,
    pub is_playing: bool,
    pub preload_ready_frames: u64,
    pub ring_buffered_frames: u64,
    pub consecutive_underruns: u32,
    pub stable_cycles: u32,
    pub ram_fallback_active: bool,
    pub muted_by_protection: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchRequest {
    pub clip_id: String,
    pub target_mode: ClipStreamMode,
    pub timing: SwitchTiming,
    pub projected_ram_used_bytes: u64,
    pub quantize_bar_ready: bool,
    pub force_on_underrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchDecision {
    pub clip_id: String,
    pub previous_mode: ClipStreamMode,
    pub target_mode: ClipStreamMode,
    pub applied_timing: SwitchTiming,
    pub effective_immediately: bool,
    pub ram_delta_bytes: i64,
    pub reason_code: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnderrunEvaluation {
    pub clip_id: String,
    pub fill_ratio_bps: u16,
    pub severity: UnderrunSeverity,
    pub action: ProtectionAction,
    pub consecutive_underruns: u32,
    pub stable_cycles: u32,
    pub recovered: bool,
    pub escalated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipStreamAuditReport {
    pub total_clips: usize,
    pub total_ram_used_bytes: u64,
    pub remaining_ram_bytes: u64,
    pub ram_budget_exceeded: bool,
    pub mode_counts: BTreeMap<ClipStreamMode, usize>,
    pub clip_modes: BTreeMap<String, ClipStreamMode>,
    pub fallback_clip_ids: BTreeSet<String>,
    pub muted_clip_ids: BTreeSet<String>,
    pub warning_clip_ids: BTreeSet<String>,
    pub critical_clip_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyClipId,
    DuplicateClipId(String),
    ClipIdMismatch {
        expected: String,
        actual: String,
    },
    InvalidRamBudget(u64),
    InvalidPreloadThreshold {
        threshold: u64,
        budget: u64,
    },
    InvalidHysteresisMargin {
        margin: u64,
        threshold: u64,
    },
    InvalidRingBufferFrames(u64),
    InvalidPreloadFrames {
        preload: u64,
        ring: u64,
    },
    InvalidWatermarks {
        critical: u16,
        warning: u16,
        recovery: u16,
    },
    InvalidUnderrunLimit(u32),
    InvalidRecoveryCycles(u32),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidClipFrames {
        clip_id: String,
        total_frames: u64,
    },
    InvalidPreloadState {
        clip_id: String,
        ready: u64,
        total: u64,
    },
    InvalidRingBufferState {
        clip_id: String,
        buffered: u64,
        capacity: u64,
    },
    RamBudgetExceeded {
        clip_id: String,
        projected: u64,
        budget: u64,
    },
    LiveSwitchDisallowed(String),
    StreamPreloadInsufficient {
        clip_id: String,
        ready: u64,
        required: u64,
    },
    QuantizedBoundaryNotReady(String),
    ImmediateStopSwitchBlocked(String),
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::DuplicateClipId(id) => write!(f, "发现重复的片段标识：{id}"),
            Self::ClipIdMismatch { expected, actual } => {
                write!(
                    f,
                    "切换请求的片段标识不匹配：期望 {expected}，实际 {actual}"
                )
            }
            Self::InvalidRamBudget(budget) => {
                write!(f, "内存预算必须大于零，当前值：{budget}")
            }
            Self::InvalidPreloadThreshold { threshold, budget } => {
                write!(
                    f,
                    "内存预载阈值必须大于零且不超过内存预算：阈值 {threshold}，预算 {budget}"
                )
            }
            Self::InvalidHysteresisMargin { margin, threshold } => {
                write!(
                    f,
                    "滞回余量必须小于内存预载阈值：余量 {margin}，阈值 {threshold}"
                )
            }
            Self::InvalidRingBufferFrames(frames) => {
                write!(f, "磁盘环形缓冲帧数必须大于零，当前值：{frames}")
            }
            Self::InvalidPreloadFrames { preload, ring } => {
                write!(
                    f,
                    "切换前最小预读帧数必须大于零且不超过环形缓冲容量：预读 {preload}，容量 {ring}"
                )
            }
            Self::InvalidWatermarks {
                critical,
                warning,
                recovery,
            } => {
                write!(
                    f,
                    "缓冲水位配置无效，需满足 危急 < 警告 < 恢复 <= 10000：危急 {critical}，警告 {warning}，恢复 {recovery}"
                )
            }
            Self::InvalidUnderrunLimit(limit) => {
                write!(f, "最大连续欠载次数必须大于零，当前值：{limit}")
            }
            Self::InvalidRecoveryCycles(cycles) => {
                write!(f, "恢复稳定周期数必须大于零，当前值：{cycles}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须大于零，当前值：{rate}")
            }
            Self::InvalidChannelCount(channels) => {
                write!(f, "声道数必须大于零，当前值：{channels}")
            }
            Self::InvalidClipFrames {
                clip_id,
                total_frames,
            } => {
                write!(f, "片段 {clip_id} 总帧数必须大于零，当前值：{total_frames}")
            }
            Self::InvalidPreloadState {
                clip_id,
                ready,
                total,
            } => {
                write!(f, "片段 {clip_id} 预载就绪帧数 {ready} 超过总帧数 {total}")
            }
            Self::InvalidRingBufferState {
                clip_id,
                buffered,
                capacity,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 当前环形缓冲帧数 {buffered} 超过容量 {capacity}"
                )
            }
            Self::RamBudgetExceeded {
                clip_id,
                projected,
                budget,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 切换后预计内存占用 {projected} 字节超过预算 {budget} 字节"
                )
            }
            Self::LiveSwitchDisallowed(id) => {
                write!(f, "策略禁止片段 {id} 在播放期间热切换存储模式")
            }
            Self::StreamPreloadInsufficient {
                clip_id,
                ready,
                required,
            } => {
                write!(
                    f,
                    "片段 {clip_id} 切换至磁盘流式前预读不足：已就绪 {ready} 帧，至少需要 {required} 帧"
                )
            }
            Self::QuantizedBoundaryNotReady(id) => {
                write!(f, "片段 {id} 尚未到达量化小节边界，无法立即切换")
            }
            Self::ImmediateStopSwitchBlocked(id) => {
                write!(f, "片段 {id} 当前正在播放，无法按停止后时机切换")
            }
            Self::ArithmeticOverflow(op) => {
                write!(f, "计算发生算术溢出：{op}")
            }
        }
    }
}

impl std::error::Error for SpecError {}

pub fn validate_policy(policy: &StreamPolicySpec) -> Result<(), SpecError> {
    if policy.ram_budget_bytes == 0 {
        return Err(SpecError::InvalidRamBudget(policy.ram_budget_bytes));
    }
    if policy.ram_preload_threshold_bytes == 0
        || policy.ram_preload_threshold_bytes > policy.ram_budget_bytes
    {
        return Err(SpecError::InvalidPreloadThreshold {
            threshold: policy.ram_preload_threshold_bytes,
            budget: policy.ram_budget_bytes,
        });
    }
    if policy.hysteresis_margin_bytes >= policy.ram_preload_threshold_bytes {
        return Err(SpecError::InvalidHysteresisMargin {
            margin: policy.hysteresis_margin_bytes,
            threshold: policy.ram_preload_threshold_bytes,
        });
    }
    if policy.disk_ring_buffer_frames == 0 {
        return Err(SpecError::InvalidRingBufferFrames(
            policy.disk_ring_buffer_frames,
        ));
    }
    if policy.min_preload_frames_before_stream == 0
        || policy.min_preload_frames_before_stream > policy.disk_ring_buffer_frames
    {
        return Err(SpecError::InvalidPreloadFrames {
            preload: policy.min_preload_frames_before_stream,
            ring: policy.disk_ring_buffer_frames,
        });
    }
    let watermarks_valid = policy.critical_watermark_bps < policy.warning_watermark_bps
        && policy.warning_watermark_bps < policy.recovery_watermark_bps
        && policy.recovery_watermark_bps <= 10_000;
    if !watermarks_valid {
        return Err(SpecError::InvalidWatermarks {
            critical: policy.critical_watermark_bps,
            warning: policy.warning_watermark_bps,
            recovery: policy.recovery_watermark_bps,
        });
    }
    if policy.max_consecutive_underruns == 0 {
        return Err(SpecError::InvalidUnderrunLimit(
            policy.max_consecutive_underruns,
        ));
    }
    if policy.recovery_stable_cycles == 0 {
        return Err(SpecError::InvalidRecoveryCycles(
            policy.recovery_stable_cycles,
        ));
    }
    Ok(())
}

pub fn validate_clip_profile(
    clip: &ClipProfile,
    policy: &StreamPolicySpec,
) -> Result<(), SpecError> {
    validate_policy(policy)?;
    if clip.clip_id.trim().is_empty() {
        return Err(SpecError::EmptyClipId);
    }
    if clip.sample_rate_hz == 0 {
        return Err(SpecError::InvalidSampleRate(clip.sample_rate_hz));
    }
    if clip.channels == 0 {
        return Err(SpecError::InvalidChannelCount(clip.channels));
    }
    if clip.total_frames == 0 {
        return Err(SpecError::InvalidClipFrames {
            clip_id: clip.clip_id.clone(),
            total_frames: clip.total_frames,
        });
    }
    if clip.preload_ready_frames > clip.total_frames {
        return Err(SpecError::InvalidPreloadState {
            clip_id: clip.clip_id.clone(),
            ready: clip.preload_ready_frames,
            total: clip.total_frames,
        });
    }
    if clip.ring_buffered_frames > policy.disk_ring_buffer_frames {
        return Err(SpecError::InvalidRingBufferState {
            clip_id: clip.clip_id.clone(),
            buffered: clip.ring_buffered_frames,
            capacity: policy.disk_ring_buffer_frames,
        });
    }
    Ok(())
}

pub fn compute_fill_ratio_bps(
    buffered_frames: u64,
    capacity_frames: u64,
) -> Result<u16, SpecError> {
    if capacity_frames == 0 {
        return Err(SpecError::InvalidRingBufferFrames(capacity_frames));
    }
    let clamped = buffered_frames.min(capacity_frames);
    let scaled = u128::from(clamped)
        .checked_mul(10_000)
        .ok_or(SpecError::ArithmeticOverflow("计算缓冲填充率"))?;
    let ratio = scaled / u128::from(capacity_frames);
    u16::try_from(ratio).map_err(|_| SpecError::ArithmeticOverflow("缓冲填充率转换"))
}

pub fn recommend_mode(
    clip_size_bytes: u64,
    current_mode: ClipStreamMode,
    ram_used_bytes: u64,
    policy: &StreamPolicySpec,
) -> Result<ClipStreamMode, SpecError> {
    validate_policy(policy)?;
    let lower_threshold = policy
        .ram_preload_threshold_bytes
        .saturating_sub(policy.hysteresis_margin_bytes);
    let upper_threshold = policy
        .ram_preload_threshold_bytes
        .saturating_add(policy.hysteresis_margin_bytes);
    let projected_with_ram = match current_mode {
        ClipStreamMode::RamPreload => ram_used_bytes,
        ClipStreamMode::DiskStream => ram_used_bytes
            .checked_add(clip_size_bytes)
            .ok_or(SpecError::ArithmeticOverflow("计算预计内存占用"))?,
    };
    if projected_with_ram > policy.ram_budget_bytes {
        return Ok(ClipStreamMode::DiskStream);
    }
    let mode = match current_mode {
        ClipStreamMode::RamPreload => {
            if clip_size_bytes > upper_threshold {
                ClipStreamMode::DiskStream
            } else {
                ClipStreamMode::RamPreload
            }
        }
        ClipStreamMode::DiskStream => {
            if clip_size_bytes <= lower_threshold {
                ClipStreamMode::RamPreload
            } else {
                ClipStreamMode::DiskStream
            }
        }
    };
    Ok(mode)
}

pub fn validate_and_plan_switch(
    clip: &ClipProfile,
    request: &SwitchRequest,
    policy: &StreamPolicySpec,
) -> Result<SwitchDecision, SpecError> {
    validate_clip_profile(clip, policy)?;
    if clip.clip_id != request.clip_id {
        return Err(SpecError::ClipIdMismatch {
            expected: clip.clip_id.clone(),
            actual: request.clip_id.clone(),
        });
    }
    if clip.active_mode == request.target_mode {
        return Ok(SwitchDecision {
            clip_id: clip.clip_id.clone(),
            previous_mode: clip.active_mode,
            target_mode: request.target_mode,
            applied_timing: request.timing,
            effective_immediately: true,
            ram_delta_bytes: 0,
            reason_code: "mode_unchanged",
        });
    }
    if clip.is_playing && !policy.allow_live_switch_when_playing && !request.force_on_underrun {
        return Err(SpecError::LiveSwitchDisallowed(clip.clip_id.clone()));
    }
    let ram_delta_bytes = match (clip.active_mode, request.target_mode) {
        (ClipStreamMode::DiskStream, ClipStreamMode::RamPreload) => {
            if request.projected_ram_used_bytes > policy.ram_budget_bytes {
                return Err(SpecError::RamBudgetExceeded {
                    clip_id: clip.clip_id.clone(),
                    projected: request.projected_ram_used_bytes,
                    budget: policy.ram_budget_bytes,
                });
            }
            i64::try_from(clip.size_bytes)
                .map_err(|_| SpecError::ArithmeticOverflow("内存增量转换"))?
        }
        (ClipStreamMode::RamPreload, ClipStreamMode::DiskStream) => {
            let required = policy
                .min_preload_frames_before_stream
                .min(clip.total_frames);
            if clip.preload_ready_frames < required {
                return Err(SpecError::StreamPreloadInsufficient {
                    clip_id: clip.clip_id.clone(),
                    ready: clip.preload_ready_frames,
                    required,
                });
            }
            let positive = i64::try_from(clip.size_bytes)
                .map_err(|_| SpecError::ArithmeticOverflow("内存释放量转换"))?;
            positive
                .checked_neg()
                .ok_or(SpecError::ArithmeticOverflow("内存释放量取反"))?
        }
        _ => 0,
    };
    let effective_immediately = match request.timing {
        SwitchTiming::Immediate => true,
        SwitchTiming::QuantizedBarBoundary => {
            if clip.is_playing && !request.quantize_bar_ready && !request.force_on_underrun {
                return Err(SpecError::QuantizedBoundaryNotReady(clip.clip_id.clone()));
            }
            true
        }
        SwitchTiming::WhenClipStopped => {
            if clip.is_playing && !request.force_on_underrun {
                return Err(SpecError::ImmediateStopSwitchBlocked(clip.clip_id.clone()));
            }
            true
        }
    };
    let reason_code = if request.force_on_underrun {
        "forced_underrun_protection"
    } else {
        match request.target_mode {
            ClipStreamMode::RamPreload => "promote_to_ram_preload",
            ClipStreamMode::DiskStream => "switch_to_disk_stream",
        }
    };
    Ok(SwitchDecision {
        clip_id: clip.clip_id.clone(),
        previous_mode: clip.active_mode,
        target_mode: request.target_mode,
        applied_timing: request.timing,
        effective_immediately,
        ram_delta_bytes,
        reason_code,
    })
}

pub fn evaluate_underrun_protection(
    clip: &mut ClipProfile,
    policy: &StreamPolicySpec,
) -> Result<UnderrunEvaluation, SpecError> {
    validate_clip_profile(clip, policy)?;
    let fill_ratio_bps =
        compute_fill_ratio_bps(clip.ring_buffered_frames, policy.disk_ring_buffer_frames)?;
    if clip.active_mode == ClipStreamMode::RamPreload && !clip.ram_fallback_active {
        clip.consecutive_underruns = 0;
        clip.stable_cycles = clip.stable_cycles.saturating_add(1);
        clip.muted_by_protection = false;
        return Ok(UnderrunEvaluation {
            clip_id: clip.clip_id.clone(),
            fill_ratio_bps: 10_000,
            severity: UnderrunSeverity::Healthy,
            action: ProtectionAction::None,
            consecutive_underruns: 0,
            stable_cycles: clip.stable_cycles,
            recovered: false,
            escalated: false,
        });
    }
    let severity = if clip.ring_buffered_frames == 0 {
        UnderrunSeverity::Starved
    } else if fill_ratio_bps < policy.critical_watermark_bps {
        UnderrunSeverity::Critical
    } else if fill_ratio_bps < policy.warning_watermark_bps {
        UnderrunSeverity::Warning
    } else {
        UnderrunSeverity::Healthy
    };
    let mut recovered = false;
    let mut escalated = false;
    let action = match severity {
        UnderrunSeverity::Healthy => {
            if fill_ratio_bps >= policy.recovery_watermark_bps {
                clip.stable_cycles = clip.stable_cycles.saturating_add(1);
                if clip.stable_cycles >= policy.recovery_stable_cycles
                    && (clip.consecutive_underruns > 0
                        || clip.ram_fallback_active
                        || clip.muted_by_protection)
                {
                    clip.consecutive_underruns = 0;
                    clip.ram_fallback_active = false;
                    clip.muted_by_protection = false;
                    recovered = true;
                }
            }
            ProtectionAction::None
        }
        UnderrunSeverity::Warning => {
            clip.stable_cycles = 0;
            ProtectionAction::BoostReadAhead
        }
        UnderrunSeverity::Critical => {
            clip.stable_cycles = 0;
            clip.consecutive_underruns = clip.consecutive_underruns.saturating_add(1);
            if clip.consecutive_underruns >= policy.max_consecutive_underruns {
                clip.ram_fallback_active = true;
                escalated = true;
                ProtectionAction::PromoteToRamFallback
            } else {
                ProtectionAction::BoostReadAhead
            }
        }
        UnderrunSeverity::Starved => {
            clip.stable_cycles = 0;
            clip.consecutive_underruns = clip.consecutive_underruns.saturating_add(1);
            escalated = true;
            if clip.consecutive_underruns >= policy.max_consecutive_underruns {
                clip.muted_by_protection = true;
                ProtectionAction::FadeOutAndMute
            } else {
                clip.ram_fallback_active = true;
                ProtectionAction::PromoteToRamFallback
            }
        }
    };
    Ok(UnderrunEvaluation {
        clip_id: clip.clip_id.clone(),
        fill_ratio_bps,
        severity,
        action,
        consecutive_underruns: clip.consecutive_underruns,
        stable_cycles: clip.stable_cycles,
        recovered,
        escalated,
    })
}

pub fn audit_clip_set(
    clips: &[ClipProfile],
    policy: &StreamPolicySpec,
) -> Result<ClipStreamAuditReport, SpecError> {
    validate_policy(policy)?;
    let mut mode_counts = BTreeMap::new();
    let mut clip_modes = BTreeMap::new();
    let mut fallback_clip_ids = BTreeSet::new();
    let mut muted_clip_ids = BTreeSet::new();
    let mut warning_clip_ids = BTreeSet::new();
    let mut critical_clip_ids = BTreeSet::new();
    let mut total_ram_used_bytes: u64 = 0;

    for clip in clips {
        validate_clip_profile(clip, policy)?;
        if clip_modes.contains_key(&clip.clip_id) {
            return Err(SpecError::DuplicateClipId(clip.clip_id.clone()));
        }
        clip_modes.insert(clip.clip_id.clone(), clip.active_mode);
        let entry = mode_counts.entry(clip.active_mode).or_insert(0);
        *entry += 1;

        if clip.active_mode == ClipStreamMode::RamPreload || clip.ram_fallback_active {
            total_ram_used_bytes = total_ram_used_bytes
                .checked_add(clip.size_bytes)
                .ok_or(SpecError::ArithmeticOverflow("汇总内存占用"))?;
        }
        if clip.ram_fallback_active {
            fallback_clip_ids.insert(clip.clip_id.clone());
        }
        if clip.muted_by_protection {
            muted_clip_ids.insert(clip.clip_id.clone());
        }
        if clip.active_mode == ClipStreamMode::DiskStream {
            let ratio =
                compute_fill_ratio_bps(clip.ring_buffered_frames, policy.disk_ring_buffer_frames)?;
            if ratio < policy.critical_watermark_bps {
                critical_clip_ids.insert(clip.clip_id.clone());
            } else if ratio < policy.warning_watermark_bps {
                warning_clip_ids.insert(clip.clip_id.clone());
            }
        }
    }

    let ram_budget_exceeded = total_ram_used_bytes > policy.ram_budget_bytes;
    let remaining_ram_bytes = policy.ram_budget_bytes.saturating_sub(total_ram_used_bytes);

    Ok(ClipStreamAuditReport {
        total_clips: clips.len(),
        total_ram_used_bytes,
        remaining_ram_bytes,
        ram_budget_exceeded,
        mode_counts,
        clip_modes,
        fallback_clip_ids,
        muted_clip_ids,
        warning_clip_ids,
        critical_clip_ids,
    })
}

#[cfg(test)]
mod tests;
