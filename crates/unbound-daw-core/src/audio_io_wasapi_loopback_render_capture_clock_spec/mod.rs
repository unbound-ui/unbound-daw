use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const HNS_PER_SECOND: u64 = 10_000_000;
const MS_PER_SECOND: u64 = 1_000;
const HNS_PER_MS: u64 = 10_000;
const FLAG_DATA_DISCONTINUITY: u32 = 0x1;
const FLAG_SILENT: u32 = 0x2;
const FLAG_TIMESTAMP_ERROR: u32 = 0x4;
const VALID_FLAGS_MASK: u32 = FLAG_DATA_DISCONTINUITY | FLAG_SILENT | FLAG_TIMESTAMP_ERROR;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_PERIOD_FRAMES: u32 = 16;
const MAX_PERIOD_FRAMES: u32 = 65_536;
const MAX_DRIFT_PPM_LIMIT: f64 = 5_000.0;
const MAX_SILENCE_GAP_MS: u64 = 10_000;
const MAX_SESSIONS: usize = 64;
const PPM_SCALE: f64 = 1_000_000.0;
const FADE_OUT_FLOOR: f32 = 1.0e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum LoopbackClockError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidPeriodFrames(u32),
    InvalidMaxDriftPpm(f64),
    InvalidSilenceGapMs(u64),
    NonMonotonicTimestamp {
        previous_hns: u64,
        current_hns: u64,
    },
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    InvalidPacketFlags(u32),
    BufferFrameMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidDriftThreshold {
        field: &'static str,
        value: u32,
    },
    ThresholdOrderInvalid {
        silence_frames: u32,
        resync_frames: u32,
    },
    StreamNotRunning(LoopbackStreamState),
    InvalidStateTransition {
        from: LoopbackStreamState,
        to: LoopbackStreamState,
    },
    EmptySessionId,
    DuplicateSession(String),
    UnknownSession(String),
    SessionLimitExceeded(usize),
    Overflow(&'static str),
}

impl fmt::Display for LoopbackClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出合法范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidChannelCount(ch) => {
                write!(
                    f,
                    "声道数 {ch} 超出合法范围（{MIN_CHANNELS}..={MAX_CHANNELS}）"
                )
            }
            Self::InvalidPeriodFrames(frames) => {
                write!(
                    f,
                    "周期帧数 {frames} 超出合法范围（{MIN_PERIOD_FRAMES}..={MAX_PERIOD_FRAMES}）"
                )
            }
            Self::InvalidMaxDriftPpm(ppm) => {
                write!(
                    f,
                    "最大漂移容限 {ppm} ppm 非法（要求有限且在 0.0..={MAX_DRIFT_PPM_LIMIT} 之间）"
                )
            }
            Self::InvalidSilenceGapMs(ms) => {
                write!(
                    f,
                    "静音填充间隔 {ms} ms 超出合法范围（1..={MAX_SILENCE_GAP_MS} ms）"
                )
            }
            Self::NonMonotonicTimestamp {
                previous_hns,
                current_hns,
            } => {
                write!(
                    f,
                    "时间戳非单调递增：上一位置 {previous_hns} hns，当前位置 {current_hns} hns"
                )
            }
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 包含非有限数值：{value}")
            }
            Self::InvalidPacketFlags(bits) => {
                write!(f, "捕获数据包标志位包含未知位：0x{bits:08x}")
            }
            Self::BufferFrameMismatch { expected, actual } => {
                write!(
                    f,
                    "输出缓冲区长度不匹配：期望至少 {expected} 采样，实际 {actual} 采样"
                )
            }
            Self::InvalidDriftThreshold { field, value } => {
                write!(f, "漂移阈值字段 {field} 必须大于 0，当前为 {value}")
            }
            Self::ThresholdOrderInvalid {
                silence_frames,
                resync_frames,
            } => {
                write!(
                    f,
                    "硬重同步阈值 {resync_frames} 帧必须大于等于静音填充阈值 {silence_frames} 帧"
                )
            }
            Self::StreamNotRunning(state) => {
                write!(f, "环回采集流当前处于 {:?} 状态，无法处理音频包", state)
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法的流状态迁移：无法从 {:?} 切换至 {:?}", from, to)
            }
            Self::EmptySessionId => write!(f, "会话标识不能为空"),
            Self::DuplicateSession(id) => write!(f, "环回采集会话已存在：{id}"),
            Self::UnknownSession(id) => write!(f, "未找到环回采集会话：{id}"),
            Self::SessionLimitExceeded(limit) => {
                write!(f, "环回采集会话数量已达上限（最大 {limit}）")
            }
            Self::Overflow(context) => write!(f, "时钟换算发生整数溢出：{context}"),
        }
    }
}

