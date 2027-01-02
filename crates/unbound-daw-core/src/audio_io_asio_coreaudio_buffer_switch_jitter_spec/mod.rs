use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;

const NS_PER_SECOND: u128 = 1_000_000_000;
const BPS_SCALE: u128 = 10_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MAX_WINDOW_CAPACITY: usize = 4_096;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AudioBackend {
    Asio,
    CoreAudio,
}

impl AudioBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Asio => "ASIO",
            Self::CoreAudio => "CoreAudio",
        }
    }

    pub fn supports_hot_buffer_switch(self) -> bool {
        match self {
            Self::Asio => false,
            Self::CoreAudio => true,
        }
    }

    pub fn min_recommended_buffer_frames(self) -> u32 {
        match self {
            Self::Asio => 64,
            Self::CoreAudio => 32,
        }
    }

    pub fn max_recommended_buffer_frames(self) -> u32 {
        match self {
            Self::Asio => 2_048,
            Self::CoreAudio => 1_024,
        }
    }

    pub fn typical_driver_overhead_frames(self) -> u32 {
        match self {
            Self::Asio => 64,
            Self::CoreAudio => 32,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum JitterSeverity {
    Normal,
    Elevated,
    Warning,
    Critical,
}

impl JitterSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "轻度波动",
            Self::Warning => "告警",
            Self::Critical => "严重超限",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AdaptiveAction {
    Hold,
    ShrinkOneStep,
    GrowOneStep,
    EmergencyGrowTwoSteps,
    EnterSafeFallback,
}

impl AdaptiveAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hold => "保持当前缓冲",
            Self::ShrinkOneStep => "下调一档缓冲",
            Self::GrowOneStep => "上调一档缓冲",
            Self::EmergencyGrowTwoSteps => "紧急上调两档缓冲",
            Self::EnterSafeFallback => "切换至安全兜底缓冲",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BufferSwitchError {
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    UnsupportedBufferStep(u32),
    InvalidCallbackDurationNs(u64),
    InvalidIntervalNs(u64),
    EmptyBufferLadder,
    InvalidThresholdOrder,
    InvalidWindowCapacity(usize),
    WindowEmpty,
    DuplicateOrRegressedSequence { previous: u64, incoming: u64 },
}

impl fmt::Display for BufferSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBufferSize(frames) => {
                write!(
                    f,
                    "缓冲帧数 {frames} 无效，须在 {MIN_BUFFER_FRAMES}..={MAX_BUFFER_FRAMES} 之间且为 2 的幂"
                )
            }
            Self::UnsupportedBufferStep(frames) => {
                write!(f, "初始缓冲帧数 {frames} 不在配置的缓冲阶梯列表中")
            }
            Self::InvalidCallbackDurationNs(ns) => {
                write!(f, "回调执行耗时 {ns} ns 异常，不允许超过 60 秒")
            }
            Self::InvalidIntervalNs(ns) => {
                write!(f, "回调切换间隔 {ns} ns 无效，必须大于 0 且不超过 60 秒")
            }
            Self::EmptyBufferLadder => write!(f, "缓冲阶梯列表不能为空"),
            Self::InvalidThresholdOrder => {
                write!(
                    f,
                    "抖动或负载阈值顺序非法，必须满足严格递增关系且不超过 10000 基点"
                )
            }
            Self::InvalidWindowCapacity(cap) => {
                write!(
                    f,
                    "滑动窗口容量 {cap} 超出有效范围（4..={MAX_WINDOW_CAPACITY}）"
                )
            }
            Self::WindowEmpty => write!(f, "当前滑动窗口尚无采样记录，无法计算抖动快照"),
            Self::DuplicateOrRegressedSequence { previous, incoming } => {
                write!(
                    f,
                    "回调序号未严格递增：上一序号 {previous}，收到序号 {incoming}"
                )
            }
        }
    }
}

impl Error for BufferSwitchError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JitterThresholds {
    pub elevated_ratio_bps: u32,
    pub warning_ratio_bps: u32,
    pub critical_ratio_bps: u32,
    pub max_callback_load_bps: u32,
    pub critical_load_bps: u32,
    pub max_drift_ppm_x10: u32,
    pub grow_consecutive_breaches: u32,
    pub shrink_stable_callbacks: u32,
    pub cooldown_callbacks: u32,
}

