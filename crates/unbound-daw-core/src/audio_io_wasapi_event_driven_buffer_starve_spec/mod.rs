use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StarveSeverity {
    None,
    Warning,
    Critical,
    Fatal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionAction {
    NormalOutput,
    PartialZeroPad,
    FullZeroPad,
    FadeOutToSilence,
    TriggerStreamRestart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryState {
    Healthy,
    DegradedMonitoring,
    ZeroPadProtecting,
    Stabilizing,
    RestartRequired,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamEventKind {
    CallbackOnTime,
    CallbackLate,
    BufferStarved,
    ZeroPadApplied,
    FadeOutApplied,
    PaddingClamped,
    GlitchBurstDetected,
    RecoveryStabilized,
    RestartTriggered,
    RestartSucceeded,
    RestartFailed,
    ManualReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferStarveError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidBufferFrames(u32),
    InvalidPeriodDuration(u64),
    InvalidThresholdOrder,
    InvalidFadeFrames,
    InvalidRestartLimit(u32),
    InvalidStabilizeCount(u32),
    InvalidGlitchWindow,
    InvalidChannelBufferLen {
        expected_multiple: usize,
        actual: usize,
    },
    InvalidGainValue,
    RestartExhausted {
        attempts: u32,
        max_attempts: u32,
    },
    InvalidStateTransition,
    TimestampRegression {
        previous_us: u64,
        current_us: u64,
    },
}

impl fmt::Display for BufferStarveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz，必须在 8000 至 384000 Hz 之间")
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数无效：{ch}，必须在 1 至 64 之间")
            }
            Self::InvalidBufferFrames(frames) => {
                write!(f, "缓冲帧数无效：{frames}，必须在 16 至 16384 之间")
            }
            Self::InvalidPeriodDuration(period) => {
                write!(f, "事件周期时长无效：{period} 微秒，必须大于 0")
            }
            Self::InvalidThresholdOrder => {
                write!(
                    f,
                    "阈值比例顺序无效：迟到告警比例必须大于 0 且小于饥饿超时比例"
                )
            }
            Self::InvalidFadeFrames => {
                write!(f, "淡出或淡入帧数无效：不能超过缓冲帧数的 4 倍")
            }
            Self::InvalidRestartLimit(limit) => {
                write!(f, "最大重启次数无效：{limit}，必须在 1 至 32 之间")
            }
            Self::InvalidStabilizeCount(count) => {
                write!(f, "稳定恢复回调次数无效：{count}，必须大于 0")
            }
            Self::InvalidGlitchWindow => {
                write!(
                    f,
                    "毛刺突增检测窗口配置无效：窗口大小和阈值必须大于 0 且阈值不大于窗口"
                )
            }
            Self::InvalidChannelBufferLen {
                expected_multiple,
                actual,
            } => {
                write!(
                    f,
                    "输出缓冲区长度无效：实际 {actual} 个采样，不能被声道数 {expected_multiple} 整除"
                )
            }
            Self::InvalidGainValue => {
                write!(f, "起始增益无效：必须为有限值且位于 0.0 至 1.0 之间")
            }
            Self::RestartExhausted {
                attempts,
                max_attempts,
            } => {
                write!(
                    f,
                    "音频流自动重启次数已耗尽：已尝试 {attempts} 次，上限 {max_attempts} 次"
                )
            }
            Self::InvalidStateTransition => {
                write!(f, "当前恢复状态不允许执行该操作")
            }
            Self::TimestampRegression {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "回调时间戳倒退：上次 {previous_us} 微秒，本次 {current_us} 微秒"
                )
            }
        }
    }
}

impl Error for BufferStarveError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiEventStarveConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub buffer_frames: u32,
    pub share_mode: WasapiShareMode,
    pub event_period_us: u64,
    pub late_warn_ratio_pct: u32,
    pub starve_timeout_ratio_pct: u32,
    pub min_free_frames_warn: u32,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub consecutive_starves_for_restart: u32,
    pub stabilize_healthy_callbacks: u32,
    pub max_restart_attempts: u32,
    pub glitch_window_callbacks: u32,
    pub glitch_burst_threshold: u32,
}

