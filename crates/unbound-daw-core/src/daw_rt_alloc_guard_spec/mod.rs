use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_CALLBACK_UTIL_PPM: u32 = 750_000;
const DEFAULT_WARN_CALLBACK_UTIL_PPM: u32 = 550_000;
const DEFAULT_MAX_JITTER_US: u64 = 250;
const DEFAULT_WARN_JITTER_US: u64 = 120;
const DEFAULT_MAX_XRUN_COUNT: u32 = 0;
const DEFAULT_MAX_WARN_VIOLATIONS: u32 = 0;
const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const DEFAULT_MIN_BUFFER_FRAMES: u32 = 16;
const DEFAULT_MAX_BUFFER_FRAMES: u32 = 4_096;
const DEFAULT_MAX_EVENTS_PER_AUDIT: usize = 4_096;
const PPM_SCALE: u64 = 1_000_000;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtGuardError {
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidUtilizationPpm {
        warn_ppm: u32,
        max_ppm: u32,
    },
    InvalidJitterBudget {
        warn_us: u64,
        max_us: u64,
    },
    TooManyEvents {
        actual: usize,
        limit: usize,
    },
    EmptyCallsite,
    EmptySessionLabel,
    EmptyFrameMetrics,
    InvalidFrameDuration {
        callback_index: u64,
        elapsed_us: u64,
    },
}

impl fmt::Display for RtGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(
                f,
                "采样率超出允许范围：{rate} Hz（允许 {DEFAULT_MIN_SAMPLE_RATE_HZ} 至 {DEFAULT_MAX_SAMPLE_RATE_HZ} Hz）"
            ),
            Self::InvalidBufferFrames(frames) => write!(
                f,
                "缓冲区帧数超出允许范围：{frames}（允许 {DEFAULT_MIN_BUFFER_FRAMES} 至 {DEFAULT_MAX_BUFFER_FRAMES}）"
            ),
            Self::InvalidUtilizationPpm { warn_ppm, max_ppm } => write!(
                f,
                "回调占用阈值配置无效：告警阈值 {warn_ppm} ppm，阻断阈值 {max_ppm} ppm"
            ),
            Self::InvalidJitterBudget { warn_us, max_us } => write!(
                f,
                "抖动预算阈值配置无效：告警阈值 {warn_us} 微秒，阻断阈值 {max_us} 微秒"
            ),
            Self::TooManyEvents { actual, limit } => {
                write!(f, "审计事件数量超出上限：{actual}（上限 {limit}）")
            }
            Self::EmptyCallsite => write!(f, "违规调用点标识不能为空"),
            Self::EmptySessionLabel => write!(f, "审计会话标签不能为空"),
            Self::EmptyFrameMetrics => write!(f, "回调帧采样指标不能为空"),
            Self::InvalidFrameDuration {
                callback_index,
                elapsed_us,
            } => write!(
                f,
                "回调执行时长记录无效：索引 {callback_index}，耗时 {elapsed_us} 微秒"
            ),
        }
    }
}

impl Error for RtGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtViolationKind {
    HeapAllocation,
    HeapDeallocation,
    HeapReallocation,
    BlockingMutexLock,
    BlockingRwLock,
    ConditionWait,
    BlockingIoSyscall,
    ThreadSleepOrYield,
    DynamicDispatchPanicRisk,
    PriorityInversionSuspect,
}

