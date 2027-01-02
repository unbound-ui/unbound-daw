use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_QUANTUM: u32 = 32;
const DEFAULT_MAX_QUANTUM: u32 = 4096;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_HISTORY_EVENTS: usize = 512;
const MIN_WINDOW_US: u64 = 100_000;
const US_PER_SECOND: f64 = 1_000_000.0;
const US_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_FADE_MS_MINOR: f64 = 0.5;
const DEFAULT_FADE_MS_MODERATE: f64 = 1.5;
const DEFAULT_FADE_MS_SEVERE: f64 = 3.0;
const DEFAULT_FADE_MS_CRITICAL: f64 = 5.0;
const DEFAULT_MUTE_HOLD_MS_CRITICAL: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipewireXrunError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidQuantum {
        quantum_frames: u32,
    },
    EmptyQuantumLadder,
    UnsortedOrDuplicateLadder {
        previous: u32,
        current: u32,
    },
    QuantumOutOfRange {
        quantum_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    QuantumNotInLadder {
        quantum_frames: u32,
    },
    InvalidPolicyWindow {
        window_us: u64,
    },
    InvalidPolicyThreshold {
        label: String,
    },
    InvalidUtilizationRatio {
        ratio: String,
    },
    InvalidEventTimestamp {
        event_us: u64,
        last_us: u64,
    },
    InvalidCycleTiming {
        detail: String,
    },
    InvalidFadeFrames {
        fade_frames: u32,
        buffer_len: usize,
    },
}

impl fmt::Display for PipewireXrunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率 {rate_hz} Hz 超出支持范围 [8000, 384000]")
            }
            Self::InvalidQuantum { quantum_frames } => {
                write!(
                    f,
                    "量子帧数 {quantum_frames} 非法，必须为 2 的幂次且位于 [32, 4096]"
                )
            }
            Self::EmptyQuantumLadder => write!(f, "量子档位阶梯不能为空"),
            Self::UnsortedOrDuplicateLadder { previous, current } => {
                write!(
                    f,
                    "量子档位阶梯必须严格递增，发现 {previous} 后紧跟 {current}"
                )
            }
            Self::QuantumOutOfRange {
                quantum_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "量子帧数 {quantum_frames} 超出策略范围 [{min_frames}, {max_frames}]"
            ),
            Self::QuantumNotInLadder { quantum_frames } => {
                write!(f, "量子帧数 {quantum_frames} 不在配置的档位阶梯内")
            }
            Self::InvalidPolicyWindow { window_us } => {
                write!(f, "统计滑动窗口 {window_us} 微秒过小，至少需要 100000 微秒")
            }
            Self::InvalidPolicyThreshold { label } => {
                write!(f, "自适应策略阈值参数非法：{label}")
            }
            Self::InvalidUtilizationRatio { ratio } => {
                write!(f, "目标截止时间占用率非法：{ratio}，必须位于 (0.0, 1.0]")
            }
            Self::InvalidEventTimestamp { event_us, last_us } => {
                write!(f, "事件时间戳 {event_us} 微秒早于上一次记录 {last_us} 微秒")
            }
            Self::InvalidCycleTiming { detail } => {
                write!(f, "音频周期计时数据非法：{detail}")
            }
            Self::InvalidFadeFrames {
                fade_frames,
                buffer_len,
            } => write!(
                f,
                "淡入淡出帧数 {fade_frames} 非法或超过缓冲区长度 {buffer_len}"
            ),
        }
    }
}

impl core::error::Error for PipewireXrunError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunDirection {
    Underrun,
    Overrun,
    DriverLate,
    GraphStall,
}

impl XrunDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Underrun => "欠载",
            Self::Overrun => "过载",
            Self::DriverLate => "驱动唤醒迟到",
            Self::GraphStall => "音频图阻塞",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunSeverity {
    Minor,
    Moderate,
    Severe,
    Critical,
}