impl JitterThresholds {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        elevated_ratio_bps: u32,
        warning_ratio_bps: u32,
        critical_ratio_bps: u32,
        max_callback_load_bps: u32,
        critical_load_bps: u32,
        max_drift_ppm_x10: u32,
        grow_consecutive_breaches: u32,
        shrink_stable_callbacks: u32,
        cooldown_callbacks: u32,
    ) -> Result<Self, BufferSwitchError> {
        let candidate = Self {
            elevated_ratio_bps,
            warning_ratio_bps,
            critical_ratio_bps,
            max_callback_load_bps,
            critical_load_bps,
            max_drift_ppm_x10,
            grow_consecutive_breaches,
            shrink_stable_callbacks,
            cooldown_callbacks,
        };
        candidate.validate()?;
        Ok(candidate)
    }

    pub fn default_for_backend(backend: AudioBackend) -> Self {
        match backend {
            AudioBackend::Asio => Self {
                elevated_ratio_bps: 1_200,
                warning_ratio_bps: 2_500,
                critical_ratio_bps: 4_500,
                max_callback_load_bps: 7_500,
                critical_load_bps: 9_000,
                max_drift_ppm_x10: 500,
                grow_consecutive_breaches: 3,
                shrink_stable_callbacks: 32,
                cooldown_callbacks: 8,
            },
            AudioBackend::CoreAudio => Self {
                elevated_ratio_bps: 1_000,
                warning_ratio_bps: 2_200,
                critical_ratio_bps: 4_000,
                max_callback_load_bps: 7_200,
                critical_load_bps: 8_800,
                max_drift_ppm_x10: 350,
                grow_consecutive_breaches: 3,
                shrink_stable_callbacks: 24,
                cooldown_callbacks: 6,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BufferSwitchError> {
        if self.elevated_ratio_bps == 0
            || self.elevated_ratio_bps >= self.warning_ratio_bps
            || self.warning_ratio_bps >= self.critical_ratio_bps
            || self.critical_ratio_bps > 10_000
        {
            return Err(BufferSwitchError::InvalidThresholdOrder);
        }
        if self.max_callback_load_bps == 0
            || self.max_callback_load_bps >= self.critical_load_bps
            || self.critical_load_bps > 10_000
        {
            return Err(BufferSwitchError::InvalidThresholdOrder);
        }
        if self.grow_consecutive_breaches == 0 || self.shrink_stable_callbacks == 0 {
            return Err(BufferSwitchError::InvalidThresholdOrder);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BufferSwitchConfig {
    pub backend: AudioBackend,
    pub sample_rate_hz: u32,
    pub buffer_ladder: Vec<u32>,
    pub initial_buffer_frames: u32,
    pub window_capacity: usize,
    pub thresholds: JitterThresholds,
}

impl BufferSwitchConfig {
    pub fn default_config(
        backend: AudioBackend,
        sample_rate_hz: u32,
    ) -> Result<Self, BufferSwitchError> {
        let ladder = match backend {
            AudioBackend::Asio => vec![64, 128, 256, 512, 1_024, 2_048],
            AudioBackend::CoreAudio => vec![32, 64, 128, 256, 512, 1_024],
        };
        let initial = match backend {
            AudioBackend::Asio => 128,
            AudioBackend::CoreAudio => 64,
        };
        let config = Self {
            backend,
            sample_rate_hz,
            buffer_ladder: ladder,
            initial_buffer_frames: initial,
            window_capacity: 64,
            thresholds: JitterThresholds::default_for_backend(backend),
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), BufferSwitchError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.buffer_ladder.is_empty() {
            return Err(BufferSwitchError::EmptyBufferLadder);
        }
        for &frames in &self.buffer_ladder {
            validate_buffer_size(frames)?;
        }
        let allowed = allowed_buffer_set(&self.buffer_ladder);
        if !allowed.contains(&self.initial_buffer_frames) {
            return Err(BufferSwitchError::UnsupportedBufferStep(
                self.initial_buffer_frames,
            ));
        }
        if !(4..=MAX_WINDOW_CAPACITY).contains(&self.window_capacity) {
            return Err(BufferSwitchError::InvalidWindowCapacity(
                self.window_capacity,
            ));
        }
        self.thresholds.validate()?;
        Ok(())
    }

    pub fn normalized_ladder(&self) -> Vec<u32> {
        let allowed = allowed_buffer_set(&self.buffer_ladder);
        allowed.into_iter().collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CallbackSwitchSample {
    pub sequence: u64,
    pub interval_ns: u64,
    pub callback_work_ns: u64,
    pub underrun: bool,
    pub overrun: bool,
    pub clock_drift_ppm_x10: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JitterSnapshot {
    pub backend: AudioBackend,
    pub sample_rate_hz: u32,
    pub active_buffer_frames: u32,
    pub nominal_period_ns: u64,
    pub sample_count: usize,
    pub mean_abs_jitter_ns: u64,
    pub max_abs_jitter_ns: u64,
    pub p95_abs_jitter_ns: u64,
    pub p99_abs_jitter_ns: u64,
    pub mean_load_bps: u32,
    pub max_load_bps: u32,
    pub jitter_ratio_p99_bps: u32,
    pub xrun_count: u64,
    pub max_abs_drift_ppm_x10: u32,
    pub severity: JitterSeverity,
    pub recommended_action: AdaptiveAction,
    pub recommended_buffer_frames: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwitchDecision {
    pub sequence: u64,
    pub severity: JitterSeverity,
    pub action: AdaptiveAction,
    pub previous_buffer_frames: u32,
    pub next_buffer_frames: u32,
    pub reason: String,
    pub applied_switch: bool,
}

pub struct BufferSwitchMonitor {
    backend: AudioBackend,
    sample_rate_hz: u32,
    ladder: Vec<u32>,
    active_index: usize,
    window_capacity: usize,
    thresholds: JitterThresholds,
    window: VecDeque<CallbackSwitchSample>,
    last_sequence: Option<u64>,
    consecutive_breaches: u32,
    stable_callbacks: u32,
    cooldown_remaining: u32,
    total_callbacks: u64,
    total_xruns: u64,
    buffer_residency_counts: BTreeMap<u32, u64>,
    severity_counts: BTreeMap<JitterSeverity, u64>,
}

impl BufferSwitchMonitor {
    pub fn new(config: BufferSwitchConfig) -> Result<Self, BufferSwitchError> {
        config.validate()?;
        let ladder = config.normalized_ladder();
        let active_index = ladder
            .iter()
            .position(|&step| step == config.initial_buffer_frames)
            .ok_or(BufferSwitchError::UnsupportedBufferStep(
                config.initial_buffer_frames,
            ))?;
        let mut buffer_residency_counts = BTreeMap::new();
        for &step in &ladder {
            buffer_residency_counts.insert(step, 0);
        }
        let mut severity_counts = BTreeMap::new();
        severity_counts.insert(JitterSeverity::Normal, 0);
        severity_counts.insert(JitterSeverity::Elevated, 0);
        severity_counts.insert(JitterSeverity::Warning, 0);
        severity_counts.insert(JitterSeverity::Critical, 0);

        Ok(Self {
            backend: config.backend,
            sample_rate_hz: config.sample_rate_hz,
            ladder,
            active_index,
            window_capacity: config.window_capacity,
            thresholds: config.thresholds,
            window: VecDeque::with_capacity(config.window_capacity),
            last_sequence: None,
            consecutive_breaches: 0,
            stable_callbacks: 0,
            cooldown_remaining: 0,
            total_callbacks: 0,
            total_xruns: 0,
            buffer_residency_counts,
            severity_counts,
        })
    }

    pub fn active_buffer_frames(&self) -> u32 {
        self.ladder[self.active_index]
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn backend(&self) -> AudioBackend {
        self.backend
    }

    pub fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub fn total_xruns(&self) -> u64 {
        self.total_xruns
    }

    pub fn buffer_residency_counts(&self) -> &BTreeMap<u32, u64> {
        &self.buffer_residency_counts
    }

    pub fn severity_counts(&self) -> &BTreeMap<JitterSeverity, u64> {
        &self.severity_counts
    }

    pub fn estimated_roundtrip_latency_us(&self) -> u64 {
        let total_frames = u128::from(self.active_buffer_frames())
            .saturating_mul(2)
            .saturating_add(u128::from(self.backend.typical_driver_overhead_frames()));
        let denom = u128::from(self.sample_rate_hz.max(1));
        let micros = total_frames.saturating_mul(1_000_000) / denom;
        match u64::try_from(micros) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        }
    }

    pub fn reset_window(&mut self) {
        self.window.clear();
        self.consecutive_breaches = 0;
        self.stable_callbacks = 0;
        self.cooldown_remaining = 0;
    }

    pub fn reconfigure_sample_rate(
        &mut self,
        sample_rate_hz: u32,
    ) -> Result<(), BufferSwitchError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.reset_window();
        Ok(())
    }

    pub fn record_sample(
        &mut self,
        sample: CallbackSwitchSample,
    ) -> Result<SwitchDecision, BufferSwitchError> {
        const MAX_REASONABLE_NS: u64 = 60_000_000_000;
        if sample.interval_ns == 0 || sample.interval_ns > MAX_REASONABLE_NS {
            return Err(BufferSwitchError::InvalidIntervalNs(sample.interval_ns));
        }
        if sample.callback_work_ns > MAX_REASONABLE_NS {
            return Err(BufferSwitchError::InvalidCallbackDurationNs(
                sample.callback_work_ns,
            ));
        }
        if let Some(previous) = self.last_sequence
            && sample.sequence <= previous
        {
            return Err(BufferSwitchError::DuplicateOrRegressedSequence {
                previous,
                incoming: sample.sequence,
            });
        }

        let previous_frames = self.active_buffer_frames();
        let nominal_ns = nominal_period_ns(self.sample_rate_hz, previous_frames)?;
        let abs_jitter_ns = compute_abs_jitter_ns(sample.interval_ns, nominal_ns);
        let jitter_ratio_bps = compute_ratio_bps(abs_jitter_ns, nominal_ns);
        let load_bps = compute_ratio_bps(sample.callback_work_ns, nominal_ns);
        let abs_drift = sample.clock_drift_ppm_x10.unsigned_abs();
        let is_xrun = sample.underrun || sample.overrun;

        let severity = classify_severity(
            jitter_ratio_bps,
            load_bps,
            abs_drift,
            is_xrun,
            &self.thresholds,
        );

        self.last_sequence = Some(sample.sequence);
        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if is_xrun {
            self.total_xruns = self.total_xruns.saturating_add(1);
        }
        if let Some(count) = self.buffer_residency_counts.get_mut(&previous_frames) {
            *count = count.saturating_add(1);
        }
        if let Some(count) = self.severity_counts.get_mut(&severity) {
            *count = count.saturating_add(1);
        }

        if self.window.len() == self.window_capacity {
            self.window.pop_front();
        }
        self.window.push_back(sample);

        match severity {
            JitterSeverity::Normal => {
                self.consecutive_breaches = 0;
                self.stable_callbacks = self.stable_callbacks.saturating_add(1);
            }
            JitterSeverity::Elevated => {
                self.consecutive_breaches = 0;
                self.stable_callbacks = 0;
            }
            JitterSeverity::Warning | JitterSeverity::Critical => {
                self.consecutive_breaches = self.consecutive_breaches.saturating_add(1);
                self.stable_callbacks = 0;
            }
        }

        let (action, next_index, reason) = self.decide_action(severity, is_xrun, load_bps);
        let applied_switch = next_index != self.active_index;
        if applied_switch {
            self.active_index = next_index;
            self.consecutive_breaches = 0;
            self.stable_callbacks = 0;
            self.cooldown_remaining = self.thresholds.cooldown_callbacks;
        } else if self.cooldown_remaining > 0 {
            self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
        }

        Ok(SwitchDecision {
            sequence: sample.sequence,
            severity,
            action,
            previous_buffer_frames: previous_frames,
            next_buffer_frames: self.ladder[next_index],
            reason,
            applied_switch,
        })
    }

    pub fn snapshot(&self) -> Result<JitterSnapshot, BufferSwitchError> {
        if self.window.is_empty() {
            return Err(BufferSwitchError::WindowEmpty);
        }
        let active_frames = self.active_buffer_frames();
        let nominal_ns = nominal_period_ns(self.sample_rate_hz, active_frames)?;

        let mut jitters = Vec::with_capacity(self.window.len());
        let mut jitter_sum: u128 = 0;
        let mut load_sum: u128 = 0;
        let mut max_load_bps: u32 = 0;
        let mut xrun_count: u64 = 0;
        let mut max_abs_drift: u32 = 0;

        for item in &self.window {
            let jitter = compute_abs_jitter_ns(item.interval_ns, nominal_ns);
            jitters.push(jitter);
            jitter_sum = jitter_sum.saturating_add(u128::from(jitter));

            let load = compute_ratio_bps(item.callback_work_ns, nominal_ns);
            load_sum = load_sum.saturating_add(u128::from(load));
            if load > max_load_bps {
                max_load_bps = load;
            }
            if item.underrun || item.overrun {
                xrun_count = xrun_count.saturating_add(1);
            }
            let drift = item.clock_drift_ppm_x10.unsigned_abs();
            if drift > max_abs_drift {
                max_abs_drift = drift;
            }
        }

        jitters.sort_unstable();
        let count_u128 = u128::from(jitters.len() as u64);
        let mean_abs_jitter_ns = match u64::try_from(jitter_sum / count_u128) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        let mean_load_bps = match u32::try_from(load_sum / count_u128) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        let max_abs_jitter_ns = match jitters.last().copied() {
            Some(v) => v,
            None => 0,
        };
        let p95_abs_jitter_ns = percentile_sorted_u64(&jitters, 95, 100);
        let p99_abs_jitter_ns = percentile_sorted_u64(&jitters, 99, 100);
        let jitter_ratio_p99_bps = compute_ratio_bps(p99_abs_jitter_ns, nominal_ns);

        let severity = classify_severity(
            jitter_ratio_p99_bps,
            max_load_bps,
            max_abs_drift,
            xrun_count > 0,
            &self.thresholds,
        );
        let (recommended_action, recommended_index) = match severity {
            JitterSeverity::Critical if xrun_count >= 2 => (
                AdaptiveAction::EnterSafeFallback,
                self.ladder.len().saturating_sub(1),
            ),
            JitterSeverity::Critical => (
                AdaptiveAction::EmergencyGrowTwoSteps,
                self.active_index
                    .saturating_add(2)
                    .min(self.ladder.len().saturating_sub(1)),
            ),
            JitterSeverity::Warning => (
                AdaptiveAction::GrowOneStep,
                self.active_index
                    .saturating_add(1)
                    .min(self.ladder.len().saturating_sub(1)),
            ),
            JitterSeverity::Normal
                if self.active_index > 0
                    && self.stable_callbacks >= self.thresholds.shrink_stable_callbacks =>
            {
                (
                    AdaptiveAction::ShrinkOneStep,
                    self.active_index.saturating_sub(1),
                )
            }
            _ => (AdaptiveAction::Hold, self.active_index),
        };

        Ok(JitterSnapshot {
            backend: self.backend,
            sample_rate_hz: self.sample_rate_hz,
            active_buffer_frames: active_frames,
            nominal_period_ns: nominal_ns,
            sample_count: jitters.len(),
            mean_abs_jitter_ns,
            max_abs_jitter_ns,
            p95_abs_jitter_ns,
            p99_abs_jitter_ns,
            mean_load_bps,
            max_load_bps,
            jitter_ratio_p99_bps,
            xrun_count,
            max_abs_drift_ppm_x10: max_abs_drift,
            severity,
            recommended_action,
            recommended_buffer_frames: self.ladder[recommended_index],
        })
    }

    fn decide_action(
        &self,
        severity: JitterSeverity,
        is_xrun: bool,
        load_bps: u32,
    ) -> (AdaptiveAction, usize, String) {
        let max_index = self.ladder.len().saturating_sub(1);
        if severity == JitterSeverity::Critical {
            let window_xruns = self
                .window
                .iter()
                .filter(|item| item.underrun || item.overrun)
                .count();
            if is_xrun && window_xruns >= 2 {
                return (
                    AdaptiveAction::EnterSafeFallback,
                    max_index,
                    String::from(
                        "连续发生音频缺口或溢出且处于严重超限状态，立即切换至最大安全缓冲",
                    ),
                );
            }
            let target = self.active_index.saturating_add(2).min(max_index);
            if target != self.active_index {
                return (
                    AdaptiveAction::EmergencyGrowTwoSteps,
                    target,
                    format!(
                        "严重抖动或负载超限（负载 {load_bps} 基点），紧急上调两档缓冲以保护实时回调"
                    ),
                );
            }
            return (
                AdaptiveAction::Hold,
                self.active_index,
                String::from("已处于最大缓冲档位，保持当前配置并持续告警"),
            );
        }

        if self.cooldown_remaining > 0 {
            return (
                AdaptiveAction::Hold,
                self.active_index,
                format!(
                    "处于切换冷却期（剩余 {} 次回调），暂缓再次调整缓冲",
                    self.cooldown_remaining
                ),
            );
        }

        if severity == JitterSeverity::Warning
            && self.consecutive_breaches >= self.thresholds.grow_consecutive_breaches
        {
            let target = self.active_index.saturating_add(1).min(max_index);
            if target != self.active_index {
                return (
                    AdaptiveAction::GrowOneStep,
                    target,
                    format!(
                        "连续 {} 次回调达到告警阈值，主动上调一档缓冲以降低丢帧风险",
                        self.consecutive_breaches
                    ),
                );
            }
            return (
                AdaptiveAction::Hold,
                self.active_index,
                String::from("连续告警但已达最高缓冲档位，维持当前配置"),
            );
        }

        if severity == JitterSeverity::Normal
            && self.active_index > 0
            && self.stable_callbacks >= self.thresholds.shrink_stable_callbacks
        {
            let target = self.active_index.saturating_sub(1);
            return (
                AdaptiveAction::ShrinkOneStep,
                target,
                format!(
                    "连续 {} 次回调保持正常且余量充足，下调一档缓冲以降低端到端延迟",
                    self.stable_callbacks
                ),
            );
        }

        let reason = match severity {
            JitterSeverity::Normal => String::from("回调切换稳定，保持当前缓冲档位"),
            JitterSeverity::Elevated => String::from("检测到轻度回调波动，维持缓冲并重置稳定计数"),
            JitterSeverity::Warning => String::from("检测到单次告警抖动，继续观察是否连续超限"),
            JitterSeverity::Critical => String::from("已达最高缓冲上限"),
        };
        (AdaptiveAction::Hold, self.active_index, reason)
    }
}

pub fn nominal_period_ns(
    sample_rate_hz: u32,
    buffer_frames: u32,
) -> Result<u64, BufferSwitchError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_buffer_size(buffer_frames)?;
    let nanos =
        u128::from(buffer_frames).saturating_mul(NS_PER_SECOND) / u128::from(sample_rate_hz);
    Ok(match u64::try_from(nanos) {
        Ok(v) => v.max(1),
        Err(_) => u64::MAX,
    })
}

pub fn compute_abs_jitter_ns(interval_ns: u64, nominal_period_ns: u64) -> u64 {
    interval_ns.abs_diff(nominal_period_ns)
}

pub fn compute_ratio_bps(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return u32::MAX;
    }
    let scaled = u128::from(numerator).saturating_mul(BPS_SCALE) / u128::from(denominator);
    match u32::try_from(scaled) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

pub fn percentile_sorted_u64(sorted: &[u64], numerator: u64, denominator: u64) -> u64 {
    if sorted.is_empty() || denominator == 0 {
        return 0;
    }
    let len = sorted.len() as u128;
    let rank = len
        .saturating_mul(u128::from(numerator))
        .div_ceil(u128::from(denominator));
    let index = match usize::try_from(rank.saturating_sub(1)) {
        Ok(v) => v,
        Err(_) => sorted.len().saturating_sub(1),
    };
    sorted[index.min(sorted.len().saturating_sub(1))]
}

pub fn allowed_buffer_set(ladder: &[u32]) -> BTreeSet<u32> {
    ladder.iter().copied().collect()
}

pub fn classify_severity(
    jitter_ratio_bps: u32,
    load_bps: u32,
    abs_drift_ppm_x10: u32,
    is_xrun: bool,
    thresholds: &JitterThresholds,
) -> JitterSeverity {
    if is_xrun
        || jitter_ratio_bps >= thresholds.critical_ratio_bps
        || load_bps >= thresholds.critical_load_bps
    {
        return JitterSeverity::Critical;
    }
    if jitter_ratio_bps >= thresholds.warning_ratio_bps
        || load_bps >= thresholds.max_callback_load_bps
        || abs_drift_ppm_x10 >= thresholds.max_drift_ppm_x10
    {
        return JitterSeverity::Warning;
    }
    if jitter_ratio_bps >= thresholds.elevated_ratio_bps {
        return JitterSeverity::Elevated;
    }
    JitterSeverity::Normal
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), BufferSwitchError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BufferSwitchError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn validate_buffer_size(buffer_frames: u32) -> Result<(), BufferSwitchError> {
    if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_frames)
        || !buffer_frames.is_power_of_two()
    {
        return Err(BufferSwitchError::InvalidBufferSize(buffer_frames));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