impl RtViolationKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::HeapAllocation => "RT-ALLOC-001",
            Self::HeapDeallocation => "RT-ALLOC-002",
            Self::HeapReallocation => "RT-ALLOC-003",
            Self::BlockingMutexLock => "RT-LOCK-001",
            Self::BlockingRwLock => "RT-LOCK-002",
            Self::ConditionWait => "RT-LOCK-003",
            Self::BlockingIoSyscall => "RT-SYS-001",
            Self::ThreadSleepOrYield => "RT-SYS-002",
            Self::DynamicDispatchPanicRisk => "RT-SAFE-001",
            Self::PriorityInversionSuspect => "RT-SCHED-001",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HeapAllocation => "堆内存分配",
            Self::HeapDeallocation => "堆内存释放",
            Self::HeapReallocation => "堆内存重分配",
            Self::BlockingMutexLock => "阻塞互斥锁获取",
            Self::BlockingRwLock => "阻塞读写锁获取",
            Self::ConditionWait => "条件变量等待",
            Self::BlockingIoSyscall => "阻塞系统调用或输入输出",
            Self::ThreadSleepOrYield => "线程休眠或主动让出",
            Self::DynamicDispatchPanicRisk => "潜在异常或展开风险",
            Self::PriorityInversionSuspect => "疑似优先级反转",
        }
    }

    pub const fn default_severity(self) -> RtViolationSeverity {
        match self {
            Self::HeapAllocation
            | Self::HeapDeallocation
            | Self::HeapReallocation
            | Self::BlockingMutexLock
            | Self::BlockingRwLock
            | Self::ConditionWait
            | Self::BlockingIoSyscall => RtViolationSeverity::Critical,
            Self::ThreadSleepOrYield | Self::PriorityInversionSuspect => {
                RtViolationSeverity::Warning
            }
            Self::DynamicDispatchPanicRisk => RtViolationSeverity::Advisory,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtViolationSeverity {
    Advisory,
    Warning,
    Critical,
}

impl RtViolationSeverity {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Advisory => "ADVISORY",
            Self::Warning => "WARNING",
            Self::Critical => "CRITICAL",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Advisory => "提示",
            Self::Warning => "警告",
            Self::Critical => "阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtViolationEvent {
    pub kind: RtViolationKind,
    pub severity: RtViolationSeverity,
    pub callback_index: u64,
    pub offset_us: u64,
    pub byte_count: u64,
    pub callsite: String,
}

impl RtViolationEvent {
    pub fn new(
        kind: RtViolationKind,
        severity: RtViolationSeverity,
        callback_index: u64,
        offset_us: u64,
        byte_count: u64,
        callsite: &str,
    ) -> Result<Self, RtGuardError> {
        let trimmed = callsite.trim();
        if trimmed.is_empty() {
            return Err(RtGuardError::EmptyCallsite);
        }
        Ok(Self {
            kind,
            severity,
            callback_index,
            offset_us,
            byte_count,
            callsite: trimmed.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtGuardPolicy {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub warn_callback_util_ppm: u32,
    pub max_callback_util_ppm: u32,
    pub warn_jitter_us: u64,
    pub max_jitter_us: u64,
    pub max_xrun_count: u32,
    pub max_warning_violations: u32,
}

impl RtGuardPolicy {
    pub fn commercial_default(
        sample_rate_hz: u32,
        buffer_frames: u32,
    ) -> Result<Self, RtGuardError> {
        let policy = Self {
            sample_rate_hz,
            buffer_frames,
            warn_callback_util_ppm: DEFAULT_WARN_CALLBACK_UTIL_PPM,
            max_callback_util_ppm: DEFAULT_MAX_CALLBACK_UTIL_PPM,
            warn_jitter_us: DEFAULT_WARN_JITTER_US,
            max_jitter_us: DEFAULT_MAX_JITTER_US,
            max_xrun_count: DEFAULT_MAX_XRUN_COUNT,
            max_warning_violations: DEFAULT_MAX_WARN_VIOLATIONS,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), RtGuardError> {
        if !(DEFAULT_MIN_SAMPLE_RATE_HZ..=DEFAULT_MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(RtGuardError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(DEFAULT_MIN_BUFFER_FRAMES..=DEFAULT_MAX_BUFFER_FRAMES).contains(&self.buffer_frames) {
            return Err(RtGuardError::InvalidBufferFrames(self.buffer_frames));
        }
        if self.warn_callback_util_ppm == 0
            || self.max_callback_util_ppm == 0
            || self.warn_callback_util_ppm > self.max_callback_util_ppm
            || u64::from(self.max_callback_util_ppm) > PPM_SCALE
        {
            return Err(RtGuardError::InvalidUtilizationPpm {
                warn_ppm: self.warn_callback_util_ppm,
                max_ppm: self.max_callback_util_ppm,
            });
        }
        if self.warn_jitter_us == 0
            || self.max_jitter_us == 0
            || self.warn_jitter_us > self.max_jitter_us
        {
            return Err(RtGuardError::InvalidJitterBudget {
                warn_us: self.warn_jitter_us,
                max_us: self.max_jitter_us,
            });
        }
        Ok(())
    }

    pub fn period_us(&self) -> Result<u64, RtGuardError> {
        self.validate()?;
        let numerator = u128::from(self.buffer_frames) * u128::from(MICROSECONDS_PER_SECOND);
        let denom = u128::from(self.sample_rate_hz);
        let period = numerator / denom;
        if period == 0 {
            return Err(RtGuardError::InvalidBufferFrames(self.buffer_frames));
        }
        u64::try_from(period).map_err(|_| RtGuardError::InvalidBufferFrames(self.buffer_frames))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackFrameMetric {
    pub callback_index: u64,
    pub elapsed_us: u64,
    pub jitter_us: u64,
    pub xrun_occurred: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdVerdict {
    Pass,
    Warn,
    Block,
}

impl ThresholdVerdict {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warn => "告警",
            Self::Block => "阻断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingEvaluation {
    pub period_us: u64,
    pub max_elapsed_us: u64,
    pub max_util_ppm: u32,
    pub p99_jitter_us: u64,
    pub max_jitter_us: u64,
    pub xrun_count: u32,
    pub verdict: ThresholdVerdict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtGuardAuditReport {
    pub session_label: String,
    pub policy: RtGuardPolicy,
    pub timing: TimingEvaluation,
    pub total_violations: usize,
    pub critical_count: u32,
    pub warning_count: u32,
    pub advisory_count: u32,
    pub counts_by_kind: BTreeMap<RtViolationKind, u32>,
    pub blocking_reasons: Vec<String>,
    pub warning_reasons: Vec<String>,
    pub verdict: ThresholdVerdict,
    pub digest_hex: String,
}

impl RtGuardAuditReport {
    pub const fn is_blocked(&self) -> bool {
        matches!(self.verdict, ThresholdVerdict::Block)
    }

    pub fn render_summary_zh(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "实时音频门禁审计报告 [{}] 结论={} 摘要={}\n",
            self.session_label,
            self.verdict.label_zh(),
            self.digest_hex
        ));
        out.push_str(&format!(
            "周期={} 微秒 最大耗时={} 微秒 最大占用={} ppm P99抖动={} 微秒 最大抖动={} 微秒 XRun={}\n",
            self.timing.period_us,
            self.timing.max_elapsed_us,
            self.timing.max_util_ppm,
            self.timing.p99_jitter_us,
            self.timing.max_jitter_us,
            self.timing.xrun_count
        ));
        out.push_str(&format!(
            "违规统计：总计={} 阻断={} 警告={} 提示={}\n",
            self.total_violations, self.critical_count, self.warning_count, self.advisory_count
        ));
        for (kind, count) in &self.counts_by_kind {
            out.push_str(&format!(
                "分类明细：{}({})={}\n",
                kind.code(),
                kind.label_zh(),
                count
            ));
        }
        for reason in &self.blocking_reasons {
            out.push_str(&format!("阻断原因：{reason}\n"));
        }
        for reason in &self.warning_reasons {
            out.push_str(&format!("告警原因：{reason}\n"));
        }
        out
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_util_ppm(elapsed_us: u64, period_us: u64) -> u32 {
    if period_us == 0 {
        return u32::MAX;
    }
    let scaled = (u128::from(elapsed_us) * u128::from(PPM_SCALE)) / u128::from(period_us);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

fn compute_p99(samples: &mut [u64]) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    samples.sort_unstable();
    let len = samples.len();
    let idx = (len.saturating_mul(99).saturating_add(99) / 100).saturating_sub(1);
    let bounded = if idx >= len { len - 1 } else { idx };
    samples[bounded]
}

fn evaluate_timing(
    policy: RtGuardPolicy,
    metrics: &[CallbackFrameMetric],
) -> Result<(TimingEvaluation, Vec<String>, Vec<String>), RtGuardError> {
    if metrics.is_empty() {
        return Err(RtGuardError::EmptyFrameMetrics);
    }
    let period_us = policy.period_us()?;
    let mut max_elapsed_us = 0_u64;
    let mut max_jitter_us = 0_u64;
    let mut xrun_count = 0_u32;
    let mut jitters = Vec::with_capacity(metrics.len());

    for metric in metrics {
        if metric.elapsed_us == 0 {
            return Err(RtGuardError::InvalidFrameDuration {
                callback_index: metric.callback_index,
                elapsed_us: metric.elapsed_us,
            });
        }
        if metric.elapsed_us > max_elapsed_us {
            max_elapsed_us = metric.elapsed_us;
        }
        if metric.jitter_us > max_jitter_us {
            max_jitter_us = metric.jitter_us;
        }
        if metric.xrun_occurred {
            xrun_count = xrun_count.saturating_add(1);
        }
        jitters.push(metric.jitter_us);
    }

    let p99_jitter_us = compute_p99(&mut jitters);
    let max_util_ppm = compute_util_ppm(max_elapsed_us, period_us);
    let mut block_reasons = Vec::new();
    let mut warn_reasons = Vec::new();

    if max_util_ppm > policy.max_callback_util_ppm {
        block_reasons.push(format!(
            "回调最大耗时占比超限：{max_util_ppm} ppm（阻断上限 {} ppm）",
            policy.max_callback_util_ppm
        ));
    } else if max_util_ppm > policy.warn_callback_util_ppm {
        warn_reasons.push(format!(
            "回调最大耗时占比偏高：{max_util_ppm} ppm（告警阈值 {} ppm）",
            policy.warn_callback_util_ppm
        ));
    }

    if p99_jitter_us > policy.max_jitter_us || max_jitter_us > policy.max_jitter_us {
        block_reasons.push(format!(
            "实时抖动超出预算：P99={p99_jitter_us} 微秒，最大={max_jitter_us} 微秒（阻断上限 {} 微秒）",
            policy.max_jitter_us
        ));
    } else if p99_jitter_us > policy.warn_jitter_us || max_jitter_us > policy.warn_jitter_us {
        warn_reasons.push(format!(
            "实时抖动接近上限：P99={p99_jitter_us} 微秒，最大={max_jitter_us} 微秒（告警阈值 {} 微秒）",
            policy.warn_jitter_us
        ));
    }

    if xrun_count > policy.max_xrun_count {
        block_reasons.push(format!(
            "检测到超限 XRun 次数：{xrun_count}（阻断上限 {}）",
            policy.max_xrun_count
        ));
    }

    let verdict = if !block_reasons.is_empty() {
        ThresholdVerdict::Block
    } else if !warn_reasons.is_empty() {
        ThresholdVerdict::Warn
    } else {
        ThresholdVerdict::Pass
    };

    Ok((
        TimingEvaluation {
            period_us,
            max_elapsed_us,
            max_util_ppm,
            p99_jitter_us,
            max_jitter_us,
            xrun_count,
            verdict,
        },
        block_reasons,
        warn_reasons,
    ))
}

fn compute_audit_digest(
    session_label: &str,
    policy: RtGuardPolicy,
    timing: TimingEvaluation,
    sorted_events: &[&RtViolationEvent],
    verdict: ThresholdVerdict,
) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_update(hash, session_label.as_bytes());
    hash = fnv1a_update(hash, &policy.sample_rate_hz.to_le_bytes());
    hash = fnv1a_update(hash, &policy.buffer_frames.to_le_bytes());
    hash = fnv1a_update(hash, &policy.warn_callback_util_ppm.to_le_bytes());
    hash = fnv1a_update(hash, &policy.max_callback_util_ppm.to_le_bytes());
    hash = fnv1a_update(hash, &policy.warn_jitter_us.to_le_bytes());
    hash = fnv1a_update(hash, &policy.max_jitter_us.to_le_bytes());
    hash = fnv1a_update(hash, &policy.max_xrun_count.to_le_bytes());
    hash = fnv1a_update(hash, &timing.period_us.to_le_bytes());
    hash = fnv1a_update(hash, &timing.max_elapsed_us.to_le_bytes());
    hash = fnv1a_update(hash, &timing.max_util_ppm.to_le_bytes());
    hash = fnv1a_update(hash, &timing.p99_jitter_us.to_le_bytes());
    hash = fnv1a_update(hash, &timing.max_jitter_us.to_le_bytes());
    hash = fnv1a_update(hash, &timing.xrun_count.to_le_bytes());
    for event in sorted_events {
        hash = fnv1a_update(hash, event.kind.code().as_bytes());
        hash = fnv1a_update(hash, event.severity.code().as_bytes());
        hash = fnv1a_update(hash, &event.callback_index.to_le_bytes());
        hash = fnv1a_update(hash, &event.offset_us.to_le_bytes());
        hash = fnv1a_update(hash, &event.byte_count.to_le_bytes());
        hash = fnv1a_update(hash, event.callsite.as_bytes());
    }
    hash = fnv1a_update(hash, verdict.label_zh().as_bytes());
    format!("{hash:016x}")
}

pub fn evaluate_rt_guard_audit(
    session_label: &str,
    policy: RtGuardPolicy,
    metrics: &[CallbackFrameMetric],
    events: &[RtViolationEvent],
) -> Result<RtGuardAuditReport, RtGuardError> {
    let trimmed_label = session_label.trim();
    if trimmed_label.is_empty() {
        return Err(RtGuardError::EmptySessionLabel);
    }
    policy.validate()?;
    if events.len() > DEFAULT_MAX_EVENTS_PER_AUDIT {
        return Err(RtGuardError::TooManyEvents {
            actual: events.len(),
            limit: DEFAULT_MAX_EVENTS_PER_AUDIT,
        });
    }

    let (timing, mut blocking_reasons, mut warning_reasons) = evaluate_timing(policy, metrics)?;

    let mut counts_by_kind: BTreeMap<RtViolationKind, u32> = BTreeMap::new();
    let mut critical_count = 0_u32;
    let mut warning_count = 0_u32;
    let mut advisory_count = 0_u32;
    let mut sorted_events: Vec<&RtViolationEvent> = Vec::with_capacity(events.len());

    for event in events {
        if event.callsite.trim().is_empty() {
            return Err(RtGuardError::EmptyCallsite);
        }
        let entry = counts_by_kind.entry(event.kind).or_insert(0);
        *entry = entry.saturating_add(1);
        match event.severity {
            RtViolationSeverity::Critical => {
                critical_count = critical_count.saturating_add(1);
            }
            RtViolationSeverity::Warning => {
                warning_count = warning_count.saturating_add(1);
            }
            RtViolationSeverity::Advisory => {
                advisory_count = advisory_count.saturating_add(1);
            }
        }
        sorted_events.push(event);
    }

    sorted_events.sort_by(|left, right| {
        left.callback_index
            .cmp(&right.callback_index)
            .then_with(|| left.offset_us.cmp(&right.offset_us))
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.severity.cmp(&right.severity))
            .then_with(|| left.byte_count.cmp(&right.byte_count))
            .then_with(|| left.callsite.cmp(&right.callsite))
    });

    if critical_count > 0 {
        blocking_reasons.push(format!(
            "实时音频线程存在 {critical_count} 起阻断级违规事件（零分配与锁自由门禁未通过）"
        ));
    }
    if warning_count > policy.max_warning_violations {
        blocking_reasons.push(format!(
            "实时音频线程警告级违规数量超限：{warning_count}（阻断上限 {}）",
            policy.max_warning_violations
        ));
    } else if warning_count > 0 {
        warning_reasons.push(format!("实时音频线程存在 {warning_count} 起警告级违规事件"));
    }

    let verdict = if !blocking_reasons.is_empty() {
        ThresholdVerdict::Block
    } else if !warning_reasons.is_empty() {
        ThresholdVerdict::Warn
    } else {
        ThresholdVerdict::Pass
    };

    let digest_hex = compute_audit_digest(trimmed_label, policy, timing, &sorted_events, verdict);

    Ok(RtGuardAuditReport {
        session_label: trimmed_label.to_owned(),
        policy,
        timing,
        total_violations: events.len(),
        critical_count,
        warning_count,
        advisory_count,
        counts_by_kind,
        blocking_reasons,
        warning_reasons,
        verdict,
        digest_hex,
    })
}

#[cfg(test)]
mod tests;