impl WasapiEventStarveConfig {
    pub fn default_for(
        sample_rate_hz: u32,
        channels: u16,
        buffer_frames: u32,
        share_mode: WasapiShareMode,
    ) -> Result<Self, BufferStarveError> {
        let period_us = compute_nominal_period_us(sample_rate_hz, buffer_frames)?;
        let cfg = Self {
            sample_rate_hz,
            channels,
            buffer_frames,
            share_mode,
            event_period_us: period_us,
            late_warn_ratio_pct: 80,
            starve_timeout_ratio_pct: 110,
            min_free_frames_warn: (buffer_frames / 4).max(1),
            fade_out_frames: (buffer_frames / 2).max(1),
            fade_in_frames: (buffer_frames / 2).max(1),
            consecutive_starves_for_restart: 3,
            stabilize_healthy_callbacks: 4,
            max_restart_attempts: 3,
            glitch_window_callbacks: 8,
            glitch_burst_threshold: 3,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), BufferStarveError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(BufferStarveError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(1..=64).contains(&self.channels) {
            return Err(BufferStarveError::InvalidChannelCount(self.channels));
        }
        if !(16..=16_384).contains(&self.buffer_frames) {
            return Err(BufferStarveError::InvalidBufferFrames(self.buffer_frames));
        }
        if self.event_period_us == 0 {
            return Err(BufferStarveError::InvalidPeriodDuration(
                self.event_period_us,
            ));
        }
        if self.late_warn_ratio_pct == 0
            || self.late_warn_ratio_pct >= self.starve_timeout_ratio_pct
        {
            return Err(BufferStarveError::InvalidThresholdOrder);
        }
        let max_fade = self.buffer_frames.saturating_mul(4);
        if self.fade_out_frames > max_fade || self.fade_in_frames > max_fade {
            return Err(BufferStarveError::InvalidFadeFrames);
        }
        if self.consecutive_starves_for_restart == 0 {
            return Err(BufferStarveError::InvalidStabilizeCount(0));
        }
        if self.stabilize_healthy_callbacks == 0 {
            return Err(BufferStarveError::InvalidStabilizeCount(0));
        }
        if !(1..=32).contains(&self.max_restart_attempts) {
            return Err(BufferStarveError::InvalidRestartLimit(
                self.max_restart_attempts,
            ));
        }
        if self.glitch_window_callbacks == 0
            || self.glitch_burst_threshold == 0
            || self.glitch_burst_threshold > self.glitch_window_callbacks
        {
            return Err(BufferStarveError::InvalidGlitchWindow);
        }
        Ok(())
    }

    pub fn nominal_period_us(&self) -> u64 {
        self.event_period_us
    }

    pub fn late_warn_us(&self) -> u64 {
        self.event_period_us
            .saturating_mul(u64::from(self.late_warn_ratio_pct))
            / 100
    }

    pub fn starve_timeout_us(&self) -> u64 {
        self.event_period_us
            .saturating_mul(u64::from(self.starve_timeout_ratio_pct))
            / 100
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackObservation {
    pub timestamp_us: u64,
    pub waited_us: u64,
    pub available_frames: u32,
    pub requested_frames: u32,
    pub padding_frames: u32,
    pub device_buffer_frames: u32,
    pub wasapi_event_signaled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackDecision {
    pub severity: StarveSeverity,
    pub action: ProtectionAction,
    pub state_after: RecoveryState,
    pub delivered_frames: u32,
    pub zero_padded_frames: u32,
    pub fade_applied: bool,
    pub delta_us: u64,
    pub glitch_burst: bool,
    pub recommended_restart: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamAuditEntry {
    pub seq: u64,
    pub timestamp_us: u64,
    pub kind: StreamEventKind,
    pub state: RecoveryState,
    pub padding_frames: u32,
    pub zero_padded_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarveSummary {
    pub state: RecoveryState,
    pub total_callbacks: u64,
    pub on_time_callbacks: u64,
    pub late_callbacks: u64,
    pub starve_events: u64,
    pub total_zero_padded_frames: u64,
    pub max_wait_us: u64,
    pub consecutive_starves: u32,
    pub consecutive_healthy: u32,
    pub restart_attempts: u32,
    pub counts_by_kind: BTreeMap<StreamEventKind, u64>,
    pub seen_severities: BTreeSet<StarveSeverity>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone)]
pub struct WasapiEventStarveMonitor {
    config: WasapiEventStarveConfig,
    state: RecoveryState,
    last_timestamp_us: Option<u64>,
    total_callbacks: u64,
    on_time_callbacks: u64,
    late_callbacks: u64,
    starve_events: u64,
    total_zero_padded_frames: u64,
    max_wait_us: u64,
    consecutive_starves: u32,
    consecutive_healthy: u32,
    restart_attempts: u32,
    next_seq: u64,
    recent_glitches: VecDeque<bool>,
    counts_by_kind: BTreeMap<StreamEventKind, u64>,
    seen_severities: BTreeSet<StarveSeverity>,
    audit_log: Vec<StreamAuditEntry>,
}

impl WasapiEventStarveMonitor {
    pub fn new(config: WasapiEventStarveConfig) -> Result<Self, BufferStarveError> {
        config.validate()?;
        Ok(Self {
            config,
            state: RecoveryState::Healthy,
            last_timestamp_us: None,
            total_callbacks: 0,
            on_time_callbacks: 0,
            late_callbacks: 0,
            starve_events: 0,
            total_zero_padded_frames: 0,
            max_wait_us: 0,
            consecutive_starves: 0,
            consecutive_healthy: 0,
            restart_attempts: 0,
            next_seq: 1,
            recent_glitches: VecDeque::new(),
            counts_by_kind: BTreeMap::new(),
            seen_severities: BTreeSet::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &WasapiEventStarveConfig {
        &self.config
    }

    pub fn state(&self) -> RecoveryState {
        self.state
    }

    pub fn audit_log(&self) -> &[StreamAuditEntry] {
        &self.audit_log
    }

    pub fn observe_callback(
        &mut self,
        obs: CallbackObservation,
    ) -> Result<CallbackDecision, BufferStarveError> {
        if let Some(prev) = self.last_timestamp_us
            && obs.timestamp_us < prev
        {
            return Err(BufferStarveError::TimestampRegression {
                previous_us: prev,
                current_us: obs.timestamp_us,
            });
        }
        let delta_us = match self.last_timestamp_us {
            Some(prev) => obs.timestamp_us.saturating_sub(prev),
            None => 0,
        };
        self.last_timestamp_us = Some(obs.timestamp_us);
        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if obs.waited_us > self.max_wait_us {
            self.max_wait_us = obs.waited_us;
        }

        let effective_padding =
            if obs.device_buffer_frames > 0 && obs.padding_frames > obs.device_buffer_frames {
                self.record_event(
                    obs.timestamp_us,
                    StreamEventKind::PaddingClamped,
                    obs.padding_frames,
                    0,
                );
                obs.device_buffer_frames
            } else {
                obs.padding_frames
            };

        let effective_available = obs.available_frames.min(obs.requested_frames);
        let shortfall = obs.requested_frames.saturating_sub(effective_available);
        let starve_timeout = self.config.starve_timeout_us();
        let late_warn = self.config.late_warn_us();
        let free_frames = obs.device_buffer_frames.saturating_sub(effective_padding);

        let is_starved =
            !obs.wasapi_event_signaled || obs.waited_us >= starve_timeout || shortfall > 0;
        let is_late = !is_starved
            && (obs.waited_us >= late_warn
                || (obs.device_buffer_frames > 0
                    && self.config.share_mode == WasapiShareMode::Shared
                    && free_frames < self.config.min_free_frames_warn));

        let glitch_burst = self.push_glitch_sample(is_starved || is_late);
        if glitch_burst {
            self.record_event(
                obs.timestamp_us,
                StreamEventKind::GlitchBurstDetected,
                effective_padding,
                shortfall,
            );
        }

        let mut severity = StarveSeverity::None;
        let mut action = ProtectionAction::NormalOutput;
        let mut delivered_frames = effective_available;
        let mut zero_padded_frames = 0_u32;
        let mut fade_applied = false;
        let mut recommended_restart = false;

        if is_starved {
            self.starve_events = self.starve_events.saturating_add(1);
            self.consecutive_starves = self.consecutive_starves.saturating_add(1);
            self.consecutive_healthy = 0;

            if self.consecutive_starves >= self.config.consecutive_starves_for_restart
                || (glitch_burst && self.state == RecoveryState::ZeroPadProtecting)
            {
                severity = StarveSeverity::Fatal;
                action = ProtectionAction::TriggerStreamRestart;
                delivered_frames = 0;
                zero_padded_frames = obs.requested_frames;
                fade_applied = true;
                recommended_restart = true;
                self.state = if self.restart_attempts >= self.config.max_restart_attempts {
                    RecoveryState::Faulted
                } else {
                    RecoveryState::RestartRequired
                };
                self.record_event(
                    obs.timestamp_us,
                    StreamEventKind::BufferStarved,
                    effective_padding,
                    zero_padded_frames,
                );
                self.record_event(
                    obs.timestamp_us,
                    StreamEventKind::FadeOutApplied,
                    effective_padding,
                    zero_padded_frames,
                );
                if self.state == RecoveryState::RestartRequired {
                    self.record_event(
                        obs.timestamp_us,
                        StreamEventKind::RestartTriggered,
                        effective_padding,
                        zero_padded_frames,
                    );
                }
            } else {
                severity = StarveSeverity::Critical;
                self.state = RecoveryState::ZeroPadProtecting;
                if effective_available == 0 || !obs.wasapi_event_signaled {
                    action = if self.consecutive_starves >= 2 {
                        fade_applied = true;
                        ProtectionAction::FadeOutToSilence
                    } else {
                        ProtectionAction::FullZeroPad
                    };
                    delivered_frames = 0;
                    zero_padded_frames = obs.requested_frames;
                } else {
                    action = ProtectionAction::PartialZeroPad;
                    zero_padded_frames = shortfall;
                }
                self.record_event(
                    obs.timestamp_us,
                    StreamEventKind::BufferStarved,
                    effective_padding,
                    zero_padded_frames,
                );
                self.record_event(
                    obs.timestamp_us,
                    if fade_applied {
                        StreamEventKind::FadeOutApplied
                    } else {
                        StreamEventKind::ZeroPadApplied
                    },
                    effective_padding,
                    zero_padded_frames,
                );
            }
            self.total_zero_padded_frames = self
                .total_zero_padded_frames
                .saturating_add(u64::from(zero_padded_frames));
        } else if is_late {
            self.late_callbacks = self.late_callbacks.saturating_add(1);
            self.consecutive_healthy = 0;
            severity = StarveSeverity::Warning;
            if self.state == RecoveryState::Healthy || self.state == RecoveryState::Stabilizing {
                self.state = RecoveryState::DegradedMonitoring;
            }
            self.record_event(
                obs.timestamp_us,
                StreamEventKind::CallbackLate,
                effective_padding,
                0,
            );
        } else {
            self.on_time_callbacks = self.on_time_callbacks.saturating_add(1);
            self.consecutive_starves = 0;
            self.consecutive_healthy = self.consecutive_healthy.saturating_add(1);
            match self.state {
                RecoveryState::DegradedMonitoring | RecoveryState::ZeroPadProtecting => {
                    self.state = RecoveryState::Stabilizing;
                    if self.consecutive_healthy >= self.config.stabilize_healthy_callbacks {
                        self.state = RecoveryState::Healthy;
                        self.record_event(
                            obs.timestamp_us,
                            StreamEventKind::RecoveryStabilized,
                            effective_padding,
                            0,
                        );
                    }
                }
                RecoveryState::Stabilizing => {
                    if self.consecutive_healthy >= self.config.stabilize_healthy_callbacks {
                        self.state = RecoveryState::Healthy;
                        self.record_event(
                            obs.timestamp_us,
                            StreamEventKind::RecoveryStabilized,
                            effective_padding,
                            0,
                        );
                    }
                }
                RecoveryState::Healthy
                | RecoveryState::RestartRequired
                | RecoveryState::Faulted => {}
            }
            self.record_event(
                obs.timestamp_us,
                StreamEventKind::CallbackOnTime,
                effective_padding,
                0,
            );
        }

        self.seen_severities.insert(severity);
        Ok(CallbackDecision {
            severity,
            action,
            state_after: self.state,
            delivered_frames,
            zero_padded_frames,
            fade_applied,
            delta_us,
            glitch_burst,
            recommended_restart,
        })
    }

    pub fn apply_zero_pad_protection(
        &self,
        output: &mut [f32],
        valid_frames: usize,
        action: ProtectionAction,
        gain_ramp_start: f32,
    ) -> Result<usize, BufferStarveError> {
        let ch = usize::from(self.config.channels);
        if !output.len().is_multiple_of(ch) {
            return Err(BufferStarveError::InvalidChannelBufferLen {
                expected_multiple: ch,
                actual: output.len(),
            });
        }
        if !gain_ramp_start.is_finite() || !(0.0..=1.0).contains(&gain_ramp_start) {
            return Err(BufferStarveError::InvalidGainValue);
        }
        let total_frames = output.len() / ch;
        let clamped_valid = valid_frames.min(total_frames);

        match action {
            ProtectionAction::NormalOutput => Ok(0),
            ProtectionAction::PartialZeroPad => {
                let start_idx = clamped_valid.saturating_mul(ch);
                for sample in &mut output[start_idx..] {
                    *sample = 0.0;
                }
                Ok(total_frames.saturating_sub(clamped_valid))
            }
            ProtectionAction::FullZeroPad | ProtectionAction::TriggerStreamRestart => {
                for sample in output.iter_mut() {
                    *sample = 0.0;
                }
                Ok(total_frames)
            }
            ProtectionAction::FadeOutToSilence => {
                let fade_cap = match usize::try_from(self.config.fade_out_frames) {
                    Ok(v) => v,
                    Err(_) => total_frames,
                };
                let fade_frames = clamped_valid.min(fade_cap).max(1).min(total_frames);
                if fade_frames > 0 && clamped_valid > 0 {
                    let denom = fade_frames as f32;
                    for frame in 0..fade_frames {
                        let gain = gain_ramp_start * (1.0 - (frame as f32) / denom);
                        let base = frame.saturating_mul(ch);
                        for c in 0..ch {
                            output[base + c] *= gain;
                        }
                    }
                    let zero_start = fade_frames.saturating_mul(ch);
                    for sample in &mut output[zero_start..] {
                        *sample = 0.0;
                    }
                    Ok(total_frames.saturating_sub(fade_frames))
                } else {
                    for sample in output.iter_mut() {
                        *sample = 0.0;
                    }
                    Ok(total_frames)
                }
            }
        }
    }

    pub fn notify_restart_succeeded(&mut self, timestamp_us: u64) -> Result<(), BufferStarveError> {
        if self.state != RecoveryState::RestartRequired {
            return Err(BufferStarveError::InvalidStateTransition);
        }
        self.check_timestamp(timestamp_us)?;
        self.restart_attempts = self.restart_attempts.saturating_add(1);
        self.consecutive_starves = 0;
        self.consecutive_healthy = 0;
        self.recent_glitches.clear();
        self.state = RecoveryState::Stabilizing;
        self.record_event(timestamp_us, StreamEventKind::RestartSucceeded, 0, 0);
        Ok(())
    }

    pub fn notify_restart_failed(&mut self, timestamp_us: u64) -> Result<(), BufferStarveError> {
        if self.state != RecoveryState::RestartRequired {
            return Err(BufferStarveError::InvalidStateTransition);
        }
        self.check_timestamp(timestamp_us)?;
        self.restart_attempts = self.restart_attempts.saturating_add(1);
        self.record_event(timestamp_us, StreamEventKind::RestartFailed, 0, 0);
        if self.restart_attempts >= self.config.max_restart_attempts {
            self.state = RecoveryState::Faulted;
            return Err(BufferStarveError::RestartExhausted {
                attempts: self.restart_attempts,
                max_attempts: self.config.max_restart_attempts,
            });
        }
        Ok(())
    }

    pub fn manual_reset(&mut self, timestamp_us: u64) -> Result<(), BufferStarveError> {
        self.check_timestamp(timestamp_us)?;
        self.state = RecoveryState::Healthy;
        self.consecutive_starves = 0;
        self.consecutive_healthy = 0;
        self.restart_attempts = 0;
        self.recent_glitches.clear();
        self.record_event(timestamp_us, StreamEventKind::ManualReset, 0, 0);
        Ok(())
    }

    pub fn summary(&self) -> StarveSummary {
        let fingerprint = self.compute_fingerprint();
        StarveSummary {
            state: self.state,
            total_callbacks: self.total_callbacks,
            on_time_callbacks: self.on_time_callbacks,
            late_callbacks: self.late_callbacks,
            starve_events: self.starve_events,
            total_zero_padded_frames: self.total_zero_padded_frames,
            max_wait_us: self.max_wait_us,
            consecutive_starves: self.consecutive_starves,
            consecutive_healthy: self.consecutive_healthy,
            restart_attempts: self.restart_attempts,
            counts_by_kind: self.counts_by_kind.clone(),
            seen_severities: self.seen_severities.clone(),
            fingerprint_fnv1a64: fingerprint,
        }
    }

    fn check_timestamp(&mut self, timestamp_us: u64) -> Result<(), BufferStarveError> {
        if let Some(prev) = self.last_timestamp_us
            && timestamp_us < prev
        {
            return Err(BufferStarveError::TimestampRegression {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        self.last_timestamp_us = Some(timestamp_us);
        Ok(())
    }

    fn push_glitch_sample(&mut self, is_glitch: bool) -> bool {
        let cap = match usize::try_from(self.config.glitch_window_callbacks) {
            Ok(v) => v,
            Err(_) => usize::MAX,
        };
        if self.recent_glitches.len() >= cap && cap > 0 {
            let _ = self.recent_glitches.pop_front();
        }
        self.recent_glitches.push_back(is_glitch);
        let hits = self.recent_glitches.iter().filter(|flag| **flag).count();
        let threshold = match usize::try_from(self.config.glitch_burst_threshold) {
            Ok(v) => v,
            Err(_) => usize::MAX,
        };
        hits >= threshold
    }

    fn record_event(
        &mut self,
        timestamp_us: u64,
        kind: StreamEventKind,
        padding_frames: u32,
        zero_padded_frames: u32,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let counter = self.counts_by_kind.entry(kind).or_insert(0);
        *counter = counter.saturating_add(1);
        self.audit_log.push(StreamAuditEntry {
            seq,
            timestamp_us,
            kind,
            state: self.state,
            padding_frames,
            zero_padded_frames,
        });
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        let feed = |h: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(prime);
            }
        };
        feed(&mut hash, self.state as u64);
        feed(&mut hash, self.total_callbacks);
        feed(&mut hash, self.on_time_callbacks);
        feed(&mut hash, self.late_callbacks);
        feed(&mut hash, self.starve_events);
        feed(&mut hash, self.total_zero_padded_frames);
        feed(&mut hash, self.max_wait_us);
        feed(&mut hash, u64::from(self.restart_attempts));
        for (kind, count) in &self.counts_by_kind {
            feed(&mut hash, *kind as u64);
            feed(&mut hash, *count);
        }
        for sev in &self.seen_severities {
            feed(&mut hash, *sev as u64);
        }
        hash
    }
}

fn compute_nominal_period_us(
    sample_rate_hz: u32,
    buffer_frames: u32,
) -> Result<u64, BufferStarveError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(BufferStarveError::InvalidSampleRate(sample_rate_hz));
    }
    if !(16..=16_384).contains(&buffer_frames) {
        return Err(BufferStarveError::InvalidBufferFrames(buffer_frames));
    }
    let num = u64::from(buffer_frames).saturating_mul(1_000_000);
    let den = u64::from(sample_rate_hz);
    Ok((num / den).max(1))
}

#[cfg(test)]
mod tests;