impl XrunSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Minor => "轻微",
            Self::Moderate => "中度",
            Self::Severe => "严重",
            Self::Critical => "危急",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantumChangeAction {
    Hold,
    StepUp,
    StepDown,
    EmergencyFallback,
    PinLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResyncStrategy {
    None,
    LinearCrossfade,
    CosineHalfWindow,
    ZeroCrossingFade,
    HardMuteThenRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamHealthState {
    Optimal,
    Degraded,
    Recovering,
    Faulted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantumLadder {
    tiers: Vec<u32>,
}

impl QuantumLadder {
    pub fn new(tiers: Vec<u32>) -> Result<Self, PipewireXrunError> {
        if tiers.is_empty() {
            return Err(PipewireXrunError::EmptyQuantumLadder);
        }
        let mut previous = 0u32;
        for (idx, &quantum_frames) in tiers.iter().enumerate() {
            validate_quantum_value(quantum_frames)?;
            if idx > 0 && quantum_frames <= previous {
                return Err(PipewireXrunError::UnsortedOrDuplicateLadder {
                    previous,
                    current: quantum_frames,
                });
            }
            previous = quantum_frames;
        }
        Ok(Self { tiers })
    }

    pub fn standard_realtime() -> Result<Self, PipewireXrunError> {
        Self::new(vec![64, 128, 256, 512, 1024, 2048])
    }

    pub fn tiers(&self) -> &[u32] {
        &self.tiers
    }

    pub fn min_quantum(&self) -> u32 {
        self.tiers.first().copied().unwrap_or(DEFAULT_MIN_QUANTUM)
    }

    pub fn max_quantum(&self) -> u32 {
        self.tiers.last().copied().unwrap_or(DEFAULT_MAX_QUANTUM)
    }

    pub fn contains(&self, quantum_frames: u32) -> bool {
        self.tiers.binary_search(&quantum_frames).is_ok()
    }

    pub fn next_higher(&self, current: u32) -> Option<u32> {
        self.tiers.iter().copied().find(|&t| t > current)
    }

    pub fn next_lower(&self, current: u32) -> Option<u32> {
        self.tiers.iter().rev().copied().find(|&t| t < current)
    }

    pub fn emergency_target(&self, current: u32, max_allowed: u32) -> u32 {
        let cap = self
            .tiers
            .iter()
            .rev()
            .copied()
            .find(|&t| t <= max_allowed)
            .unwrap_or(current);
        if cap < current {
            return current;
        }
        if let Some(one_up) = self.next_higher(current) {
            if let Some(two_up) = self.next_higher(one_up) {
                return two_up.min(cap);
            }
            return one_up.min(cap);
        }
        current
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveQuantumPolicy {
    pub sample_rate_hz: u32,
    pub ladder: QuantumLadder,
    pub min_allowed_quantum: u32,
    pub max_allowed_quantum: u32,
    pub stats_window_us: u64,
    pub step_up_xrun_threshold: u32,
    pub severe_burst_threshold: u32,
    pub step_down_clean_cycles: u64,
    pub cooldown_cycles: u64,
    pub step_down_max_utilization: f64,
    pub quantum_pinned: bool,
}

impl AdaptiveQuantumPolicy {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Result<Self, PipewireXrunError> {
        let ladder = QuantumLadder::standard_realtime()?;
        let policy = Self {
            sample_rate_hz,
            min_allowed_quantum: ladder.min_quantum(),
            max_allowed_quantum: ladder.max_quantum(),
            ladder,
            stats_window_us: 10_000_000,
            step_up_xrun_threshold: 3,
            severe_burst_threshold: 2,
            step_down_clean_cycles: 512,
            cooldown_cycles: 64,
            step_down_max_utilization: 0.65,
            quantum_pinned: false,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), PipewireXrunError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_quantum_value(self.min_allowed_quantum)?;
        validate_quantum_value(self.max_allowed_quantum)?;
        if self.min_allowed_quantum > self.max_allowed_quantum {
            return Err(PipewireXrunError::QuantumOutOfRange {
                quantum_frames: self.min_allowed_quantum,
                min_frames: self.min_allowed_quantum,
                max_frames: self.max_allowed_quantum,
            });
        }
        if !self.ladder.contains(self.min_allowed_quantum) {
            return Err(PipewireXrunError::QuantumNotInLadder {
                quantum_frames: self.min_allowed_quantum,
            });
        }
        if !self.ladder.contains(self.max_allowed_quantum) {
            return Err(PipewireXrunError::QuantumNotInLadder {
                quantum_frames: self.max_allowed_quantum,
            });
        }
        if self.stats_window_us < MIN_WINDOW_US {
            return Err(PipewireXrunError::InvalidPolicyWindow {
                window_us: self.stats_window_us,
            });
        }
        if self.step_up_xrun_threshold == 0 {
            return Err(PipewireXrunError::InvalidPolicyThreshold {
                label: String::from("升档欠载/过载次数阈值必须大于 0"),
            });
        }
        if self.severe_burst_threshold == 0 {
            return Err(PipewireXrunError::InvalidPolicyThreshold {
                label: String::from("严重突发降级阈值必须大于 0"),
            });
        }
        if self.step_down_clean_cycles == 0 {
            return Err(PipewireXrunError::InvalidPolicyThreshold {
                label: String::from("降档所需连续稳定周期必须大于 0"),
            });
        }
        if !self.step_down_max_utilization.is_finite()
            || self.step_down_max_utilization <= 0.0
            || self.step_down_max_utilization > 1.0
        {
            return Err(PipewireXrunError::InvalidUtilizationRatio {
                ratio: format!("{:.4}", self.step_down_max_utilization),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct XrunEvent {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub direction: XrunDirection,
    pub missing_or_excess_frames: u32,
    pub cycle_elapsed_us: f64,
    pub cycle_budget_us: f64,
    pub quantum_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XrunWindowStats {
    pub total_events: u64,
    pub direction_counts: BTreeMap<XrunDirection, u64>,
    pub severity_counts: BTreeMap<XrunSeverity, u64>,
    pub max_missing_frames: u32,
    pub worst_overrun_ratio: f64,
    pub window_span_us: u64,
    pub consecutive_clean_cycles: u64,
    pub rolling_rate_per_minute: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResyncPlan {
    pub strategy: ResyncStrategy,
    pub fade_out_frames: u32,
    pub mute_hold_frames: u32,
    pub fade_in_frames: u32,
    pub ring_slip_frames: i64,
    pub apply_dc_trim: bool,
    pub estimated_suppression_us: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantumAdaptationDecision {
    pub action: QuantumChangeAction,
    pub previous_quantum: u32,
    pub next_quantum: u32,
    pub resulting_latency_us: f64,
    pub cooldown_remaining_cycles: u64,
    pub resync_plan: ResyncPlan,
    pub health_state: StreamHealthState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamRecoveryTelemetry {
    pub health_state: StreamHealthState,
    pub current_quantum: u32,
    pub sample_rate_hz: u32,
    pub window_stats: XrunWindowStats,
    pub total_step_ups: u64,
    pub total_step_downs: u64,
    pub total_resyncs: u64,
    pub last_action: QuantumChangeAction,
    pub flagged_nodes: BTreeSet<String>,
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), PipewireXrunError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(PipewireXrunError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    Ok(())
}

pub fn validate_quantum_value(quantum_frames: u32) -> Result<(), PipewireXrunError> {
    if !(DEFAULT_MIN_QUANTUM..=DEFAULT_MAX_QUANTUM).contains(&quantum_frames)
        || !quantum_frames.is_power_of_two()
    {
        return Err(PipewireXrunError::InvalidQuantum { quantum_frames });
    }
    Ok(())
}

pub fn cycle_budget_us(sample_rate_hz: u32, quantum_frames: u32) -> Result<f64, PipewireXrunError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_quantum_value(quantum_frames)?;
    Ok((f64::from(quantum_frames) * US_PER_SECOND) / f64::from(sample_rate_hz))
}

pub fn classify_xrun_severity(
    missing_frames: u32,
    quantum_frames: u32,
    overrun_ratio: f64,
) -> XrunSeverity {
    let ratio = if overrun_ratio.is_finite() {
        overrun_ratio.max(0.0)
    } else {
        4.0
    };
    let frame_ratio = if quantum_frames == 0 {
        4.0
    } else {
        f64::from(missing_frames) / f64::from(quantum_frames)
    };
    let combined = ratio.max(frame_ratio);
    if combined >= 2.0 {
        XrunSeverity::Critical
    } else if combined >= 1.25 {
        XrunSeverity::Severe
    } else if combined >= 0.5 {
        XrunSeverity::Moderate
    } else {
        XrunSeverity::Minor
    }
}

pub fn plan_declick_resync(
    direction: XrunDirection,
    severity: XrunSeverity,
    sample_rate_hz: u32,
    quantum_frames: u32,
    missing_frames: u32,
) -> Result<ResyncPlan, PipewireXrunError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_quantum_value(quantum_frames)?;

    let frames_from_ms = |ms: f64| -> u32 {
        let computed = (f64::from(sample_rate_hz) * ms / 1000.0).round();
        computed.max(8.0) as u32
    };

    let (strategy, fade_out_frames, mute_hold_frames, fade_in_frames, apply_dc_trim, reason_zh) =
        match severity {
            XrunSeverity::Minor => {
                let fade = frames_from_ms(DEFAULT_FADE_MS_MINOR).min(quantum_frames);
                (
                    ResyncStrategy::LinearCrossfade,
                    fade,
                    0,
                    fade,
                    false,
                    String::from("轻微时序偏差，执行短线性交叉淡化以消除瞬态台阶"),
                )
            }
            XrunSeverity::Moderate => {
                let fade = frames_from_ms(DEFAULT_FADE_MS_MODERATE).min(quantum_frames);
                (
                    ResyncStrategy::CosineHalfWindow,
                    fade,
                    0,
                    fade,
                    false,
                    String::from("中度流中断，采用余弦半窗平滑衔接输出缓冲"),
                )
            }
            XrunSeverity::Severe => {
                let fade =
                    frames_from_ms(DEFAULT_FADE_MS_SEVERE).min(quantum_frames.saturating_mul(2));
                (
                    ResyncStrategy::ZeroCrossingFade,
                    fade,
                    0,
                    fade,
                    true,
                    String::from("严重欠载或过载，启用过零点淡入淡出并执行直流偏置修整"),
                )
            }
            XrunSeverity::Critical => {
                let fade =
                    frames_from_ms(DEFAULT_FADE_MS_CRITICAL).min(quantum_frames.saturating_mul(4));
                let hold = frames_from_ms(DEFAULT_MUTE_HOLD_MS_CRITICAL);
                (
                    ResyncStrategy::HardMuteThenRamp,
                    fade,
                    hold,
                    fade,
                    true,
                    String::from("危急音频图断流，先硬静音保持再缓升恢复以杜绝爆音"),
                )
            }
        };

    let slip = match direction {
        XrunDirection::Underrun | XrunDirection::DriverLate => -(i64::from(missing_frames)),
        XrunDirection::Overrun | XrunDirection::GraphStall => i64::from(missing_frames),
    };

    let total_suppression_frames =
        u64::from(fade_out_frames) + u64::from(mute_hold_frames) + u64::from(fade_in_frames);
    let estimated_suppression_us =
        (total_suppression_frames as f64 * US_PER_SECOND) / f64::from(sample_rate_hz);

    Ok(ResyncPlan {
        strategy,
        fade_out_frames,
        mute_hold_frames,
        fade_in_frames,
        ring_slip_frames: slip,
        apply_dc_trim,
        estimated_suppression_us,
        reason_zh,
    })
}

pub fn compute_cosine_half_fade_gain(sample_index: u32, fade_frames: u32, fade_in: bool) -> f64 {
    if fade_frames == 0 {
        return 1.0;
    }
    let clamped = sample_index.min(fade_frames);
    let phase = (f64::from(clamped) / f64::from(fade_frames)) * core::f64::consts::PI;
    if fade_in {
        0.5 * (1.0 - phase.cos())
    } else {
        0.5 * (1.0 + phase.cos())
    }
}

pub fn apply_declick_fade_slice(
    samples: &mut [f32],
    fade_frames: u32,
    fade_in: bool,
) -> Result<usize, PipewireXrunError> {
    if fade_frames == 0 || (fade_frames as usize) > samples.len() {
        return Err(PipewireXrunError::InvalidFadeFrames {
            fade_frames,
            buffer_len: samples.len(),
        });
    }
    let count = fade_frames as usize;
    if fade_in {
        for (idx, sample) in samples.iter_mut().take(count).enumerate() {
            let gain = compute_cosine_half_fade_gain(idx as u32, fade_frames, true) as f32;
            *sample *= gain;
        }
    } else {
        let start = samples.len() - count;
        for (offset, sample) in samples[start..].iter_mut().enumerate() {
            let gain = compute_cosine_half_fade_gain(offset as u32, fade_frames, false) as f32;
            *sample *= gain;
        }
    }
    Ok(count)
}

#[derive(Debug, Clone)]
pub struct PipewireXrunController {
    policy: AdaptiveQuantumPolicy,
    current_quantum: u32,
    health_state: StreamHealthState,
    events: Vec<XrunEvent>,
    consecutive_clean_cycles: u64,
    cooldown_remaining_cycles: u64,
    last_timestamp_us: Option<u64>,
    peak_recent_utilization: f64,
    total_step_ups: u64,
    total_step_downs: u64,
    total_resyncs: u64,
    last_action: QuantumChangeAction,
    flagged_nodes: BTreeSet<String>,
}

impl PipewireXrunController {
    pub fn new(
        policy: AdaptiveQuantumPolicy,
        initial_quantum: u32,
    ) -> Result<Self, PipewireXrunError> {
        policy.validate()?;
        if !policy.ladder.contains(initial_quantum) {
            return Err(PipewireXrunError::QuantumNotInLadder {
                quantum_frames: initial_quantum,
            });
        }
        if initial_quantum < policy.min_allowed_quantum
            || initial_quantum > policy.max_allowed_quantum
        {
            return Err(PipewireXrunError::QuantumOutOfRange {
                quantum_frames: initial_quantum,
                min_frames: policy.min_allowed_quantum,
                max_frames: policy.max_allowed_quantum,
            });
        }
        Ok(Self {
            policy,
            current_quantum: initial_quantum,
            health_state: StreamHealthState::Optimal,
            events: Vec::new(),
            consecutive_clean_cycles: 0,
            cooldown_remaining_cycles: 0,
            last_timestamp_us: None,
            peak_recent_utilization: 0.0,
            total_step_ups: 0,
            total_step_downs: 0,
            total_resyncs: 0,
            last_action: QuantumChangeAction::Hold,
            flagged_nodes: BTreeSet::new(),
        })
    }

    pub fn current_quantum(&self) -> u32 {
        self.current_quantum
    }

    pub fn health_state(&self) -> StreamHealthState {
        self.health_state
    }

    pub fn set_quantum_pin(&mut self, pinned: bool) {
        self.policy.quantum_pinned = pinned;
    }

    pub fn flag_node(&mut self, node_name: String) {
        if !node_name.is_empty() {
            self.flagged_nodes.insert(node_name);
        }
    }

    pub fn clear_flagged_nodes(&mut self) {
        self.flagged_nodes.clear();
    }

    pub fn reset_window(&mut self) {
        self.events.clear();
        self.consecutive_clean_cycles = 0;
        self.peak_recent_utilization = 0.0;
        self.cooldown_remaining_cycles = 0;
        self.health_state = StreamHealthState::Optimal;
    }

    pub fn record_xrun(
        &mut self,
        event: XrunEvent,
    ) -> Result<QuantumAdaptationDecision, PipewireXrunError> {
        if let Some(last_us) = self.last_timestamp_us {
            if event.timestamp_us < last_us {
                return Err(PipewireXrunError::InvalidEventTimestamp {
                    event_us: event.timestamp_us,
                    last_us,
                });
            }
        }
        if !event.cycle_budget_us.is_finite() || event.cycle_budget_us <= 0.0 {
            return Err(PipewireXrunError::InvalidCycleTiming {
                detail: String::from("周期预算时间必须为有限正数"),
            });
        }
        if !event.cycle_elapsed_us.is_finite() || event.cycle_elapsed_us < 0.0 {
            return Err(PipewireXrunError::InvalidCycleTiming {
                detail: String::from("周期实际耗时必须为有限非负数"),
            });
        }
        validate_quantum_value(event.quantum_frames)?;

        self.last_timestamp_us = Some(event.timestamp_us);
        self.consecutive_clean_cycles = 0;

        let overrun_ratio = event.cycle_elapsed_us / event.cycle_budget_us;
        let severity = classify_xrun_severity(
            event.missing_or_excess_frames,
            event.quantum_frames,
            overrun_ratio,
        );
        let resync_plan = plan_declick_resync(
            event.direction,
            severity,
            self.policy.sample_rate_hz,
            self.current_quantum,
            event.missing_or_excess_frames,
        )?;
        self.total_resyncs = self.total_resyncs.saturating_add(1);

        self.events.push(event.clone());
        self.prune_events(event.timestamp_us);
        let stats = self.window_stats(event.timestamp_us);

        let severe_or_critical = stats
            .severity_counts
            .get(&XrunSeverity::Severe)
            .copied()
            .unwrap_or(0)
            + stats
                .severity_counts
                .get(&XrunSeverity::Critical)
                .copied()
                .unwrap_or(0);

        let previous_quantum = self.current_quantum;
        let (action, next_quantum, health_state, reason_zh) = if self.policy.quantum_pinned {
            (
                QuantumChangeAction::PinLocked,
                previous_quantum,
                StreamHealthState::Degraded,
                String::from("量子周期已锁定，跳过升档并仅执行无爆音重同步"),
            )
        } else if severity == XrunSeverity::Critical
            || severe_or_critical >= u64::from(self.policy.severe_burst_threshold)
        {
            let target = self
                .policy
                .ladder
                .emergency_target(previous_quantum, self.policy.max_allowed_quantum);
            if target > previous_quantum {
                self.current_quantum = target;
                self.total_step_ups = self.total_step_ups.saturating_add(1);
                self.cooldown_remaining_cycles = self.policy.cooldown_cycles.saturating_mul(2);
                (
                    QuantumChangeAction::EmergencyFallback,
                    target,
                    StreamHealthState::Faulted,
                    format!(
                        "检测到{}级别{}事件突发，紧急升档至 {} 帧并执行静音缓升重同步",
                        severity.label_zh(),
                        event.direction.label_zh(),
                        target
                    ),
                )
            } else {
                self.cooldown_remaining_cycles = self.policy.cooldown_cycles;
                (
                    QuantumChangeAction::Hold,
                    previous_quantum,
                    StreamHealthState::Faulted,
                    String::from("已处于最大允许量子档位，维持当前周期并持续监测"),
                )
            }
        } else if self.cooldown_remaining_cycles == 0
            && stats.total_events >= u64::from(self.policy.step_up_xrun_threshold)
        {
            match self.policy.ladder.next_higher(previous_quantum) {
                Some(next) if next <= self.policy.max_allowed_quantum => {
                    self.current_quantum = next;
                    self.total_step_ups = self.total_step_ups.saturating_add(1);
                    self.cooldown_remaining_cycles = self.policy.cooldown_cycles;
                    (
                        QuantumChangeAction::StepUp,
                        next,
                        StreamHealthState::Recovering,
                        format!(
                            "窗口内累计 {} 次异常超过阈值，自适应升档至 {} 帧",
                            stats.total_events, next
                        ),
                    )
                }
                _ => (
                    QuantumChangeAction::Hold,
                    previous_quantum,
                    StreamHealthState::Degraded,
                    String::from("窗口异常达到阈值但已无更高可用档位，保持当前量子周期"),
                ),
            }
        } else {
            (
                QuantumChangeAction::Hold,
                previous_quantum,
                StreamHealthState::Degraded,
                format!(
                    "已记录{}事件（{}），当前处于冷却或观察窗口，保持 {} 帧",
                    event.direction.label_zh(),
                    severity.label_zh(),
                    previous_quantum
                ),
            )
        };

        self.health_state = health_state;
        self.last_action = action;
        let resulting_latency_us = cycle_budget_us(self.policy.sample_rate_hz, next_quantum)?;

        Ok(QuantumAdaptationDecision {
            action,
            previous_quantum,
            next_quantum,
            resulting_latency_us,
            cooldown_remaining_cycles: self.cooldown_remaining_cycles,
            resync_plan,
            health_state,
            reason_zh,
        })
    }

    pub fn record_clean_cycle(
        &mut self,
        _cycle_index: u64,
        now_us: u64,
        elapsed_us: f64,
    ) -> Result<QuantumAdaptationDecision, PipewireXrunError> {
        if let Some(last_us) = self.last_timestamp_us {
            if now_us < last_us {
                return Err(PipewireXrunError::InvalidEventTimestamp {
                    event_us: now_us,
                    last_us,
                });
            }
        }
        if !elapsed_us.is_finite() || elapsed_us < 0.0 {
            return Err(PipewireXrunError::InvalidCycleTiming {
                detail: String::from("正常周期耗时必须为有限非负数"),
            });
        }

        self.last_timestamp_us = Some(now_us);
        self.prune_events(now_us);
        let budget_us = cycle_budget_us(self.policy.sample_rate_hz, self.current_quantum)?;
        let utilization = elapsed_us / budget_us;
        if utilization > self.peak_recent_utilization {
            self.peak_recent_utilization = utilization;
        }
        self.consecutive_clean_cycles = self.consecutive_clean_cycles.saturating_add(1);
        if self.cooldown_remaining_cycles > 0 {
            self.cooldown_remaining_cycles = self.cooldown_remaining_cycles.saturating_sub(1);
        }

        let previous_quantum = self.current_quantum;
        let stats = self.window_stats(now_us);
        let no_resync = ResyncPlan {
            strategy: ResyncStrategy::None,
            fade_out_frames: 0,
            mute_hold_frames: 0,
            fade_in_frames: 0,
            ring_slip_frames: 0,
            apply_dc_trim: false,
            estimated_suppression_us: 0.0,
            reason_zh: String::from("周期正常完成，无需爆音抑制或重同步"),
        };

        let (action, next_quantum, health_state, reason_zh) = if !self.policy.quantum_pinned
            && self.cooldown_remaining_cycles == 0
            && stats.total_events == 0
            && self.consecutive_clean_cycles >= self.policy.step_down_clean_cycles
            && self.peak_recent_utilization <= self.policy.step_down_max_utilization
        {
            match self.policy.ladder.next_lower(previous_quantum) {
                Some(lower) if lower >= self.policy.min_allowed_quantum => {
                    self.current_quantum = lower;
                    self.total_step_downs = self.total_step_downs.saturating_add(1);
                    self.consecutive_clean_cycles = 0;
                    self.peak_recent_utilization = 0.0;
                    self.cooldown_remaining_cycles = self.policy.cooldown_cycles;
                    (
                        QuantumChangeAction::StepDown,
                        lower,
                        StreamHealthState::Optimal,
                        format!(
                            "连续稳定运行且余量充足，自适应降档至 {} 帧以降低延迟",
                            lower
                        ),
                    )
                }
                _ => (
                    QuantumChangeAction::Hold,
                    previous_quantum,
                    StreamHealthState::Optimal,
                    String::from("已处于最低允许延迟档位，保持稳定运行"),
                ),
            }
        } else {
            let state = if stats.total_events == 0 {
                StreamHealthState::Optimal
            } else {
                StreamHealthState::Recovering
            };
            (
                QuantumChangeAction::Hold,
                previous_quantum,
                state,
                String::from("周期按时完成，维持当前量子档位"),
            )
        };

        self.health_state = health_state;
        self.last_action = action;
        let resulting_latency_us = cycle_budget_us(self.policy.sample_rate_hz, next_quantum)?;

        Ok(QuantumAdaptationDecision {
            action,
            previous_quantum,
            next_quantum,
            resulting_latency_us,
            cooldown_remaining_cycles: self.cooldown_remaining_cycles,
            resync_plan: no_resync,
            health_state,
            reason_zh,
        })
    }

    pub fn window_stats(&self, now_us: u64) -> XrunWindowStats {
        let cutoff = now_us.saturating_sub(self.policy.stats_window_us);
        let mut direction_counts = BTreeMap::new();
        let mut severity_counts = BTreeMap::new();
        let mut total_events = 0u64;
        let mut max_missing_frames = 0u32;
        let mut worst_overrun_ratio = 0.0f64;

        for event in &self.events {
            if event.timestamp_us < cutoff {
                continue;
            }
            total_events = total_events.saturating_add(1);
            let overrun_ratio = event.cycle_elapsed_us / event.cycle_budget_us;
            let severity = classify_xrun_severity(
                event.missing_or_excess_frames,
                event.quantum_frames,
                overrun_ratio,
            );
            *direction_counts.entry(event.direction).or_insert(0) += 1;
            *severity_counts.entry(severity).or_insert(0) += 1;
            if event.missing_or_excess_frames > max_missing_frames {
                max_missing_frames = event.missing_or_excess_frames;
            }
            if overrun_ratio > worst_overrun_ratio {
                worst_overrun_ratio = overrun_ratio;
            }
        }

        let rolling_rate_per_minute =
            (total_events as f64 * US_PER_MINUTE) / (self.policy.stats_window_us as f64);

        XrunWindowStats {
            total_events,
            direction_counts,
            severity_counts,
            max_missing_frames,
            worst_overrun_ratio,
            window_span_us: self.policy.stats_window_us,
            consecutive_clean_cycles: self.consecutive_clean_cycles,
            rolling_rate_per_minute,
        }
    }

    pub fn telemetry_snapshot(&self, now_us: u64) -> StreamRecoveryTelemetry {
        StreamRecoveryTelemetry {
            health_state: self.health_state,
            current_quantum: self.current_quantum,
            sample_rate_hz: self.policy.sample_rate_hz,
            window_stats: self.window_stats(now_us),
            total_step_ups: self.total_step_ups,
            total_step_downs: self.total_step_downs,
            total_resyncs: self.total_resyncs,
            last_action: self.last_action,
            flagged_nodes: self.flagged_nodes.clone(),
        }
    }

    fn prune_events(&mut self, now_us: u64) {
        let cutoff = now_us.saturating_sub(self.policy.stats_window_us);
        self.events.retain(|event| event.timestamp_us >= cutoff);
        if self.events.len() > MAX_HISTORY_EVENTS {
            let excess = self.events.len() - MAX_HISTORY_EVENTS;
            self.events.drain(0..excess);
        }
    }
}

#[cfg(test)]
mod tests;
