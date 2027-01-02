use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

impl WasapiShareMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Shared => "共享模式",
            Self::Exclusive => "独占模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiStreamDirection {
    Render,
    Capture,
}

impl WasapiStreamDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Render => "渲染输出",
            Self::Capture => "采集输入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaddingZone {
    Underrun,
    CriticalLow,
    Optimal,
    High,
    Overflow,
}

impl PaddingZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Underrun => "欠载",
            Self::CriticalLow => "极低水位",
            Self::Optimal => "理想水位",
            Self::High => "高水位",
            Self::Overflow => "溢出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnderrunRecoveryState {
    Healthy,
    Debouncing,
    Recovering,
    FallbackSilence,
    Quarantined,
}

impl UnderrunRecoveryState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::Debouncing => "欠载去抖",
            Self::Recovering => "预缓冲恢复中",
            Self::FallbackSilence => "静音兜底重建",
            Self::Quarantined => "设备已隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryAction {
    None,
    WriteNominalBlock,
    WriteBoostedBlock,
    PrebufferReset,
    OutputSilenceAndReopen,
    QuarantineDevice,
}

impl RecoveryAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无操作",
            Self::WriteNominalBlock => "按标称周期读写",
            Self::WriteBoostedBlock => "执行补帧写入",
            Self::PrebufferReset => "重置并填充预缓冲",
            Self::OutputSilenceAndReopen => "输出静音并重开流",
            Self::QuarantineDevice => "隔离音频端点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallbackEventKind {
    BufferReady,
    WaitTimeout,
    DeviceLost,
    FormatChanged,
    StreamReset,
}

impl CallbackEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BufferReady => "缓冲就绪",
            Self::WaitTimeout => "等待超时",
            Self::DeviceLost => "设备丢失",
            Self::FormatChanged => "格式变更",
            Self::StreamReset => "流已重置",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaddingSpecError {
    ZeroBufferFrames,
    ZeroPeriodFrames,
    PeriodExceedsBuffer { period: u32, buffer: u32 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidChannels { channels: u16 },
    InvalidWatermarks { low: u32, high: u32, buffer: u32 },
    InvalidPrebufferTarget { target: u32, buffer: u32 },
    InvalidBurstCap { burst: u32, buffer: u32 },
    ZeroUnderrunThreshold,
    ZeroMaxRecoveryAttempts,
    ZeroWaitTimeout,
    NonMonotonicTimestamp { previous_us: u64, current_us: u64 },
    InvalidRecoveryTransition { state: UnderrunRecoveryState },
    DeviceAlreadyQuarantined,
}

impl PaddingSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroBufferFrames => String::from("缓冲区总帧数必须大于零"),
            Self::ZeroPeriodFrames => String::from("事件驱动周期帧数必须大于零"),
            Self::PeriodExceedsBuffer { period, buffer } => {
                format!("周期帧数 {period} 超出缓冲区总帧数 {buffer}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率 {sample_rate_hz} Hz 不在有效范围 8000..=384000 内")
            }
            Self::InvalidChannels { channels } => {
                format!("声道数 {channels} 不在有效范围 1..=64 内")
            }
            Self::InvalidWatermarks { low, high, buffer } => {
                format!("水位阈值无效：低水位 {low}、高水位 {high} 必须满足 low < high <= {buffer}")
            }
            Self::InvalidPrebufferTarget { target, buffer } => {
                format!("预缓冲目标帧数 {target} 必须大于零且不超过总帧数 {buffer}")
            }
            Self::InvalidBurstCap { burst, buffer } => {
                format!("单次补帧上限 {burst} 必须大于零且不超过总帧数 {buffer}")
            }
            Self::ZeroUnderrunThreshold => String::from("连续欠载触发阈值必须大于零"),
            Self::ZeroMaxRecoveryAttempts => String::from("最大恢复尝试次数必须大于零"),
            Self::ZeroWaitTimeout => String::from("事件等待超时时间必须大于零"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => format!("回调时间戳倒退：上一时刻 {previous_us} us，当前时刻 {current_us} us"),
            Self::InvalidRecoveryTransition { state } => {
                format!("当前状态「{}」不允许执行重开完成转换", state.label_zh())
            }
            Self::DeviceAlreadyQuarantined => String::from("设备已处于隔离状态，请先执行人工复位"),
        }
    }
}

