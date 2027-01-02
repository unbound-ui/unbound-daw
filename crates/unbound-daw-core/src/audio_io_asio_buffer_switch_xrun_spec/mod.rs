use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::ops::Bound;

const NANOS_PER_SECOND: u64 = 1_000_000_000;
const NANOS_PER_MILLI: u64 = 1_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const BPS_SCALE: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsioBufferSwitchError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferSize {
        buffer_size_frames: u32,
    },
    InvalidBufferIndex {
        raw_index: u8,
    },
    InvalidConfig {
        reason: String,
    },
    InvalidStateTransition {
        from: AsioDriverState,
        to: AsioDriverState,
    },
    RealtimeThreadResetForbidden {
        operation: String,
    },
    NoCompatibleBufferSize {
        target_frames: u32,
    },
    OscillationGuardActive {
        remaining_ms: u64,
    },
    MonotonicityViolation {
        detail: String,
    },
}

impl fmt::Display for AsioBufferSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use AsioBufferSwitchError::*;
        match self {
            InvalidSampleRate { sample_rate_hz: s } => write!(f, "采样率 {} Hz 超出允许范围", s),
            InvalidBufferSize {
                buffer_size_frames: b,
            } => write!(f, "缓冲帧数 {} 超出允许范围", b),
            InvalidBufferIndex { raw_index: i } => {
                write!(f, "非法的 ASIO 双缓冲索引 {}，仅允许 0 或 1", i)
            }
            InvalidConfig { reason: r } => write!(f, "配置无效：{}", r),
            InvalidStateTransition { from, to } => {
                write!(f, "禁止状态切换：{} -> {}", from.label_zh(), to.label_zh())
            }
            RealtimeThreadResetForbidden { operation: o } => {
                write!(f, "禁止在实时线程执行「{}」", o)
            }
            NoCompatibleBufferSize { target_frames: t } => {
                write!(f, "无兼容 {} 帧的合法缓冲尺寸", t)
            }
            OscillationGuardActive { remaining_ms: m } => write!(f, "防振荡冷却剩余 {} 毫秒", m),
            MonotonicityViolation { detail: d } => write!(f, "单调性违背：{}", d),
        }
    }
}

impl Error for AsioBufferSwitchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioBufferIndex {
    BufferA,
    BufferB,
}