impl Error for LoopbackClockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopbackStreamState {
    Stopped,
    Priming,
    Running,
    Draining,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockDomain {
    RenderEndpoint,
    QpcMonotonic,
    SampleFrameCounter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilenceFillStrategy {
    ZeroFillExact,
    FadeInZeroFill,
    HoldLastDecay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriftAction {
    InSync,
    InsertSilenceFrames(u32),
    DropDuplicateFrames(u32),
    ResampleTrimPpm(f64),
    HardResync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapturePacketFlags {
    pub data_discontinuity: bool,
    pub silent: bool,
    pub timestamp_error: bool,
}

impl CapturePacketFlags {
    pub fn none() -> Self {
        Self {
            data_discontinuity: false,
            silent: false,
            timestamp_error: false,
        }
    }

    pub fn from_raw_bits(bits: u32) -> Result<Self, LoopbackClockError> {
        if (bits & !VALID_FLAGS_MASK) != 0 {
            return Err(LoopbackClockError::InvalidPacketFlags(bits));
        }
        Ok(Self {
            data_discontinuity: (bits & FLAG_DATA_DISCONTINUITY) != 0,
            silent: (bits & FLAG_SILENT) != 0,
            timestamp_error: (bits & FLAG_TIMESTAMP_ERROR) != 0,
        })
    }

    pub fn to_raw_bits(self) -> u32 {
        let mut bits = 0_u32;
        if self.data_discontinuity {
            bits |= FLAG_DATA_DISCONTINUITY;
        }
        if self.silent {
            bits |= FLAG_SILENT;
        }
        if self.timestamp_error {
            bits |= FLAG_TIMESTAMP_ERROR;
        }
        bits
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackClockConfig {
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub period_frames: u32,
    pub max_drift_ppm: f64,
    pub silence_fill_threshold_frames: u32,
    pub hard_resync_threshold_frames: u32,
    pub idle_silence_gap_ms: u64,
    pub silence_strategy: SilenceFillStrategy,
    pub compensate_render_idle: bool,
}

impl Default for LoopbackClockConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            channel_count: 2,
            period_frames: 480,
            max_drift_ppm: 100.0,
            silence_fill_threshold_frames: 48,
            hard_resync_threshold_frames: 4_800,
            idle_silence_gap_ms: 20,
            silence_strategy: SilenceFillStrategy::FadeInZeroFill,
            compensate_render_idle: true,
        }
    }
}

impl LoopbackClockConfig {
    pub fn validate(&self) -> Result<(), LoopbackClockError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LoopbackClockError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channel_count < MIN_CHANNELS || self.channel_count > MAX_CHANNELS {
            return Err(LoopbackClockError::InvalidChannelCount(self.channel_count));
        }
        if self.period_frames < MIN_PERIOD_FRAMES || self.period_frames > MAX_PERIOD_FRAMES {
            return Err(LoopbackClockError::InvalidPeriodFrames(self.period_frames));
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm < 0.0
            || self.max_drift_ppm > MAX_DRIFT_PPM_LIMIT
        {
            return Err(LoopbackClockError::InvalidMaxDriftPpm(self.max_drift_ppm));
        }
        if self.silence_fill_threshold_frames == 0 {
            return Err(LoopbackClockError::InvalidDriftThreshold {
                field: "silence_fill_threshold_frames",
                value: self.silence_fill_threshold_frames,
            });
        }
        if self.hard_resync_threshold_frames == 0 {
            return Err(LoopbackClockError::InvalidDriftThreshold {
                field: "hard_resync_threshold_frames",
                value: self.hard_resync_threshold_frames,
            });
        }
        if self.hard_resync_threshold_frames < self.silence_fill_threshold_frames {
            return Err(LoopbackClockError::ThresholdOrderInvalid {
                silence_frames: self.silence_fill_threshold_frames,
                resync_frames: self.hard_resync_threshold_frames,
            });
        }
        if self.idle_silence_gap_ms == 0 || self.idle_silence_gap_ms > MAX_SILENCE_GAP_MS {
            return Err(LoopbackClockError::InvalidSilenceGapMs(
                self.idle_silence_gap_ms,
            ));
        }
        Ok(())
    }

    pub fn frames_to_hns(&self, frames: u64) -> Result<u64, LoopbackClockError> {
        let rate = u64::from(self.sample_rate_hz);
        if rate == 0 {
            return Err(LoopbackClockError::InvalidSampleRate(self.sample_rate_hz));
        }
        let numerator = u128::from(frames)
            .checked_mul(u128::from(HNS_PER_SECOND))
            .ok_or(LoopbackClockError::Overflow("帧转 hns 乘法溢出"))?;
        let result = numerator / u128::from(rate);
        u64::try_from(result).map_err(|_| LoopbackClockError::Overflow("帧转 hns 结果溢出"))
    }

    pub fn hns_to_frames(&self, hns: u64) -> Result<u64, LoopbackClockError> {
        let rate = u64::from(self.sample_rate_hz);
        if rate == 0 {
            return Err(LoopbackClockError::InvalidSampleRate(self.sample_rate_hz));
        }
        let numerator = u128::from(hns)
            .checked_mul(u128::from(rate))
            .ok_or(LoopbackClockError::Overflow("hns 转帧乘法溢出"))?;
        let result = numerator / u128::from(HNS_PER_SECOND);
        u64::try_from(result).map_err(|_| LoopbackClockError::Overflow("hns 转帧结果溢出"))
    }

    pub fn period_latency_ms(&self) -> f64 {
        (f64::from(self.period_frames) * MS_PER_SECOND as f64) / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderClockAnchor {
    pub qpc_position_hns: u64,
    pub device_position_frames: u64,
    pub render_frequency_hz: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapturePacketDescriptor {
    pub sequence: u64,
    pub frame_count: u32,
    pub device_position_frames: u64,
    pub qpc_position_hns: u64,
    pub flags: CapturePacketFlags,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentDecision {
    pub expected_frame: u64,
    pub actual_frame: u64,
    pub gap_frames: i64,
    pub estimated_drift_ppm: f64,
    pub silence_frames_injected: u32,
    pub dropped_frames: u32,
    pub discontinuity_detected: bool,
    pub timestamp_unreliable: bool,
    pub action: DriftAction,
    pub requires_fade_in: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilenceFillEvent {
    pub sequence: u64,
    pub start_frame: u64,
    pub frame_count: u32,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoopbackClockMetrics {
    pub packets_processed: u64,
    pub frames_captured: u64,
    pub silent_packets: u64,
    pub silence_frames_inserted: u64,
    pub duplicate_frames_dropped: u64,
    pub discontinuity_events: u64,
    pub timestamp_errors: u64,
    pub hard_resyncs: u64,
    pub peak_abs_drift_ppm: f64,
    pub max_gap_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackClockAuditReport {
    pub state: LoopbackStreamState,
    pub primary_domain: ClockDomain,
    pub is_drift_within_budget: bool,
    pub has_unrecovered_errors: bool,
    pub effective_latency_ms: f64,
    pub summary_counts: BTreeMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct LoopbackClockAligner {
    config: LoopbackClockConfig,
    state: LoopbackStreamState,
    anchor: Option<RenderClockAnchor>,
    last_qpc_hns: u64,
    expected_next_frame: u64,
    next_poll_sequence: u64,
    metrics: LoopbackClockMetrics,
    silence_events: Vec<SilenceFillEvent>,
    flagged_sequences: BTreeSet<u64>,
}

impl LoopbackClockAligner {
    pub fn new(config: LoopbackClockConfig) -> Result<Self, LoopbackClockError> {
        config.validate()?;
        Ok(Self {
            config,
            state: LoopbackStreamState::Stopped,
            anchor: None,
            last_qpc_hns: 0,
            expected_next_frame: 0,
            next_poll_sequence: 1,
            metrics: LoopbackClockMetrics::default(),
            silence_events: Vec::new(),
            flagged_sequences: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &LoopbackClockConfig {
        &self.config
    }

    pub fn state(&self) -> LoopbackStreamState {
        self.state
    }

    pub fn anchor(&self) -> Option<RenderClockAnchor> {
        self.anchor
    }

    pub fn expected_next_frame(&self) -> u64 {
        self.expected_next_frame
    }

    pub fn metrics(&self) -> &LoopbackClockMetrics {
        &self.metrics
    }

    pub fn silence_events(&self) -> &[SilenceFillEvent] {
        &self.silence_events
    }

    pub fn flagged_sequences(&self) -> &BTreeSet<u64> {
        &self.flagged_sequences
    }

    pub fn transition_to(&mut self, target: LoopbackStreamState) -> Result<(), LoopbackClockError> {
        let allowed = matches!(
            (self.state, target),
            (LoopbackStreamState::Stopped, LoopbackStreamState::Priming)
                | (LoopbackStreamState::Priming, LoopbackStreamState::Running)
                | (LoopbackStreamState::Priming, LoopbackStreamState::Stopped)
                | (LoopbackStreamState::Running, LoopbackStreamState::Draining)
                | (LoopbackStreamState::Running, LoopbackStreamState::Stopped)
                | (LoopbackStreamState::Draining, LoopbackStreamState::Stopped)
                | (LoopbackStreamState::Faulted, LoopbackStreamState::Stopped)
                | (_, LoopbackStreamState::Faulted)
        );
        if !allowed {
            return Err(LoopbackClockError::InvalidStateTransition {
                from: self.state,
                to: target,
            });
        }
        self.state = target;
        Ok(())
    }

    pub fn start(&mut self, anchor: RenderClockAnchor) -> Result<(), LoopbackClockError> {
        if anchor.render_frequency_hz == 0 {
            return Err(LoopbackClockError::InvalidSampleRate(0));
        }
        if self.state == LoopbackStreamState::Stopped {
            self.transition_to(LoopbackStreamState::Priming)?;
        }
        self.transition_to(LoopbackStreamState::Running)?;
        self.anchor = Some(anchor);
        self.last_qpc_hns = anchor.qpc_position_hns;
        self.expected_next_frame = anchor.device_position_frames;
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), LoopbackClockError> {
        if self.state == LoopbackStreamState::Stopped {
            return Ok(());
        }
        self.transition_to(LoopbackStreamState::Stopped)?;
        Ok(())
    }

    pub fn compute_drift_ppm(
        &self,
        captured_frames: u64,
        elapsed_hns: u64,
    ) -> Result<f64, LoopbackClockError> {
        if elapsed_hns == 0 {
            return Ok(0.0);
        }
        let expected_frames = self.config.hns_to_frames(elapsed_hns)?;
        if expected_frames == 0 {
            return Ok(0.0);
        }
        let delta = (captured_frames as f64) - (expected_frames as f64);
        let ppm = (delta / (expected_frames as f64)) * PPM_SCALE;
        if !ppm.is_finite() {
            return Err(LoopbackClockError::NonFiniteValue {
                field: "estimated_drift_ppm",
                value: ppm,
            });
        }
        Ok(ppm)
    }

    pub fn process_packet(
        &mut self,
        packet: &CapturePacketDescriptor,
    ) -> Result<AlignmentDecision, LoopbackClockError> {
        if self.state != LoopbackStreamState::Running {
            return Err(LoopbackClockError::StreamNotRunning(self.state));
        }
        if packet.qpc_position_hns < self.last_qpc_hns {
            return Err(LoopbackClockError::NonMonotonicTimestamp {
                previous_hns: self.last_qpc_hns,
                current_hns: packet.qpc_position_hns,
            });
        }

        let expected = self.expected_next_frame;
        let actual = packet.device_position_frames;
        let gap_i128 = i128::from(actual) - i128::from(expected);
        let gap_frames = i64::try_from(gap_i128)
            .map_err(|_| LoopbackClockError::Overflow("计算帧偏移差值溢出"))?;

        let elapsed_since_anchor = match self.anchor {
            Some(anchor) => packet
                .qpc_position_hns
                .saturating_sub(anchor.qpc_position_hns),
            None => 0,
        };
        let total_frames_since_anchor = match self.anchor {
            Some(anchor) => actual.saturating_sub(anchor.device_position_frames),
            None => 0,
        };
        let drift_ppm = self.compute_drift_ppm(total_frames_since_anchor, elapsed_since_anchor)?;
        let abs_drift = drift_ppm.abs();
        if abs_drift > self.metrics.peak_abs_drift_ppm {
            self.metrics.peak_abs_drift_ppm = abs_drift;
        }

        let discontinuity = packet.flags.data_discontinuity;
        let ts_error = packet.flags.timestamp_error;
        if discontinuity {
            self.metrics.discontinuity_events = self.metrics.discontinuity_events.saturating_add(1);
            self.flagged_sequences.insert(packet.sequence);
        }
        if ts_error {
            self.metrics.timestamp_errors = self.metrics.timestamp_errors.saturating_add(1);
            self.flagged_sequences.insert(packet.sequence);
        }
        if packet.flags.silent {
            self.metrics.silent_packets = self.metrics.silent_packets.saturating_add(1);
        }

        let abs_gap = gap_frames.unsigned_abs();
        if abs_gap > self.metrics.max_gap_frames {
            self.metrics.max_gap_frames = abs_gap;
        }

        let mut silence_injected = 0_u32;
        let mut dropped_frames = 0_u32;
        let mut requires_fade_in = false;

        let action = if ts_error && discontinuity {
            self.metrics.hard_resyncs = self.metrics.hard_resyncs.saturating_add(1);
            requires_fade_in = true;
            DriftAction::HardResync
        } else if abs_gap >= u64::from(self.config.hard_resync_threshold_frames) {
            self.metrics.hard_resyncs = self.metrics.hard_resyncs.saturating_add(1);
            requires_fade_in = true;
            if gap_frames > 0 {
                let capped =
                    u32::try_from(abs_gap).unwrap_or(self.config.hard_resync_threshold_frames);
                self.silence_events.push(SilenceFillEvent {
                    sequence: packet.sequence,
                    start_frame: expected,
                    frame_count: capped,
                    reason: String::from("渲染时钟跳变超过硬重同步阈值，执行对齐重置"),
                });
            }
            DriftAction::HardResync
        } else if gap_frames >= i64::from(self.config.silence_fill_threshold_frames) {
            let fill = u32::try_from(gap_frames).unwrap_or(self.config.period_frames);
            silence_injected = fill;
            requires_fade_in = self.config.silence_strategy != SilenceFillStrategy::ZeroFillExact;
            self.metrics.silence_frames_inserted = self
                .metrics
                .silence_frames_inserted
                .saturating_add(u64::from(fill));
            self.silence_events.push(SilenceFillEvent {
                sequence: packet.sequence,
                start_frame: expected,
                frame_count: fill,
                reason: String::from("检测到渲染时钟前跳空洞，执行静音填充防漂移"),
            });
            DriftAction::InsertSilenceFrames(fill)
        } else if gap_frames <= -i64::from(self.config.silence_fill_threshold_frames) {
            let drop_count = u32::try_from(abs_gap).unwrap_or(packet.frame_count);
            dropped_frames = drop_count.min(packet.frame_count);
            self.metrics.duplicate_frames_dropped = self
                .metrics
                .duplicate_frames_dropped
                .saturating_add(u64::from(dropped_frames));
            DriftAction::DropDuplicateFrames(dropped_frames)
        } else if abs_drift > self.config.max_drift_ppm {
            DriftAction::ResampleTrimPpm(-drift_ppm)
        } else {
            DriftAction::InSync
        };

        self.last_qpc_hns = packet.qpc_position_hns;
        let effective_frames = u64::from(packet.frame_count.saturating_sub(dropped_frames));
        self.expected_next_frame = match action {
            DriftAction::HardResync | DriftAction::InsertSilenceFrames(_) => {
                actual.saturating_add(u64::from(packet.frame_count))
            }
            DriftAction::DropDuplicateFrames(_) => expected.saturating_add(effective_frames),
            DriftAction::InSync | DriftAction::ResampleTrimPpm(_) => {
                expected.saturating_add(u64::from(packet.frame_count))
            }
        };

        self.metrics.packets_processed = self.metrics.packets_processed.saturating_add(1);
        self.metrics.frames_captured = self
            .metrics
            .frames_captured
            .saturating_add(effective_frames);

        Ok(AlignmentDecision {
            expected_frame: expected,
            actual_frame: actual,
            gap_frames,
            estimated_drift_ppm: drift_ppm,
            silence_frames_injected: silence_injected,
            dropped_frames,
            discontinuity_detected: discontinuity,
            timestamp_unreliable: ts_error,
            action,
            requires_fade_in,
        })
    }

    pub fn handle_render_idle_poll(
        &mut self,
        now_qpc_hns: u64,
    ) -> Result<Option<AlignmentDecision>, LoopbackClockError> {
        if self.state != LoopbackStreamState::Running {
            return Err(LoopbackClockError::StreamNotRunning(self.state));
        }
        if now_qpc_hns < self.last_qpc_hns {
            return Err(LoopbackClockError::NonMonotonicTimestamp {
                previous_hns: self.last_qpc_hns,
                current_hns: now_qpc_hns,
            });
        }
        if !self.config.compensate_render_idle {
            return Ok(None);
        }
        let elapsed_hns = now_qpc_hns.saturating_sub(self.last_qpc_hns);
        let threshold_hns = self.config.idle_silence_gap_ms.saturating_mul(HNS_PER_MS);
        if elapsed_hns < threshold_hns {
            return Ok(None);
        }

        let fill_frames_u64 = self.config.hns_to_frames(elapsed_hns)?;
        let fill_frames = u32::try_from(fill_frames_u64).unwrap_or(self.config.period_frames);
        if fill_frames == 0 {
            return Ok(None);
        }
        let expected = self.expected_next_frame;
        let seq = self.next_poll_sequence;
        self.next_poll_sequence = self.next_poll_sequence.saturating_add(1);
        self.last_qpc_hns = now_qpc_hns;
        self.expected_next_frame = expected.saturating_add(u64::from(fill_frames));
        self.metrics.silence_frames_inserted = self
            .metrics
            .silence_frames_inserted
            .saturating_add(u64::from(fill_frames));
        self.silence_events.push(SilenceFillEvent {
            sequence: seq,
            start_frame: expected,
            frame_count: fill_frames,
            reason: String::from("渲染端空闲无新数据包，主动注入静音帧维持时间轴"),
        });

        Ok(Some(AlignmentDecision {
            expected_frame: expected,
            actual_frame: expected.saturating_add(u64::from(fill_frames)),
            gap_frames: i64::from(fill_frames),
            estimated_drift_ppm: 0.0,
            silence_frames_injected: fill_frames,
            dropped_frames: 0,
            discontinuity_detected: false,
            timestamp_unreliable: false,
            action: DriftAction::InsertSilenceFrames(fill_frames),
            requires_fade_in: self.config.silence_strategy != SilenceFillStrategy::ZeroFillExact,
        }))
    }

    pub fn apply_silence_fill(
        &self,
        output: &mut [f32],
        frames: usize,
        previous_sample: f32,
    ) -> Result<(), LoopbackClockError> {
        let channels = usize::from(self.config.channel_count);
        let required = frames
            .checked_mul(channels)
            .ok_or(LoopbackClockError::Overflow("静音填充缓冲区采样数溢出"))?;
        if output.len() < required {
            return Err(LoopbackClockError::BufferFrameMismatch {
                expected: required,
                actual: output.len(),
            });
        }
        if frames == 0 {
            return Ok(());
        }
        let safe_prev = if previous_sample.is_finite() {
            previous_sample
        } else {
            0.0
        };
        match self.config.silence_strategy {
            SilenceFillStrategy::ZeroFillExact => {
                for sample in output.iter_mut().take(required) {
                    *sample = 0.0;
                }
            }
            SilenceFillStrategy::FadeInZeroFill => {
                let ramp_frames = frames.min(16);
                for frame_idx in 0..frames {
                    let gain = if frame_idx < ramp_frames {
                        1.0_f32 - ((frame_idx + 1) as f32 / ramp_frames as f32)
                    } else {
                        0.0
                    };
                    let val = safe_prev * gain;
                    let base = frame_idx * channels;
                    for ch in 0..channels {
                        output[base + ch] = if val.abs() < FADE_OUT_FLOOR { 0.0 } else { val };
                    }
                }
            }
            SilenceFillStrategy::HoldLastDecay => {
                let mut current = safe_prev;
                for frame_idx in 0..frames {
                    current *= 0.85_f32;
                    let val = if current.abs() < FADE_OUT_FLOOR {
                        0.0
                    } else {
                        current
                    };
                    let base = frame_idx * channels;
                    for ch in 0..channels {
                        output[base + ch] = val;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn audit_report(&self) -> LoopbackClockAuditReport {
        let mut summary_counts = BTreeMap::new();
        summary_counts.insert(
            String::from("packets_processed"),
            self.metrics.packets_processed,
        );
        summary_counts.insert(String::from("silent_packets"), self.metrics.silent_packets);
        summary_counts.insert(
            String::from("silence_frames_inserted"),
            self.metrics.silence_frames_inserted,
        );
        summary_counts.insert(
            String::from("duplicate_frames_dropped"),
            self.metrics.duplicate_frames_dropped,
        );
        summary_counts.insert(
            String::from("discontinuity_events"),
            self.metrics.discontinuity_events,
        );
        summary_counts.insert(
            String::from("timestamp_errors"),
            self.metrics.timestamp_errors,
        );
        summary_counts.insert(String::from("hard_resyncs"), self.metrics.hard_resyncs);

        let is_drift_within_budget = self.metrics.peak_abs_drift_ppm <= self.config.max_drift_ppm;
        let has_unrecovered_errors =
            self.state == LoopbackStreamState::Faulted || self.metrics.timestamp_errors > 0;
        let primary_domain = if self.anchor.is_some() {
            ClockDomain::RenderEndpoint
        } else {
            ClockDomain::QpcMonotonic
        };

        LoopbackClockAuditReport {
            state: self.state,
            primary_domain,
            is_drift_within_budget,
            has_unrecovered_errors,
            effective_latency_ms: self.config.period_latency_ms(),
            summary_counts,
        }
    }
}

#[derive(Debug, Default)]
pub struct LoopbackSessionRegistry {
    sessions: BTreeMap<String, LoopbackClockAligner>,
    active_sessions: BTreeSet<String>,
}

impl LoopbackSessionRegistry {
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
            active_sessions: BTreeSet::new(),
        }
    }

    pub fn register(
        &mut self,
        session_id: String,
        config: LoopbackClockConfig,
    ) -> Result<(), LoopbackClockError> {
        if session_id.trim().is_empty() {
            return Err(LoopbackClockError::EmptySessionId);
        }
        if self.sessions.contains_key(&session_id) {
            return Err(LoopbackClockError::DuplicateSession(session_id));
        }
        if self.sessions.len() >= MAX_SESSIONS {
            return Err(LoopbackClockError::SessionLimitExceeded(MAX_SESSIONS));
        }
        let aligner = LoopbackClockAligner::new(config)?;
        self.sessions.insert(session_id, aligner);
        Ok(())
    }

    pub fn start_session(
        &mut self,
        session_id: &str,
        anchor: RenderClockAnchor,
    ) -> Result<(), LoopbackClockError> {
        let aligner = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| LoopbackClockError::UnknownSession(String::from(session_id)))?;
        aligner.start(anchor)?;
        self.active_sessions.insert(String::from(session_id));
        Ok(())
    }

    pub fn stop_session(&mut self, session_id: &str) -> Result<(), LoopbackClockError> {
        let aligner = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| LoopbackClockError::UnknownSession(String::from(session_id)))?;
        aligner.stop()?;
        self.active_sessions.remove(session_id);
        Ok(())
    }

    pub fn active_sessions(&self) -> &BTreeSet<String> {
        &self.active_sessions
    }

    pub fn get(&self, session_id: &str) -> Option<&LoopbackClockAligner> {
        self.sessions.get(session_id)
    }

    pub fn get_mut(&mut self, session_id: &str) -> Option<&mut LoopbackClockAligner> {
        self.sessions.get_mut(session_id)
    }

    pub fn remove(&mut self, session_id: &str) -> Result<(), LoopbackClockError> {
        if self.sessions.remove(session_id).is_none() {
            return Err(LoopbackClockError::UnknownSession(String::from(session_id)));
        }
        self.active_sessions.remove(session_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