impl fmt::Display for PaddingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl core::error::Error for PaddingSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiPaddingConfig {
    pub buffer_frame_count: u32,
    pub period_frames: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub share_mode: WasapiShareMode,
    pub direction: WasapiStreamDirection,
    pub low_watermark_frames: u32,
    pub high_watermark_frames: u32,
    pub max_writable_burst_frames: u32,
    pub consecutive_underrun_threshold: u32,
    pub max_recovery_attempts: u32,
    pub prebuffer_target_frames: u32,
    pub wait_timeout_ms: u32,
    pub healthy_callbacks_to_recover: u32,
    pub max_recorded_underruns: usize,
}

impl WasapiPaddingConfig {
    pub fn default_low_latency(sample_rate_hz: u32, share_mode: WasapiShareMode) -> Self {
        let period_frames = match share_mode {
            WasapiShareMode::Shared => (sample_rate_hz / 100).max(1),
            WasapiShareMode::Exclusive => (sample_rate_hz / 200).max(1),
        };
        let buffer_frame_count = period_frames.saturating_mul(4);
        let low_watermark_frames = period_frames;
        let high_watermark_frames = period_frames.saturating_mul(3);
        let prebuffer_target_frames = period_frames.saturating_mul(2);
        let max_writable_burst_frames = period_frames.saturating_mul(2);
        let period_us = u64::from(period_frames)
            .saturating_mul(1_000_000)
            .saturating_div(u64::from(sample_rate_hz.max(1)));
        let wait_timeout_ms = ((period_us.saturating_mul(3)) / 1000).max(10) as u32;
        Self {
            buffer_frame_count,
            period_frames,
            sample_rate_hz,
            channels: 2,
            share_mode,
            direction: WasapiStreamDirection::Render,
            low_watermark_frames,
            high_watermark_frames,
            max_writable_burst_frames,
            consecutive_underrun_threshold: 3,
            max_recovery_attempts: 4,
            prebuffer_target_frames,
            wait_timeout_ms,
            healthy_callbacks_to_recover: 8,
            max_recorded_underruns: 64,
        }
    }

    pub fn validate(&self) -> Result<(), PaddingSpecError> {
        if self.buffer_frame_count == 0 {
            return Err(PaddingSpecError::ZeroBufferFrames);
        }
        if self.period_frames == 0 {
            return Err(PaddingSpecError::ZeroPeriodFrames);
        }
        if self.period_frames > self.buffer_frame_count {
            return Err(PaddingSpecError::PeriodExceedsBuffer {
                period: self.period_frames,
                buffer: self.buffer_frame_count,
            });
        }
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PaddingSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(1..=64).contains(&self.channels) {
            return Err(PaddingSpecError::InvalidChannels {
                channels: self.channels,
            });
        }
        if self.low_watermark_frames >= self.high_watermark_frames
            || self.high_watermark_frames > self.buffer_frame_count
        {
            return Err(PaddingSpecError::InvalidWatermarks {
                low: self.low_watermark_frames,
                high: self.high_watermark_frames,
                buffer: self.buffer_frame_count,
            });
        }
        if self.prebuffer_target_frames == 0
            || self.prebuffer_target_frames > self.buffer_frame_count
        {
            return Err(PaddingSpecError::InvalidPrebufferTarget {
                target: self.prebuffer_target_frames,
                buffer: self.buffer_frame_count,
            });
        }
        if self.max_writable_burst_frames == 0
            || self.max_writable_burst_frames > self.buffer_frame_count
        {
            return Err(PaddingSpecError::InvalidBurstCap {
                burst: self.max_writable_burst_frames,
                buffer: self.buffer_frame_count,
            });
        }
        if self.consecutive_underrun_threshold == 0 {
            return Err(PaddingSpecError::ZeroUnderrunThreshold);
        }
        if self.max_recovery_attempts == 0 {
            return Err(PaddingSpecError::ZeroMaxRecoveryAttempts);
        }
        if self.wait_timeout_ms == 0 {
            return Err(PaddingSpecError::ZeroWaitTimeout);
        }
        Ok(())
    }