impl AsioBufferIndex {
    pub fn from_u8(raw_index: u8) -> Result<Self, AsioBufferSwitchError> {
        match raw_index {
            0 => Ok(Self::BufferA),
            1 => Ok(Self::BufferB),
            other => Err(AsioBufferSwitchError::InvalidBufferIndex { raw_index: other }),
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::BufferA => Self::BufferB,
            Self::BufferB => Self::BufferA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum AsioDriverState {
    #[default]
    Unloaded,
    Initialized,
    Prepared,
    Running,
    FadingOutForReset,
    Resetting,
    FadingInAfterReset,
    Faulted,
}

impl AsioDriverState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unloaded => "未加载",
            Self::Initialized => "已初始化",
            Self::Prepared => "已预分配缓冲",
            Self::Running => "实时运行中",
            Self::FadingOutForReset => "重置前淡出中",
            Self::Resetting => "异步重置中",
            Self::FadingInAfterReset => "重置后淡入中",
            Self::Faulted => "故障熔断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferSwitchInput {
    pub buffer_index: AsioBufferIndex,
    pub direct_process: bool,
    pub sample_position: u64,
    pub system_time_ns: u64,
    pub callback_duration_ns: u64,
    pub output_ready_signaled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferFlipAnomaly {
    DuplicateIndex,
    SamplePositionGap,
    SamplePositionShortStep,
    ExcessivePeriodJitter,
    MissingOutputReadySignal,
    NonDirectProcessFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferFlipEvaluation {
    pub index_flipped_properly: bool,
    pub sample_step_delta_frames: i64,
    pub anomalies: BTreeSet<BufferFlipAnomaly>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleBufferContractReport {
    pub total_switches: u64,
    pub valid_flips: u64,
    pub duplicate_index_count: u64,
    pub max_period_jitter_ns: u64,
}

#[derive(Debug, Clone, Default)]
pub struct DoubleBufferFlipContract {
    sample_rate_hz: u32,
    buffer_size_frames: u32,
    output_ready_expected: bool,
    max_allowed_jitter_bps: u32,
    last_index: Option<AsioBufferIndex>,
    last_sample_position: Option<u64>,
    last_system_time_ns: Option<u64>,
    total_switches: u64,
    valid_flips: u64,
    max_period_jitter_ns: u64,
    anomaly_counts: BTreeMap<BufferFlipAnomaly, u64>,
}

impl DoubleBufferFlipContract {
    pub fn new(
        sr: u32,
        buf: u32,
        ready: bool,
        jitter_bps: u32,
    ) -> Result<Self, AsioBufferSwitchError> {
        validate_audio_params(sr, buf)?;
        if jitter_bps == 0 || jitter_bps > BPS_SCALE {
            return Err(invalid_cfg("周期抖动容限万分比必须位于 (0, 10000]"));
        }
        Ok(Self {
            sample_rate_hz: sr,
            buffer_size_frames: buf,
            output_ready_expected: ready,
            max_allowed_jitter_bps: jitter_bps,
            ..Self::default()
        })
    }

    pub fn nominal_period_ns(&self) -> u64 {
        compute_nominal_period_ns(self.sample_rate_hz, self.buffer_size_frames)
    }

    pub fn reconfigure(
        &mut self,
        sr: u32,
        buf: u32,
        ready: bool,
    ) -> Result<(), AsioBufferSwitchError> {
        validate_audio_params(sr, buf)?;
        self.sample_rate_hz = sr;
        self.buffer_size_frames = buf;
        self.output_ready_expected = ready;
        self.reset_stream_cursor();
        Ok(())
    }

    pub fn reset_stream_cursor(&mut self) {
        self.last_index = None;
        self.last_sample_position = None;
        self.last_system_time_ns = None;
    }

    pub fn evaluate_switch(
        &mut self,
        input: &DoubleBufferSwitchInput,
    ) -> Result<DoubleBufferFlipEvaluation, AsioBufferSwitchError> {
        use BufferFlipAnomaly::*;
        let (t, pos) = (input.system_time_ns, input.sample_position);
        if let Some(prev) = self.last_system_time_ns
            && t < prev
        {
            return Err(AsioBufferSwitchError::MonotonicityViolation {
                detail: format!("时间戳倒退 {} < {}", t, prev),
            });
        }
        if let Some(prev) = self.last_sample_position
            && pos < prev
        {
            return Err(AsioBufferSwitchError::MonotonicityViolation {
                detail: format!("采样位置倒退 {} < {}", pos, prev),
            });
        }

        let mut anomalies = BTreeSet::new();
        let flipped =
            self.last_index.map_or(input.buffer_index, |p| p.opposite()) == input.buffer_index;
        if !flipped {
            anomalies.insert(DuplicateIndex);
        }

        let nominal = self.nominal_period_ns();
        let max_j =
            nominal.saturating_mul(u64::from(self.max_allowed_jitter_bps)) / u64::from(BPS_SCALE);
        if let Some(prev) = self.last_system_time_ns {
            let j = t.saturating_sub(prev).abs_diff(nominal);
            if j > max_j {
                anomalies.insert(ExcessivePeriodJitter);
            }
            self.max_period_jitter_ns = self.max_period_jitter_ns.max(j);
        }

        let sample_step_delta_frames = self.last_sample_position.map_or(0, |prev| {
            let (step, exp) = (pos.saturating_sub(prev), u64::from(self.buffer_size_frames));
            if step > exp {
                anomalies.insert(SamplePositionGap);
            } else if step < exp {
                anomalies.insert(SamplePositionShortStep);
            }
            (step as i128 - exp as i128).clamp(i64::MIN as i128, i64::MAX as i128) as i64
        });

        if self.output_ready_expected && !input.output_ready_signaled {
            anomalies.insert(MissingOutputReadySignal);
        }
        if !input.direct_process {
            anomalies.insert(NonDirectProcessFallback);
        }

        self.total_switches = self.total_switches.saturating_add(1);
        if flipped {
            self.valid_flips = self.valid_flips.saturating_add(1);
        }
        for a in &anomalies {
            *self.anomaly_counts.entry(*a).or_insert(0) += 1;
        }
        self.last_index = Some(input.buffer_index);
        self.last_sample_position = Some(pos);
        self.last_system_time_ns = Some(t);
        Ok(DoubleBufferFlipEvaluation {
            index_flipped_properly: flipped,
            sample_step_delta_frames,
            anomalies,
        })
    }

    pub fn report(&self) -> DoubleBufferContractReport {
        let dup = self
            .anomaly_counts
            .get(&BufferFlipAnomaly::DuplicateIndex)
            .copied()
            .unwrap_or(0);
        DoubleBufferContractReport {
            total_switches: self.total_switches,
            valid_flips: self.valid_flips,
            duplicate_index_count: dup,
            max_period_jitter_ns: self.max_period_jitter_ns,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallbackDeadlineTier {
    Nominal,
    Warning,
    Critical,
    OverrunDeadline,
    WatchdogStall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackTimeoutConfig {
    pub warning_bps: u32,
    pub critical_bps: u32,
    pub watchdog_multiplier_bps: u32,
    pub absolute_watchdog_ns: u64,
    pub rolling_window_size: usize,
}

impl Default for CallbackTimeoutConfig {
    fn default() -> Self {
        Self {
            warning_bps: 7_500,
            critical_bps: 9_000,
            watchdog_multiplier_bps: 30_000,
            absolute_watchdog_ns: 250_000_000,
            rolling_window_size: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackTimeoutVerdict {
    pub tier: CallbackDeadlineTier,
    pub consecutive_overruns: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackLatencyStats {
    pub sample_count: usize,
    pub p50_ns: u64,
    pub max_ns: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CallbackTimingMonitor {
    sample_rate_hz: u32,
    buffer_size_frames: u32,
    config: CallbackTimeoutConfig,
    durations_ns: VecDeque<u64>,
    consecutive_overruns: u32,
    max_observed_ns: u64,
}

impl CallbackTimingMonitor {
    pub fn new(
        sr: u32,
        buf: u32,
        config: CallbackTimeoutConfig,
    ) -> Result<Self, AsioBufferSwitchError> {
        validate_audio_params(sr, buf)?;
        if config.warning_bps == 0
            || config.warning_bps >= config.critical_bps
            || config.critical_bps >= BPS_SCALE
            || config.watchdog_multiplier_bps <= BPS_SCALE
            || config.absolute_watchdog_ns == 0
            || config.rolling_window_size == 0
        {
            return Err(invalid_cfg("回调超时阈值或统计窗口配置非法"));
        }
        Ok(Self {
            sample_rate_hz: sr,
            buffer_size_frames: buf,
            config,
            ..Self::default()
        })
    }

    pub fn reconfigure(&mut self, sr: u32, buf: u32) -> Result<(), AsioBufferSwitchError> {
        validate_audio_params(sr, buf)?;
        self.sample_rate_hz = sr;
        self.buffer_size_frames = buf;
        self.consecutive_overruns = 0;
        self.durations_ns.clear();
        Ok(())
    }

    pub fn record_callback(&mut self, duration_ns: u64) -> CallbackTimeoutVerdict {
        use CallbackDeadlineTier::*;
        let nominal = compute_nominal_period_ns(self.sample_rate_hz, self.buffer_size_frames);
        let scale = |bps: u32| nominal.saturating_mul(u64::from(bps)) / u64::from(BPS_SCALE);
        let wd = scale(self.config.watchdog_multiplier_bps).min(self.config.absolute_watchdog_ns);
        let tier = if duration_ns >= wd {
            WatchdogStall
        } else if duration_ns > nominal {
            OverrunDeadline
        } else if duration_ns >= scale(self.config.critical_bps) {
            Critical
        } else if duration_ns >= scale(self.config.warning_bps) {
            Warning
        } else {
            Nominal
        };
        let is_over = matches!(tier, OverrunDeadline | WatchdogStall);
        self.consecutive_overruns = if is_over {
            self.consecutive_overruns.saturating_add(1)
        } else {
            0
        };
        self.max_observed_ns = self.max_observed_ns.max(duration_ns);
        if self.durations_ns.len() >= self.config.rolling_window_size {
            self.durations_ns.pop_front();
        }
        self.durations_ns.push_back(duration_ns);
        CallbackTimeoutVerdict {
            tier,
            consecutive_overruns: self.consecutive_overruns,
        }
    }

    pub fn stats(&self) -> CallbackLatencyStats {
        let mut sorted: Vec<u64> = self.durations_ns.iter().copied().collect();
        sorted.sort_unstable();
        let last = sorted.last().copied().unwrap_or(0);
        CallbackLatencyStats {
            sample_count: sorted.len(),
            p50_ns: percentile_sorted(&sorted, 50),
            max_ns: last.max(self.max_observed_ns),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioLatencyInput {
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub driver_input_latency_frames: u32,
    pub driver_output_latency_frames: u32,
    pub adc_converter_extra_frames: u32,
    pub dac_converter_extra_frames: u32,
    pub safety_offset_frames: u32,
    pub plugin_delay_compensation_frames: u32,
    pub output_ready_supported: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioRoundTripLatencyBreakdown {
    pub output_ready_penalty_frames: u32,
    pub total_input_frames: u32,
    pub total_output_frames: u32,
    pub total_round_trip_frames: u32,
    pub total_round_trip_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitoringLatencyTier {
    UltraLowMonitoring,
    StandardMonitoring,
    NoticeableDelay,
    ExceedsRealtimeBudget,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioLatencyComplianceReport {
    pub breakdown: AsioRoundTripLatencyBreakdown,
    pub monitoring_tier: MonitoringLatencyTier,
    pub within_target_budget: bool,
    pub recommended_safety_offset_frames: u32,
    pub advisory_zh: String,
}

pub fn calculate_asio_round_trip_latency(
    i: &AsioLatencyInput,
) -> Result<AsioRoundTripLatencyBreakdown, AsioBufferSwitchError> {
    validate_audio_params(i.sample_rate_hz, i.buffer_size_frames)?;
    let penalty = if i.output_ready_supported {
        0
    } else {
        i.buffer_size_frames
    };
    let in_f = i
        .driver_input_latency_frames
        .saturating_add(i.adc_converter_extra_frames);
    let out_f = i
        .driver_output_latency_frames
        .saturating_add(i.dac_converter_extra_frames)
        .saturating_add(i.safety_offset_frames)
        .saturating_add(penalty);
    let rtl_f = in_f
        .saturating_add(out_f)
        .saturating_add(i.plugin_delay_compensation_frames);
    Ok(AsioRoundTripLatencyBreakdown {
        output_ready_penalty_frames: penalty,
        total_input_frames: in_f,
        total_output_frames: out_f,
        total_round_trip_frames: rtl_f,
        total_round_trip_ms: frames_to_ms(rtl_f, i.sample_rate_hz),
    })
}

pub fn evaluate_latency_compliance(
    input: &AsioLatencyInput,
    target_rtl_budget_ms: f64,
    observed_max_jitter_ns: u64,
) -> Result<AsioLatencyComplianceReport, AsioBufferSwitchError> {
    use MonitoringLatencyTier::*;
    let breakdown = calculate_asio_round_trip_latency(input)?;
    let ns_s = u128::from(NANOS_PER_SECOND);
    let jitter_f =
        ((u128::from(observed_max_jitter_ns) * u128::from(input.sample_rate_hz) + ns_s - 1) / ns_s)
            .min(u128::from(MAX_BUFFER_FRAMES)) as u32;
    let r = breakdown.total_round_trip_ms;
    let monitoring_tier = if r <= 7.0 {
        UltraLowMonitoring
    } else if r <= 12.0 {
        StandardMonitoring
    } else if r <= 20.0 {
        NoticeableDelay
    } else {
        ExceedsRealtimeBudget
    };
    let within = r <= target_rtl_budget_ms;
    let tag = if within { "满足" } else { "超出" };
    let advisory_zh = format!(
        "往返延迟 {:.2} 毫秒{}目标 {:.2} 毫秒",
        r, tag, target_rtl_budget_ms
    );
    Ok(AsioLatencyComplianceReport {
        breakdown,
        monitoring_tier,
        within_target_budget: within,
        recommended_safety_offset_frames: (jitter_f.saturating_mul(3) / 2).max(16),
        advisory_zh,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioSelectorEvent {
    ResetRequest,
    LatenciesChanged,
    ResyncRequest,
    BufferSizeChange,
    SampleRateDidChange,
    Overload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessResetConfig {
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub resync_escalation_threshold: u32,
    pub resync_escalation_window_ms: u64,
    pub max_audit_entries: usize,
}

impl Default for SeamlessResetConfig {
    fn default() -> Self {
        Self {
            fade_out_frames: 128,
            fade_in_frames: 128,
            resync_escalation_threshold: 3,
            resync_escalation_window_ms: 5_000,
            max_audit_entries: 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResetDirective {
    NoOp,
    RefreshLatenciesOnly,
    PerformResync,
    ScheduleAsyncSeamlessReset,
    ContinueFadeOut,
    ExecuteDriverRebuild,
    ContinueFadeIn,
    ResumeRunning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetTransitionOutcome {
    pub state: AsioDriverState,
    pub directive: ResetDirective,
    pub escalated_from_resync: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AsioResetStateMachine {
    state: AsioDriverState,
    config: SeamlessResetConfig,
    latency_dirty: bool,
    fade_remaining_frames: u32,
    resync_ts: VecDeque<u64>,
    completed_seamless_resets: u64,
}

impl AsioResetStateMachine {
    pub fn new(c: SeamlessResetConfig) -> Result<Self, AsioBufferSwitchError> {
        if c.fade_out_frames == 0
            || c.fade_in_frames == 0
            || c.resync_escalation_threshold == 0
            || c.resync_escalation_window_ms == 0
            || c.max_audit_entries == 0
        {
            return Err(invalid_cfg("无缝重置斜坡帧数与重同步升级参数必须均大于 0"));
        }
        Ok(Self {
            config: c,
            ..Self::default()
        })
    }

    pub fn state(&self) -> AsioDriverState {
        self.state
    }

    pub fn latency_dirty(&self) -> bool {
        self.latency_dirty
    }

    pub fn completed_seamless_resets(&self) -> u64 {
        self.completed_seamless_resets
    }

    pub fn acknowledge_latency_refresh(&mut self) {
        self.latency_dirty = false;
    }

    pub fn transition_lifecycle(
        &mut self,
        next: AsioDriverState,
    ) -> Result<(), AsioBufferSwitchError> {
        use AsioDriverState::*;
        let allowed = matches!(
            (self.state, next),
            (Unloaded, Initialized)
                | (Initialized, Prepared | Unloaded)
                | (Prepared, Running | Initialized)
                | (Running, Prepared)
                | (Faulted, Initialized)
                | (_, Faulted)
        );
        if !allowed {
            return Err(AsioBufferSwitchError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }

    pub fn on_selector_event(
        &mut self,
        event: AsioSelectorEvent,
        timestamp_ms: u64,
        _invoked_on_rt_thread: bool,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        use AsioSelectorEvent::*;
        use ResetDirective::*;
        let (directive, escalated) = match event {
            LatenciesChanged => {
                self.latency_dirty = true;
                (RefreshLatenciesOnly, false)
            }
            Overload => (NoOp, false),
            ResyncRequest => {
                let win = timestamp_ms.saturating_sub(self.config.resync_escalation_window_ms);
                while self.resync_ts.front().is_some_and(|&t| t < win) {
                    self.resync_ts.pop_front();
                }
                self.resync_ts.push_back(timestamp_ms);
                if self.resync_ts.len() as u32 >= self.config.resync_escalation_threshold {
                    self.enter_fade_out();
                    (ScheduleAsyncSeamlessReset, true)
                } else {
                    (PerformResync, false)
                }
            }
            ResetRequest | BufferSizeChange | SampleRateDidChange => {
                self.latency_dirty = true;
                self.enter_fade_out();
                (ScheduleAsyncSeamlessReset, false)
            }
        };
        Ok(ResetTransitionOutcome {
            state: self.state,
            directive,
            escalated_from_resync: escalated,
        })
    }

    pub fn advance_fade_out_block(
        &mut self,
        frames: u32,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        self.advance_fade(frames, false)
    }

    pub fn execute_control_thread_rebuild(
        &mut self,
        invoked_on_rt_thread: bool,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        if invoked_on_rt_thread {
            return Err(AsioBufferSwitchError::RealtimeThreadResetForbidden {
                operation: String::from("ASIO 驱动停止与缓冲重建"),
            });
        }
        if self.state != AsioDriverState::Resetting {
            return Err(AsioBufferSwitchError::InvalidStateTransition {
                from: self.state,
                to: AsioDriverState::FadingInAfterReset,
            });
        }
        self.latency_dirty = false;
        self.resync_ts.clear();
        self.state = AsioDriverState::FadingInAfterReset;
        self.fade_remaining_frames = self.config.fade_in_frames;
        Ok(ResetTransitionOutcome {
            state: self.state,
            directive: ResetDirective::ContinueFadeIn,
            escalated_from_resync: false,
        })
    }

    pub fn advance_fade_in_block(
        &mut self,
        frames: u32,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        self.advance_fade(frames, true)
    }

    fn advance_fade(
        &mut self,
        frames: u32,
        is_in: bool,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        use AsioDriverState::*;
        use ResetDirective::*;
        let (exp, next, prog, done) = if is_in {
            (FadingInAfterReset, Running, ContinueFadeIn, ResumeRunning)
        } else {
            (
                FadingOutForReset,
                Resetting,
                ContinueFadeOut,
                ExecuteDriverRebuild,
            )
        };
        if self.state != exp {
            return Err(AsioBufferSwitchError::InvalidStateTransition {
                from: self.state,
                to: next,
            });
        }
        self.fade_remaining_frames = self.fade_remaining_frames.saturating_sub(frames);
        let directive = if self.fade_remaining_frames == 0 {
            self.state = next;
            if is_in {
                self.completed_seamless_resets = self.completed_seamless_resets.saturating_add(1);
            }
            done
        } else {
            prog
        };
        Ok(ResetTransitionOutcome {
            state: self.state,
            directive,
            escalated_from_resync: false,
        })
    }

    fn enter_fade_out(&mut self) {
        if self.state == AsioDriverState::Running {
            self.state = AsioDriverState::FadingOutForReset;
            self.fade_remaining_frames = self.config.fade_out_frames;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunSeverity {
    MinorJitter,
    SoftUnderrun,
    HardDropout,
    FatalStall,
}

impl XrunSeverity {
    pub fn weight_points(self) -> u32 {
        match self {
            Self::MinorJitter => 1,
            Self::SoftUnderrun => 3,
            Self::HardDropout => 8,
            Self::FatalStall => 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XrunCause {
    CallbackOverrun,
    WatchdogTimeout,
    DuplicateBufferIndex,
    SamplePositionDiscontinuity,
    DriverOverloadSignal,
    PeriodJitterSpike,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunEvent {
    pub timestamp_ms: u64,
    pub severity: XrunSeverity,
    pub cause: XrunCause,
    pub dropped_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XrunBackoffPolicy {
    pub resync_streak_threshold: u32,
    pub step_up_streak_threshold: u32,
    pub sliding_window_ms: u64,
    pub sliding_window_step_up_score: u32,
    pub base_cooldown_ms: u64,
    pub max_cooldown_ms: u64,
    pub max_self_heal_attempts: u32,
    pub recovery_stable_callbacks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SelfHealingAction {
    MonitorOnly,
    RequestResync,
    StepUpBufferAndReset,
    CooldownHold,
    TripFaultCircuitBreaker,
    ProbeStepDownBuffer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunBackoffDecision {
    pub action: SelfHealingAction,
    pub backoff_cooldown_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XrunSummaryReport {
    pub total_xruns: u64,
    pub total_dropped_frames: u64,
    pub consecutive_xruns: u32,
    pub counts_by_severity: BTreeMap<XrunSeverity, u64>,
}

#[derive(Debug, Clone, Default)]
pub struct XrunBackoffTracker {
    policy: XrunBackoffPolicy,
    counts_by_severity: BTreeMap<XrunSeverity, u64>,
    recent_events: VecDeque<XrunEvent>,
    total_xruns: u64,
    total_dropped_frames: u64,
    consecutive_xruns: u32,
    stable_callbacks: u64,
    heal_attempts_used: u32,
    next_allowed_heal_ms: u64,
}

impl XrunBackoffTracker {
    pub fn new(p: XrunBackoffPolicy) -> Result<Self, AsioBufferSwitchError> {
        if p.resync_streak_threshold == 0
            || p.step_up_streak_threshold < p.resync_streak_threshold
            || p.sliding_window_ms == 0
            || p.sliding_window_step_up_score == 0
            || p.base_cooldown_ms == 0
            || p.max_cooldown_ms < p.base_cooldown_ms
            || p.max_self_heal_attempts == 0
            || p.recovery_stable_callbacks == 0
        {
            return Err(invalid_cfg("XRun 自愈退避策略参数存在零值或逆序"));
        }
        Ok(Self {
            policy: p,
            ..Self::default()
        })
    }

    pub fn record_clean_callback(&mut self) -> Option<SelfHealingAction> {
        self.consecutive_xruns = 0;
        self.stable_callbacks = self.stable_callbacks.saturating_add(1);
        if self.stable_callbacks >= self.policy.recovery_stable_callbacks
            && self.heal_attempts_used > 0
        {
            self.heal_attempts_used -= 1;
            self.stable_callbacks = 0;
            return Some(SelfHealingAction::ProbeStepDownBuffer);
        }
        None
    }

    pub fn record_xrun(&mut self, event: XrunEvent) -> XrunBackoffDecision {
        use SelfHealingAction::*;
        let p = &self.policy;
        self.total_xruns = self.total_xruns.saturating_add(1);
        self.total_dropped_frames = self
            .total_dropped_frames
            .saturating_add(u64::from(event.dropped_frames));
        self.consecutive_xruns = self.consecutive_xruns.saturating_add(1);
        self.stable_callbacks = 0;
        *self.counts_by_severity.entry(event.severity).or_insert(0) += 1;

        let win = event.timestamp_ms.saturating_sub(p.sliding_window_ms);
        while self
            .recent_events
            .front()
            .is_some_and(|e| e.timestamp_ms < win)
        {
            self.recent_events.pop_front();
        }
        self.recent_events.push_back(event.clone());

        let score = self
            .recent_events
            .iter()
            .fold(0u32, |a, e| a.saturating_add(e.severity.weight_points()));
        let escalate = event.severity == XrunSeverity::FatalStall
            || self.consecutive_xruns >= p.step_up_streak_threshold
            || score >= p.sliding_window_step_up_score;

        let (action, backoff_cooldown_ms) = if escalate {
            if self.heal_attempts_used >= p.max_self_heal_attempts {
                (TripFaultCircuitBreaker, p.max_cooldown_ms)
            } else if event.timestamp_ms < self.next_allowed_heal_ms {
                (
                    CooldownHold,
                    self.next_allowed_heal_ms.saturating_sub(event.timestamp_ms),
                )
            } else {
                let factor = 1u64
                    .checked_shl(self.heal_attempts_used.min(16))
                    .unwrap_or(u64::MAX);
                let cd = p
                    .base_cooldown_ms
                    .saturating_mul(factor)
                    .min(p.max_cooldown_ms);
                self.heal_attempts_used = self.heal_attempts_used.saturating_add(1);
                self.next_allowed_heal_ms = event.timestamp_ms.saturating_add(cd);
                (StepUpBufferAndReset, cd)
            }
        } else if self.consecutive_xruns >= p.resync_streak_threshold
            || event.severity == XrunSeverity::HardDropout
        {
            (RequestResync, 0)
        } else {
            (MonitorOnly, 0)
        };
        XrunBackoffDecision {
            action,
            backoff_cooldown_ms,
        }
    }

    pub fn summary(&self) -> XrunSummaryReport {
        XrunSummaryReport {
            total_xruns: self.total_xruns,
            total_dropped_frames: self.total_dropped_frames,
            consecutive_xruns: self.consecutive_xruns,
            counts_by_severity: self.counts_by_severity.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferGranularityKind {
    PowerOfTwo,
    FixedPreferred,
    LinearStep(u32),
}

impl BufferGranularityKind {
    pub fn from_asio_granularity(granularity: i32) -> Result<Self, AsioBufferSwitchError> {
        match granularity {
            -1 => Ok(Self::PowerOfTwo),
            0 => Ok(Self::FixedPreferred),
            g if g > 0 => Ok(Self::LinearStep(g as u32)),
            other => Err(invalid_cfg(&format!("ASIO 缓冲粒度 {} 非法", other))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioBufferSizeCaps {
    pub min_size_frames: u32,
    pub max_size_frames: u32,
    pub preferred_size_frames: u32,
    pub granularity: i32,
}

impl AsioBufferSizeCaps {
    pub fn enumerate_valid_sizes(&self) -> Result<BTreeSet<u32>, AsioBufferSwitchError> {
        use BufferGranularityKind::*;
        let (min_f, max_f, pref_f) = (
            self.min_size_frames,
            self.max_size_frames,
            self.preferred_size_frames,
        );
        validate_buffer_size(min_f)?;
        validate_buffer_size(max_f)?;
        if min_f > max_f || pref_f < min_f || pref_f > max_f {
            return Err(invalid_cfg("驱动缓冲能力范围不合法"));
        }
        let mut sizes = BTreeSet::new();
        match BufferGranularityKind::from_asio_granularity(self.granularity)? {
            FixedPreferred => {
                sizes.insert(pref_f);
            }
            PowerOfTwo => {
                let mut v = min_f.next_power_of_two();
                while v <= max_f {
                    sizes.insert(v);
                    let Some(n) = v.checked_mul(2).filter(|&n| n > v) else {
                        break;
                    };
                    v = n;
                }
            }
            LinearStep(step) => {
                let mut v = min_f;
                while v <= max_f {
                    sizes.insert(v);
                    let Some(n) = v.checked_add(step).filter(|&n| n > v) else {
                        break;
                    };
                    v = n;
                }
                sizes.insert(pref_f);
            }
        }
        if sizes.is_empty() {
            return Err(AsioBufferSwitchError::NoCompatibleBufferSize {
                target_frames: pref_f,
            });
        }
        Ok(sizes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferNegotiationPreference {
    UltraLowLatency,
    Balanced,
    HighStability,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferNegotiationResult {
    pub selected_frames: u32,
    pub changed: bool,
    pub single_buffer_ms: f64,
}

#[derive(Debug, Clone)]
pub struct AsioBufferNegotiator {
    valid_sizes: BTreeSet<u32>,
    current_frames: u32,
    oscillation_guard_window_ms: u64,
    last_change_timestamp_ms: Option<u64>,
}

impl AsioBufferNegotiator {
    pub fn new(caps: AsioBufferSizeCaps, guard_ms: u64) -> Result<Self, AsioBufferSwitchError> {
        let valid_sizes = caps.enumerate_valid_sizes()?;
        let initial = valid_sizes
            .get(&caps.preferred_size_frames)
            .or_else(|| valid_sizes.iter().next())
            .copied()
            .ok_or(AsioBufferSwitchError::NoCompatibleBufferSize {
                target_frames: caps.preferred_size_frames,
            })?;
        Ok(Self {
            valid_sizes,
            current_frames: initial,
            oscillation_guard_window_ms: guard_ms,
            last_change_timestamp_ms: None,
        })
    }

    pub fn negotiate_for_preference(
        &mut self,
        sr: u32,
        pref: BufferNegotiationPreference,
        ts_ms: u64,
    ) -> Result<BufferNegotiationResult, AsioBufferSwitchError> {
        use BufferNegotiationPreference::*;
        validate_sample_rate(sr)?;
        let ms = match pref {
            UltraLowLatency => 2.5,
            Balanced => 5.5,
            HighStability => 11.0,
        };
        let target = ((ms / 1000.0) * f64::from(sr)).round() as u32;
        let s = &self.valid_sizes;
        let selected = match pref {
            HighStability => s
                .range(target..)
                .next()
                .or_else(|| s.iter().next_back())
                .copied(),
            UltraLowLatency => s
                .range(..=target)
                .next_back()
                .or_else(|| s.iter().next())
                .copied(),
            Balanced => s
                .iter()
                .copied()
                .min_by_key(|&c| (c.abs_diff(target), std::cmp::Reverse(c))),
        }
        .ok_or(AsioBufferSwitchError::NoCompatibleBufferSize {
            target_frames: target,
        })?;
        Ok(self.apply_selection(selected, sr, ts_ms))
    }

    pub fn negotiate_step_up(
        &mut self,
        sr: u32,
        ts_ms: u64,
    ) -> Result<BufferNegotiationResult, AsioBufferSwitchError> {
        validate_sample_rate(sr)?;
        let next = self
            .valid_sizes
            .range((Bound::Excluded(self.current_frames), Bound::Unbounded))
            .next()
            .copied()
            .unwrap_or(self.current_frames);
        Ok(self.apply_selection(next, sr, ts_ms))
    }

    pub fn negotiate_step_down(
        &mut self,
        sr: u32,
        ts_ms: u64,
    ) -> Result<BufferNegotiationResult, AsioBufferSwitchError> {
        validate_sample_rate(sr)?;
        if let Some(last) = self.last_change_timestamp_ms
            && ts_ms.saturating_sub(last) < self.oscillation_guard_window_ms
        {
            let rem = self
                .oscillation_guard_window_ms
                .saturating_sub(ts_ms.saturating_sub(last));
            return Err(AsioBufferSwitchError::OscillationGuardActive { remaining_ms: rem });
        }
        let next = self
            .valid_sizes
            .range((Bound::Unbounded, Bound::Excluded(self.current_frames)))
            .next_back()
            .copied()
            .unwrap_or(self.current_frames);
        Ok(self.apply_selection(next, sr, ts_ms))
    }

    fn apply_selection(&mut self, selected: u32, sr: u32, ts_ms: u64) -> BufferNegotiationResult {
        let changed = selected != self.current_frames;
        if changed {
            self.current_frames = selected;
            self.last_change_timestamp_ms = Some(ts_ms);
        }
        BufferNegotiationResult {
            selected_frames: selected,
            changed,
            single_buffer_ms: frames_to_ms(selected, sr),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsioHealthGrade {
    Healthy,
    Degraded,
    Critical,
    Faulted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsioHealthReport {
    pub driver_state: AsioDriverState,
    pub health_grade: AsioHealthGrade,
    pub active_buffer_size_frames: u32,
    pub completed_seamless_resets: u64,
    pub diagnostics_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct AsioBufferSwitchXrunCoordinator {
    sample_rate_hz: u32,
    target_rtl_budget_ms: f64,
    latency_input: AsioLatencyInput,
    contract: DoubleBufferFlipContract,
    timing: CallbackTimingMonitor,
    reset_fsm: AsioResetStateMachine,
    xrun_tracker: XrunBackoffTracker,
    negotiator: AsioBufferNegotiator,
}

impl AsioBufferSwitchXrunCoordinator {
    pub fn new(
        lat: AsioLatencyInput,
        caps: AsioBufferSizeCaps,
        t_cfg: CallbackTimeoutConfig,
        r_cfg: SeamlessResetConfig,
        policy: XrunBackoffPolicy,
        rtl_ms: f64,
        guard_ms: u64,
    ) -> Result<Self, AsioBufferSwitchError> {
        let (sr, buf, rdy) = (
            lat.sample_rate_hz,
            lat.buffer_size_frames,
            lat.output_ready_supported,
        );
        Ok(Self {
            sample_rate_hz: sr,
            target_rtl_budget_ms: rtl_ms,
            contract: DoubleBufferFlipContract::new(sr, buf, rdy, 2_500)?,
            timing: CallbackTimingMonitor::new(sr, buf, t_cfg)?,
            latency_input: lat,
            reset_fsm: AsioResetStateMachine::new(r_cfg)?,
            xrun_tracker: XrunBackoffTracker::new(policy)?,
            negotiator: AsioBufferNegotiator::new(caps, guard_ms)?,
        })
    }

    pub fn start_stream(&mut self) -> Result<(), AsioBufferSwitchError> {
        use AsioDriverState::*;
        for next in [Initialized, Prepared, Running] {
            if self.reset_fsm.state() != next {
                self.reset_fsm.transition_lifecycle(next)?;
            }
        }
        Ok(())
    }

    pub fn driver_state(&self) -> AsioDriverState {
        self.reset_fsm.state()
    }

    pub fn active_buffer_size_frames(&self) -> u32 {
        self.latency_input.buffer_size_frames
    }

    pub fn process_buffer_switch(
        &mut self,
        input: &DoubleBufferSwitchInput,
    ) -> Result<Option<ResetTransitionOutcome>, AsioBufferSwitchError> {
        use AsioDriverState::*;
        use AsioSelectorEvent::*;
        use SelfHealingAction::*;
        let flip = self.contract.evaluate_switch(input)?;
        let timeout = self.timing.record_callback(input.callback_duration_ns);
        let ts_ms = input.system_time_ns / NANOS_PER_MILLI;
        let mut out = None;

        if let Some(event) = self.classify_xrun(ts_ms, &flip, &timeout) {
            match self.xrun_tracker.record_xrun(event).action {
                RequestResync => {
                    out = Some(
                        self.reset_fsm
                            .on_selector_event(ResyncRequest, ts_ms, true)?,
                    )
                }
                StepUpBufferAndReset => {
                    let neg = self
                        .negotiator
                        .negotiate_step_up(self.sample_rate_hz, ts_ms)?;
                    if neg.changed {
                        self.apply_buffer_size_change(neg.selected_frames)?;
                    }
                    out = Some(
                        self.reset_fsm
                            .on_selector_event(BufferSizeChange, ts_ms, true)?,
                    );
                }
                TripFaultCircuitBreaker => self.reset_fsm.transition_lifecycle(Faulted)?,
                _ => {}
            }
        } else if let Some(ProbeStepDownBuffer) = self.xrun_tracker.record_clean_callback()
            && let Ok(neg) = self
                .negotiator
                .negotiate_step_down(self.sample_rate_hz, ts_ms)
            && neg.changed
        {
            self.apply_buffer_size_change(neg.selected_frames)?;
            out = Some(
                self.reset_fsm
                    .on_selector_event(BufferSizeChange, ts_ms, true)?,
            );
        }

        if out.is_none() {
            let buf = self.latency_input.buffer_size_frames;
            out = match self.reset_fsm.state() {
                FadingOutForReset => Some(self.reset_fsm.advance_fade_out_block(buf)?),
                FadingInAfterReset => Some(self.reset_fsm.advance_fade_in_block(buf)?),
                _ => None,
            };
        }
        Ok(out)
    }

    pub fn complete_control_thread_reset(
        &mut self,
        new_in: u32,
        new_out: u32,
        invoked_on_rt_thread: bool,
    ) -> Result<ResetTransitionOutcome, AsioBufferSwitchError> {
        let outcome = self
            .reset_fsm
            .execute_control_thread_rebuild(invoked_on_rt_thread)?;
        self.latency_input.driver_input_latency_frames = new_in;
        self.latency_input.driver_output_latency_frames = new_out;
        self.contract.reset_stream_cursor();
        Ok(outcome)
    }

    pub fn build_health_report(&self) -> Result<AsioHealthReport, AsioBufferSwitchError> {
        use AsioHealthGrade::*;
        let xrun = self.xrun_tracker.summary();
        let latency = evaluate_latency_compliance(
            &self.latency_input,
            self.target_rtl_budget_ms,
            self.contract.report().max_period_jitter_ns,
        )?;
        let st = self.reset_fsm.state();
        let cnt = |s| xrun.counts_by_severity.get(&s).copied().unwrap_or(0);
        let health_grade = if st == AsioDriverState::Faulted || cnt(XrunSeverity::FatalStall) > 0 {
            Faulted
        } else if cnt(XrunSeverity::HardDropout) > 0 || xrun.consecutive_xruns >= 2 {
            Critical
        } else if xrun.total_xruns > 0 || !latency.within_target_budget {
            Degraded
        } else {
            Healthy
        };
        Ok(AsioHealthReport {
            driver_state: st,
            health_grade,
            active_buffer_size_frames: self.latency_input.buffer_size_frames,
            completed_seamless_resets: self.reset_fsm.completed_seamless_resets(),
            diagnostics_zh: vec![format!("驱动状态：{}", st.label_zh()), latency.advisory_zh],
        })
    }

    fn apply_buffer_size_change(&mut self, new_frames: u32) -> Result<(), AsioBufferSwitchError> {
        self.latency_input.buffer_size_frames = new_frames;
        let ready = self.latency_input.output_ready_supported;
        self.contract
            .reconfigure(self.sample_rate_hz, new_frames, ready)?;
        self.timing.reconfigure(self.sample_rate_hz, new_frames)
    }

    fn classify_xrun(
        &self,
        ts_ms: u64,
        flip: &DoubleBufferFlipEvaluation,
        timeout: &CallbackTimeoutVerdict,
    ) -> Option<XrunEvent> {
        use BufferFlipAnomaly::*;
        use XrunCause::*;
        use XrunSeverity::*;
        let buf = self.latency_input.buffer_size_frames;
        let has = |a| flip.anomalies.contains(&a);
        let (severity, cause, dropped_frames) =
            if timeout.tier == CallbackDeadlineTier::WatchdogStall {
                (FatalStall, WatchdogTimeout, buf.saturating_mul(2))
            } else if has(DuplicateIndex) {
                (HardDropout, DuplicateBufferIndex, buf)
            } else if has(SamplePositionGap) {
                (
                    HardDropout,
                    SamplePositionDiscontinuity,
                    (flip.sample_step_delta_frames.max(0) as u32).max(buf),
                )
            } else if timeout.tier == CallbackDeadlineTier::OverrunDeadline {
                (SoftUnderrun, CallbackOverrun, buf)
            } else if has(ExcessivePeriodJitter) {
                (MinorJitter, PeriodJitterSpike, 0)
            } else {
                return None;
            };
        Some(XrunEvent {
            timestamp_ms: ts_ms,
            severity,
            cause,
            dropped_frames,
        })
    }
}

fn invalid_cfg(msg: &str) -> AsioBufferSwitchError {
    AsioBufferSwitchError::InvalidConfig {
        reason: String::from(msg),
    }
}

fn validate_audio_params(sr: u32, buf: u32) -> Result<(), AsioBufferSwitchError> {
    validate_sample_rate(sr)?;
    validate_buffer_size(buf)
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AsioBufferSwitchError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AsioBufferSwitchError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_buffer_size(buffer_size_frames: u32) -> Result<(), AsioBufferSwitchError> {
    if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_size_frames) {
        return Err(AsioBufferSwitchError::InvalidBufferSize { buffer_size_frames });
    }
    Ok(())
}

fn compute_nominal_period_ns(sample_rate_hz: u32, buffer_size_frames: u32) -> u64 {
    (u128::from(buffer_size_frames).saturating_mul(u128::from(NANOS_PER_SECOND))
        / u128::from(sample_rate_hz.max(1))) as u64
}

fn frames_to_ms(frames: u32, sample_rate_hz: u32) -> f64 {
    (f64::from(frames) * 1_000.0) / f64::from(sample_rate_hz.max(1))
}

fn percentile_sorted(sorted: &[u64], percentile: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[(sorted.len().saturating_sub(1)).saturating_mul(percentile) / 100]
}

#[cfg(test)]
mod tests;