    pub fn frames_to_us(&self, frames: u32) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        u64::from(frames)
            .saturating_mul(1_000_000)
            .saturating_div(u64::from(self.sample_rate_hz))
    }

    pub fn fill_ratio_bps(&self, current_padding_frames: u32) -> u32 {
        if self.buffer_frame_count == 0 {
            return 0;
        }
        let ratio = u64::from(current_padding_frames)
            .saturating_mul(10_000)
            .saturating_div(u64::from(self.buffer_frame_count));
        ratio.min(10_000) as u32
    }

    pub fn classify_zone(&self, current_padding_frames: u32) -> PaddingZone {
        if current_padding_frames > self.buffer_frame_count {
            return PaddingZone::Overflow;
        }
        if current_padding_frames == 0 {
            return PaddingZone::Underrun;
        }
        if current_padding_frames < self.low_watermark_frames {
            return PaddingZone::CriticalLow;
        }
        if current_padding_frames <= self.high_watermark_frames {
            return PaddingZone::Optimal;
        }
        PaddingZone::High
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddingSnapshot {
    pub current_padding_frames: u32,
    pub timestamp_us: u64,
    pub event_kind: CallbackEventKind,
    pub callback_duration_us: u64,
    pub reported_glitches: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaddingDecision {
    pub zone: PaddingZone,
    pub state_before: UnderrunRecoveryState,
    pub state_after: UnderrunRecoveryState,
    pub available_frames: u32,
    pub recommended_frames: u32,
    pub fill_ratio_bps: u32,
    pub estimated_latency_us: u64,
    pub action: RecoveryAction,
    pub silence_pad_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiPaddingTracker {
    config: WasapiPaddingConfig,
    state: UnderrunRecoveryState,
    total_callbacks: u64,
    underrun_count: u64,
    overflow_count: u64,
    timeout_count: u64,
    consecutive_underruns: u32,
    consecutive_healthy: u32,
    recovery_attempts: u32,
    min_padding_seen: u32,
    max_padding_seen: u32,
    last_timestamp_us: Option<u64>,
    total_silence_frames: u64,
    zone_counts: BTreeMap<PaddingZone, u64>,
    underrun_timestamps: BTreeSet<u64>,
}

impl WasapiPaddingTracker {
    pub fn new(config: WasapiPaddingConfig) -> Result<Self, PaddingSpecError> {
        config.validate()?;
        let initial_min = config.buffer_frame_count;
        Ok(Self {
            config,
            state: UnderrunRecoveryState::Healthy,
            total_callbacks: 0,
            underrun_count: 0,
            overflow_count: 0,
            timeout_count: 0,
            consecutive_underruns: 0,
            consecutive_healthy: 0,
            recovery_attempts: 0,
            min_padding_seen: initial_min,
            max_padding_seen: 0,
            last_timestamp_us: None,
            total_silence_frames: 0,
            zone_counts: BTreeMap::new(),
            underrun_timestamps: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &WasapiPaddingConfig {
        &self.config
    }

    pub fn state(&self) -> UnderrunRecoveryState {
        self.state
    }

    pub fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub fn underrun_count(&self) -> u64 {
        self.underrun_count
    }

    pub fn overflow_count(&self) -> u64 {
        self.overflow_count
    }

    pub fn timeout_count(&self) -> u64 {
        self.timeout_count
    }

    pub fn recovery_attempts(&self) -> u32 {
        self.recovery_attempts
    }

    pub fn total_silence_frames(&self) -> u64 {
        self.total_silence_frames
    }

    pub fn min_padding_seen(&self) -> u32 {
        self.min_padding_seen
    }

    pub fn max_padding_seen(&self) -> u32 {
        self.max_padding_seen
    }

    pub fn zone_counts(&self) -> &BTreeMap<PaddingZone, u64> {
        &self.zone_counts
    }

    pub fn underrun_timestamps(&self) -> &BTreeSet<u64> {
        &self.underrun_timestamps
    }

    pub fn process_callback(
        &mut self,
        snap: PaddingSnapshot,
    ) -> Result<PaddingDecision, PaddingSpecError> {
        if self.state == UnderrunRecoveryState::Quarantined {
            return Err(PaddingSpecError::DeviceAlreadyQuarantined);
        }
        if let Some(prev) = self.last_timestamp_us
            && snap.timestamp_us < prev
        {
            return Err(PaddingSpecError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: snap.timestamp_us,
            });
        }
        self.last_timestamp_us = Some(snap.timestamp_us);
        self.total_callbacks = self.total_callbacks.saturating_add(1);

        let clamped_padding = snap
            .current_padding_frames
            .min(self.config.buffer_frame_count);
        if clamped_padding < self.min_padding_seen {
            self.min_padding_seen = clamped_padding;
        }
        if snap.current_padding_frames > self.max_padding_seen {
            self.max_padding_seen = snap.current_padding_frames;
        }

        let zone = self.config.classify_zone(snap.current_padding_frames);
        let entry = self.zone_counts.entry(zone).or_insert(0);
        *entry = entry.saturating_add(1);

        let available_frames = match self.config.direction {
            WasapiStreamDirection::Render => self
                .config
                .buffer_frame_count
                .saturating_sub(clamped_padding),
            WasapiStreamDirection::Capture => clamped_padding,
        };
        let fill_ratio_bps = self.config.fill_ratio_bps(snap.current_padding_frames);
        let estimated_latency_us = self.config.frames_to_us(clamped_padding);
        let state_before = self.state;

        if snap.event_kind == CallbackEventKind::DeviceLost {
            self.recovery_attempts = self.recovery_attempts.saturating_add(1);
            self.state = if self.recovery_attempts >= self.config.max_recovery_attempts {
                UnderrunRecoveryState::Quarantined
            } else {
                UnderrunRecoveryState::FallbackSilence
            };
            let action = if self.state == UnderrunRecoveryState::Quarantined {
                RecoveryAction::QuarantineDevice
            } else {
                RecoveryAction::OutputSilenceAndReopen
            };
            let silence = self.config.period_frames;
            self.total_silence_frames =
                self.total_silence_frames.saturating_add(u64::from(silence));
            return Ok(PaddingDecision {
                zone,
                state_before,
                state_after: self.state,
                available_frames,
                recommended_frames: 0,
                fill_ratio_bps,
                estimated_latency_us,
                action,
                silence_pad_frames: silence,
            });
        }

        if snap.event_kind == CallbackEventKind::FormatChanged
            || snap.event_kind == CallbackEventKind::StreamReset
        {
            self.consecutive_underruns = 0;
            self.consecutive_healthy = 0;
            self.state = UnderrunRecoveryState::Recovering;
            let prebuffer = self
                .config
                .prebuffer_target_frames
                .min(available_frames.max(self.config.period_frames));
            return Ok(PaddingDecision {
                zone,
                state_before,
                state_after: self.state,
                available_frames,
                recommended_frames: prebuffer,
                fill_ratio_bps,
                estimated_latency_us,
                action: RecoveryAction::PrebufferReset,
                silence_pad_frames: 0,
            });
        }

        if snap.event_kind == CallbackEventKind::WaitTimeout {
            self.timeout_count = self.timeout_count.saturating_add(1);
            self.record_underrun(snap.timestamp_us);
            return Ok(self.handle_fault(
                zone,
                state_before,
                available_frames,
                fill_ratio_bps,
                estimated_latency_us,
            ));
        }

        match zone {
            PaddingZone::Underrun => {
                self.record_underrun(snap.timestamp_us);
                Ok(self.handle_fault(
                    zone,
                    state_before,
                    available_frames,
                    fill_ratio_bps,
                    estimated_latency_us,
                ))
            }
            PaddingZone::CriticalLow => {
                self.consecutive_healthy = 0;
                if snap.reported_glitches > 0 {
                    self.record_underrun(snap.timestamp_us);
                }
                let deficit = self
                    .config
                    .prebuffer_target_frames
                    .saturating_sub(clamped_padding);
                let boost = self
                    .config
                    .period_frames
                    .saturating_add(deficit)
                    .min(self.config.max_writable_burst_frames)
                    .min(available_frames);
                if self.state == UnderrunRecoveryState::Healthy {
                    self.state = UnderrunRecoveryState::Debouncing;
                }
                Ok(PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: boost,
                    fill_ratio_bps,
                    estimated_latency_us,
                    action: RecoveryAction::WriteBoostedBlock,
                    silence_pad_frames: 0,
                })
            }
            PaddingZone::Optimal => {
                self.consecutive_underruns = 0;
                self.consecutive_healthy = self.consecutive_healthy.saturating_add(1);
                if self.state == UnderrunRecoveryState::Debouncing
                    || (self.state == UnderrunRecoveryState::Recovering
                        && self.consecutive_healthy >= self.config.healthy_callbacks_to_recover)
                {
                    self.state = UnderrunRecoveryState::Healthy;
                    self.recovery_attempts = 0;
                }
                let nominal = self.config.period_frames.min(available_frames);
                Ok(PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: nominal,
                    fill_ratio_bps,
                    estimated_latency_us,
                    action: RecoveryAction::WriteNominalBlock,
                    silence_pad_frames: 0,
                })
            }
            PaddingZone::High => {
                self.consecutive_underruns = 0;
                self.consecutive_healthy = self.consecutive_healthy.saturating_add(1);
                let action = match self.config.direction {
                    WasapiStreamDirection::Render => RecoveryAction::None,
                    WasapiStreamDirection::Capture => RecoveryAction::WriteBoostedBlock,
                };
                let recommended = match self.config.direction {
                    WasapiStreamDirection::Render => 0,
                    WasapiStreamDirection::Capture => {
                        available_frames.min(self.config.max_writable_burst_frames)
                    }
                };
                Ok(PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: recommended,
                    fill_ratio_bps,
                    estimated_latency_us,
                    action,
                    silence_pad_frames: 0,
                })
            }
            PaddingZone::Overflow => {
                self.overflow_count = self.overflow_count.saturating_add(1);
                self.consecutive_healthy = 0;
                self.state = UnderrunRecoveryState::Recovering;
                let action = match self.config.direction {
                    WasapiStreamDirection::Render => RecoveryAction::PrebufferReset,
                    WasapiStreamDirection::Capture => RecoveryAction::WriteBoostedBlock,
                };
                Ok(PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: self
                        .config
                        .prebuffer_target_frames
                        .min(self.config.buffer_frame_count),
                    fill_ratio_bps,
                    estimated_latency_us,
                    action,
                    silence_pad_frames: 0,
                })
            }
        }
    }

    pub fn complete_reopen(
        &mut self,
        success: bool,
        timestamp_us: u64,
    ) -> Result<UnderrunRecoveryState, PaddingSpecError> {
        if self.state != UnderrunRecoveryState::FallbackSilence {
            return Err(PaddingSpecError::InvalidRecoveryTransition { state: self.state });
        }
        if let Some(prev) = self.last_timestamp_us
            && timestamp_us < prev
        {
            return Err(PaddingSpecError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        self.last_timestamp_us = Some(timestamp_us);
        if success {
            self.state = UnderrunRecoveryState::Recovering;
            self.consecutive_underruns = 0;
            self.consecutive_healthy = 0;
        } else {
            self.recovery_attempts = self.recovery_attempts.saturating_add(1);
            if self.recovery_attempts >= self.config.max_recovery_attempts {
                self.state = UnderrunRecoveryState::Quarantined;
            }
        }
        Ok(self.state)
    }

    pub fn manual_reset(&mut self) {
        self.state = UnderrunRecoveryState::Healthy;
        self.consecutive_underruns = 0;
        self.consecutive_healthy = 0;
        self.recovery_attempts = 0;
        self.last_timestamp_us = None;
        self.min_padding_seen = self.config.buffer_frame_count;
        self.max_padding_seen = 0;
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "WASAPI{}[{}] 状态={} 回调={} 欠载={} 溢出={} 超时={} 静音帧={}",
            self.config.direction.label_zh(),
            self.config.share_mode.label_zh(),
            self.state.label_zh(),
            self.total_callbacks,
            self.underrun_count,
            self.overflow_count,
            self.timeout_count,
            self.total_silence_frames
        )
    }

    pub fn fingerprint_hex(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let mix = |h: &mut u64, value: u64| {
            for b in value.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        mix(&mut hash, u64::from(self.config.buffer_frame_count));
        mix(&mut hash, u64::from(self.config.period_frames));
        mix(&mut hash, u64::from(self.config.sample_rate_hz));
        mix(&mut hash, self.total_callbacks);
        mix(&mut hash, self.underrun_count);
        mix(&mut hash, self.overflow_count);
        mix(&mut hash, self.timeout_count);
        mix(&mut hash, self.total_silence_frames);
        mix(&mut hash, self.state as u64);
        format!("{hash:016x}")
    }

    fn record_underrun(&mut self, timestamp_us: u64) {
        self.underrun_count = self.underrun_count.saturating_add(1);
        self.consecutive_underruns = self.consecutive_underruns.saturating_add(1);
        self.consecutive_healthy = 0;
        if self.config.max_recorded_underruns > 0 {
            self.underrun_timestamps.insert(timestamp_us);
            while self.underrun_timestamps.len() > self.config.max_recorded_underruns {
                if let Some(oldest) = self.underrun_timestamps.iter().next().copied() {
                    self.underrun_timestamps.remove(&oldest);
                } else {
                    break;
                }
            }
        }
    }

    fn handle_fault(
        &mut self,
        zone: PaddingZone,
        state_before: UnderrunRecoveryState,
        available_frames: u32,
        fill_ratio_bps: u32,
        estimated_latency_us: u64,
    ) -> PaddingDecision {
        if self.consecutive_underruns >= self.config.consecutive_underrun_threshold {
            self.recovery_attempts = self.recovery_attempts.saturating_add(1);
            if self.recovery_attempts >= self.config.max_recovery_attempts {
                self.state = UnderrunRecoveryState::Quarantined;
                let silence = self.config.period_frames;
                self.total_silence_frames =
                    self.total_silence_frames.saturating_add(u64::from(silence));
                PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: 0,
                    fill_ratio_bps,
                    estimated_latency_us,
                    action: RecoveryAction::QuarantineDevice,
                    silence_pad_frames: silence,
                }
            } else {
                self.state = UnderrunRecoveryState::FallbackSilence;
                let silence = self.config.period_frames;
                self.total_silence_frames =
                    self.total_silence_frames.saturating_add(u64::from(silence));
                PaddingDecision {
                    zone,
                    state_before,
                    state_after: self.state,
                    available_frames,
                    recommended_frames: self
                        .config
                        .prebuffer_target_frames
                        .min(self.config.buffer_frame_count),
                    fill_ratio_bps,
                    estimated_latency_us,
                    action: RecoveryAction::OutputSilenceAndReopen,
                    silence_pad_frames: silence,
                }
            }
        } else {
            self.state = UnderrunRecoveryState::Debouncing;
            let boost = self
                .config
                .prebuffer_target_frames
                .min(self.config.max_writable_burst_frames)
                .min(available_frames.max(self.config.period_frames));
            let silence = self.config.period_frames;
            self.total_silence_frames =
                self.total_silence_frames.saturating_add(u64::from(silence));
            PaddingDecision {
                zone,
                state_before,
                state_after: self.state,
                available_frames,
                recommended_frames: boost,
                fill_ratio_bps,
                estimated_latency_us,
                action: RecoveryAction::PrebufferReset,
                silence_pad_frames: silence,
            }
        }
    }
}

#[cfg(test)]
mod tests;
