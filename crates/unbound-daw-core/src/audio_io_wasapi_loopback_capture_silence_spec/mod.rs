use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const HNS_PER_SECOND: u64 = 10_000_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_PERIOD_HNS: u64 = 1_000;
const MAX_PERIOD_HNS: u64 = 10_000_000;
const FLAG_DATA_DISCONTINUITY: u32 = 0x1;
const FLAG_SILENT: u32 = 0x2;
const FLAG_TIMESTAMP_ERROR: u32 = 0x4;
const FLAG_KNOWN_MASK: u32 = FLAG_DATA_DISCONTINUITY | FLAG_SILENT | FLAG_TIMESTAMP_ERROR;
const DEFAULT_MAX_DRIFT_PPM: f64 = 500.0;
const DEFAULT_SILENCE_THRESHOLD_PERIODS: u32 = 2;
const DEFAULT_MAX_SILENCE_BURST_FRAMES: u32 = 48_000;

#[derive(Debug, Clone, PartialEq)]
pub enum SilenceSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidPeriodDuration {
        value_hns: u64,
    },
    InvalidBufferSize {
        buffer_frames: u32,
        period_frames: u32,
    },
    InvalidPacketFrames {
        frames: u32,
    },
    InvalidDriftLimit {
        limit_ppm: f64,
    },
    UnknownBufferFlags {
        flags: u32,
    },
    NonMonotonicDevicePosition {
        previous: u64,
        current: u64,
    },
    NonMonotonicQpcTimestamp {
        previous_hns: u64,
        current_hns: u64,
    },
    DuplicateStreamId {
        stream_id: String,
    },
    StreamNotFound {
        stream_id: String,
    },
}

impl fmt::Display for SilenceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出允许范围：{value} Hz（允许 8000 至 384000 Hz）"
                )
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数超出允许范围：{value}（允许 1 至 64）")
            }
            Self::InvalidPeriodDuration { value_hns } => {
                write!(
                    f,
                    "引擎周期时长超出允许范围：{value_hns}（百纳秒单位，允许 1000 至 10000000）"
                )
            }
            Self::InvalidBufferSize {
                buffer_frames,
                period_frames,
            } => {
                write!(
                    f,
                    "端点缓冲区帧数无效：{buffer_frames} 帧小于单周期 {period_frames} 帧"
                )
            }
            Self::InvalidPacketFrames { frames } => {
                write!(f, "回环数据包帧数无效：{frames}")
            }
            Self::InvalidDriftLimit { limit_ppm } => {
                write!(f, "时钟漂移阈值无效：{limit_ppm} ppm（须为有限正数）")
            }
            Self::UnknownBufferFlags { flags } => {
                write!(f, "检测到未知的 WASAPI 缓冲区标志位：0x{flags:x}")
            }
            Self::NonMonotonicDevicePosition { previous, current } => {
                write!(f, "设备帧位置非单调递增：前值 {previous}，当前值 {current}")
            }
            Self::NonMonotonicQpcTimestamp {
                previous_hns,
                current_hns,
            } => {
                write!(
                    f,
                    "QPC 时间戳非单调递增：前值 {previous_hns}，当前值 {current_hns}"
                )
            }
            Self::DuplicateStreamId { stream_id } => {
                write!(f, "回环采集流标识重复：{stream_id}")
            }
            Self::StreamNotFound { stream_id } => {
                write!(f, "未找到指定的回环采集流：{stream_id}")
            }
        }
    }
}

impl std::error::Error for SilenceSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LoopbackPacketFlags {
    raw: u32,
}

impl LoopbackPacketFlags {
    pub fn normal() -> Self {
        Self { raw: 0 }
    }

    pub fn silent() -> Self {
        Self { raw: FLAG_SILENT }
    }

    pub fn discontinuity() -> Self {
        Self {
            raw: FLAG_DATA_DISCONTINUITY,
        }
    }

    pub fn timestamp_error() -> Self {
        Self {
            raw: FLAG_TIMESTAMP_ERROR,
        }
    }

    pub fn from_raw(raw: u32) -> Result<Self, SilenceSpecError> {
        if raw & !FLAG_KNOWN_MASK != 0 {
            return Err(SilenceSpecError::UnknownBufferFlags { flags: raw });
        }
        Ok(Self { raw })
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn is_data_discontinuity(self) -> bool {
        self.raw & FLAG_DATA_DISCONTINUITY != 0
    }

    pub fn is_silent(self) -> bool {
        self.raw & FLAG_SILENT != 0
    }

    pub fn is_timestamp_error(self) -> bool {
        self.raw & FLAG_TIMESTAMP_ERROR != 0
    }

    pub fn combine(self, other: Self) -> Self {
        Self {
            raw: (self.raw | other.raw) & FLAG_KNOWN_MASK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackCaptureConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub engine_period_hns: u64,
    pub endpoint_buffer_frames: u32,
    pub max_allowed_drift_ppm: f64,
    pub silence_fill_threshold_periods: u32,
    pub max_silence_burst_frames: u32,
}

impl LoopbackCaptureConfig {
    pub fn standard_48khz_stereo() -> Self {
        Self {
            sample_rate_hz: 48_000,
            channels: 2,
            engine_period_hns: 100_000,
            endpoint_buffer_frames: 1_920,
            max_allowed_drift_ppm: DEFAULT_MAX_DRIFT_PPM,
            silence_fill_threshold_periods: DEFAULT_SILENCE_THRESHOLD_PERIODS,
            max_silence_burst_frames: DEFAULT_MAX_SILENCE_BURST_FRAMES,
        }
    }

    pub fn period_frames(&self) -> u32 {
        let num =
            u128::from(self.sample_rate_hz).saturating_mul(u128::from(self.engine_period_hns));
        let den = u128::from(HNS_PER_SECOND);
        let frames = num / den;
        if frames > u128::from(u32::MAX) {
            u32::MAX
        } else {
            frames as u32
        }
    }

    pub fn frames_to_hns(&self, frames: u64) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        let num = u128::from(frames).saturating_mul(u128::from(HNS_PER_SECOND));
        let den = u128::from(self.sample_rate_hz);
        let hns = num / den;
        if hns > u128::from(u64::MAX) {
            u64::MAX
        } else {
            hns as u64
        }
    }

    pub fn hns_to_frames(&self, hns: u64) -> u64 {
        let num = u128::from(hns).saturating_mul(u128::from(self.sample_rate_hz));
        let den = u128::from(HNS_PER_SECOND);
        let frames = num / den;
        if frames > u128::from(u64::MAX) {
            u64::MAX
        } else {
            frames as u64
        }
    }

    pub fn validate(&self) -> Result<(), SilenceSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SilenceSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(SilenceSpecError::InvalidChannelCount {
                value: self.channels,
            });
        }
        if !(MIN_PERIOD_HNS..=MAX_PERIOD_HNS).contains(&self.engine_period_hns) {
            return Err(SilenceSpecError::InvalidPeriodDuration {
                value_hns: self.engine_period_hns,
            });
        }
        let period_frames = self.period_frames();
        if period_frames == 0 || self.endpoint_buffer_frames < period_frames {
            return Err(SilenceSpecError::InvalidBufferSize {
                buffer_frames: self.endpoint_buffer_frames,
                period_frames,
            });
        }
        if !self.max_allowed_drift_ppm.is_finite() || self.max_allowed_drift_ppm <= 0.0 {
            return Err(SilenceSpecError::InvalidDriftLimit {
                limit_ppm: self.max_allowed_drift_ppm,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopbackPacketHeader {
    pub sequence: u64,
    pub frame_count: u32,
    pub device_position_frames: u64,
    pub qpc_position_hns: u64,
    pub flags: LoopbackPacketFlags,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilenceReason {
    RenderIdleNoClient,
    DataDiscontinuity,
    TimestampError,
    ClockDriftExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilenceFillAction {
    PassThrough {
        frame_count: u32,
    },
    ZeroFillDeclaredSilent {
        frame_count: u32,
    },
    SynthesizeGapSilence {
        gap_frames: u32,
        reason: SilenceReason,
    },
    HoldAndResync {
        gap_frames: u32,
        reason: SilenceReason,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockAlignmentSample {
    pub stream_id: String,
    pub device_position_frames: u64,
    pub qpc_position_hns: u64,
    pub estimated_drift_ppm: f64,
    pub offset_frames: i64,
    pub requires_resync: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoopbackStreamStats {
    pub total_packets: u64,
    pub total_real_frames: u64,
    pub total_declared_silent_frames: u64,
    pub total_synthesized_silence_frames: u64,
    pub discontinuity_count: u64,
    pub timestamp_error_count: u64,
    pub resync_count: u64,
    pub last_device_position_frames: u64,
    pub last_qpc_position_hns: u64,
    pub peak_abs_drift_ppm: f64,
}

impl LoopbackStreamStats {
    pub fn total_frames(&self) -> u64 {
        self.total_real_frames
            .saturating_add(self.total_declared_silent_frames)
            .saturating_add(self.total_synthesized_silence_frames)
    }

    pub fn silence_ratio(&self) -> f64 {
        let total = self.total_frames();
        if total == 0 {
            return 0.0;
        }
        let silent = self
            .total_declared_silent_frames
            .saturating_add(self.total_synthesized_silence_frames);
        silent as f64 / total as f64
    }
}

#[derive(Debug, Clone)]
pub struct LoopbackStreamTracker {
    stream_id: String,
    config: LoopbackCaptureConfig,
    initialized: bool,
    anchor_device_pos_frames: u64,
    anchor_qpc_hns: u64,
    stats: LoopbackStreamStats,
}

impl LoopbackStreamTracker {
    pub fn new(stream_id: String, config: LoopbackCaptureConfig) -> Result<Self, SilenceSpecError> {
        config.validate()?;
        Ok(Self {
            stream_id,
            config,
            initialized: false,
            anchor_device_pos_frames: 0,
            anchor_qpc_hns: 0,
            stats: LoopbackStreamStats::default(),
        })
    }

    pub fn stream_id(&self) -> &str {
        &self.stream_id
    }

    pub fn config(&self) -> &LoopbackCaptureConfig {
        &self.config
    }

    pub fn stats(&self) -> &LoopbackStreamStats {
        &self.stats
    }

    pub fn reset_clock_anchor(&mut self, device_position_frames: u64, qpc_position_hns: u64) {
        self.initialized = true;
        self.anchor_device_pos_frames = device_position_frames;
        self.anchor_qpc_hns = qpc_position_hns;
        self.stats.last_device_position_frames = device_position_frames;
        self.stats.last_qpc_position_hns = qpc_position_hns;
        self.stats.resync_count = self.stats.resync_count.saturating_add(1);
    }

    pub fn ingest_packet(
        &mut self,
        header: &LoopbackPacketHeader,
        sample_buf: Option<&mut [f32]>,
    ) -> Result<(SilenceFillAction, ClockAlignmentSample), SilenceSpecError> {
        if header.frame_count == 0 {
            return Err(SilenceSpecError::InvalidPacketFrames { frames: 0 });
        }
        let _validated_flags = LoopbackPacketFlags::from_raw(header.flags.raw())?;

        if self.initialized {
            if header.device_position_frames < self.stats.last_device_position_frames {
                return Err(SilenceSpecError::NonMonotonicDevicePosition {
                    previous: self.stats.last_device_position_frames,
                    current: header.device_position_frames,
                });
            }
            if header.qpc_position_hns < self.stats.last_qpc_position_hns {
                return Err(SilenceSpecError::NonMonotonicQpcTimestamp {
                    previous_hns: self.stats.last_qpc_position_hns,
                    current_hns: header.qpc_position_hns,
                });
            }
        } else {
            self.initialized = true;
            self.anchor_device_pos_frames = header.device_position_frames;
            self.anchor_qpc_hns = header.qpc_position_hns;
        }

        let elapsed_qpc_hns = header.qpc_position_hns.saturating_sub(self.anchor_qpc_hns);
        let expected_frames = self.config.hns_to_frames(elapsed_qpc_hns);
        let actual_frames = header
            .device_position_frames
            .saturating_sub(self.anchor_device_pos_frames);
        let offset_i128 = i128::from(actual_frames) - i128::from(expected_frames);
        let offset_frames = offset_i128.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;

        let estimated_drift_ppm = if expected_frames > 0 {
            (offset_i128 as f64 / expected_frames as f64) * 1_000_000.0
        } else {
            0.0
        };
        let abs_drift = estimated_drift_ppm.abs();
        if abs_drift > self.stats.peak_abs_drift_ppm {
            self.stats.peak_abs_drift_ppm = abs_drift;
        }

        let drift_exceeded = abs_drift > self.config.max_allowed_drift_ppm;
        let is_discontinuity = header.flags.is_data_discontinuity();
        let is_ts_error = header.flags.is_timestamp_error();
        let is_silent = header.flags.is_silent();

        self.stats.total_packets = self.stats.total_packets.saturating_add(1);
        self.stats.last_device_position_frames = header.device_position_frames;
        self.stats.last_qpc_position_hns = header.qpc_position_hns;

        let action = if is_ts_error {
            self.stats.timestamp_error_count = self.stats.timestamp_error_count.saturating_add(1);
            self.stats.resync_count = self.stats.resync_count.saturating_add(1);
            self.stats.total_synthesized_silence_frames = self
                .stats
                .total_synthesized_silence_frames
                .saturating_add(u64::from(header.frame_count));
            zero_buffer(sample_buf);
            SilenceFillAction::HoldAndResync {
                gap_frames: header.frame_count,
                reason: SilenceReason::TimestampError,
            }
        } else if is_discontinuity {
            self.stats.discontinuity_count = self.stats.discontinuity_count.saturating_add(1);
            self.stats.total_synthesized_silence_frames = self
                .stats
                .total_synthesized_silence_frames
                .saturating_add(u64::from(header.frame_count));
            zero_buffer(sample_buf);
            SilenceFillAction::SynthesizeGapSilence {
                gap_frames: header.frame_count,
                reason: SilenceReason::DataDiscontinuity,
            }
        } else if drift_exceeded {
            self.stats.resync_count = self.stats.resync_count.saturating_add(1);
            self.stats.total_synthesized_silence_frames = self
                .stats
                .total_synthesized_silence_frames
                .saturating_add(u64::from(header.frame_count));
            zero_buffer(sample_buf);
            SilenceFillAction::HoldAndResync {
                gap_frames: header.frame_count,
                reason: SilenceReason::ClockDriftExceeded,
            }
        } else if is_silent {
            self.stats.total_declared_silent_frames = self
                .stats
                .total_declared_silent_frames
                .saturating_add(u64::from(header.frame_count));
            zero_buffer(sample_buf);
            SilenceFillAction::ZeroFillDeclaredSilent {
                frame_count: header.frame_count,
            }
        } else {
            self.stats.total_real_frames = self
                .stats
                .total_real_frames
                .saturating_add(u64::from(header.frame_count));
            SilenceFillAction::PassThrough {
                frame_count: header.frame_count,
            }
        };

        let sample = ClockAlignmentSample {
            stream_id: self.stream_id.clone(),
            device_position_frames: header.device_position_frames,
            qpc_position_hns: header.qpc_position_hns,
            estimated_drift_ppm,
            offset_frames,
            requires_resync: is_ts_error || drift_exceeded,
        };

        Ok((action, sample))
    }

    pub fn fill_idle_gap(
        &mut self,
        current_qpc_hns: u64,
    ) -> Result<SilenceFillAction, SilenceSpecError> {
        if !self.initialized {
            let period_frames = self.config.period_frames();
            self.initialized = true;
            self.anchor_qpc_hns = current_qpc_hns;
            self.stats.last_qpc_position_hns = current_qpc_hns;
            return Ok(SilenceFillAction::SynthesizeGapSilence {
                gap_frames: period_frames,
                reason: SilenceReason::RenderIdleNoClient,
            });
        }
        if current_qpc_hns < self.stats.last_qpc_position_hns {
            return Err(SilenceSpecError::NonMonotonicQpcTimestamp {
                previous_hns: self.stats.last_qpc_position_hns,
                current_hns: current_qpc_hns,
            });
        }
        let delta_hns = current_qpc_hns.saturating_sub(self.stats.last_qpc_position_hns);
        let threshold_hns = self
            .config
            .engine_period_hns
            .saturating_mul(u64::from(self.config.silence_fill_threshold_periods.max(1)));
        if delta_hns < threshold_hns {
            return Ok(SilenceFillAction::PassThrough { frame_count: 0 });
        }
        let raw_frames = self.config.hns_to_frames(delta_hns);
        let capped = raw_frames.min(u64::from(self.config.max_silence_burst_frames)) as u32;
        self.stats.last_qpc_position_hns = current_qpc_hns;
        self.stats.total_synthesized_silence_frames = self
            .stats
            .total_synthesized_silence_frames
            .saturating_add(u64::from(capped));
        Ok(SilenceFillAction::SynthesizeGapSilence {
            gap_frames: capped,
            reason: SilenceReason::RenderIdleNoClient,
        })
    }
}

fn zero_buffer(buf: Option<&mut [f32]>) {
    if let Some(samples) = buf {
        samples.fill(0.0);
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoopbackRegistry {
    trackers: BTreeMap<String, LoopbackStreamTracker>,
    resync_flags: BTreeSet<String>,
}

impl LoopbackRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        stream_id: String,
        config: LoopbackCaptureConfig,
    ) -> Result<(), SilenceSpecError> {
        if self.trackers.contains_key(&stream_id) {
            return Err(SilenceSpecError::DuplicateStreamId { stream_id });
        }
        let tracker = LoopbackStreamTracker::new(stream_id.clone(), config)?;
        self.trackers.insert(stream_id, tracker);
        Ok(())
    }

    pub fn remove(&mut self, stream_id: &str) -> Result<(), SilenceSpecError> {
        if self.trackers.remove(stream_id).is_none() {
            return Err(SilenceSpecError::StreamNotFound {
                stream_id: stream_id.to_owned(),
            });
        }
        self.resync_flags.remove(stream_id);
        Ok(())
    }

    pub fn ingest(
        &mut self,
        stream_id: &str,
        header: &LoopbackPacketHeader,
        sample_buf: Option<&mut [f32]>,
    ) -> Result<(SilenceFillAction, ClockAlignmentSample), SilenceSpecError> {
        let tracker =
            self.trackers
                .get_mut(stream_id)
                .ok_or_else(|| SilenceSpecError::StreamNotFound {
                    stream_id: stream_id.to_owned(),
                })?;
        let (action, sample) = tracker.ingest_packet(header, sample_buf)?;
        if sample.requires_resync {
            self.resync_flags.insert(stream_id.to_owned());
        }
        Ok((action, sample))
    }

    pub fn flagged_for_resync(&self) -> &BTreeSet<String> {
        &self.resync_flags
    }

    pub fn clear_resync_flag(&mut self, stream_id: &str) {
        self.resync_flags.remove(stream_id);
    }

    pub fn stream_ids(&self) -> Vec<String> {
        self.trackers.keys().cloned().collect()
    }

    pub fn aggregate_stats(&self) -> LoopbackStreamStats {
        let mut agg = LoopbackStreamStats::default();
        for tracker in self.trackers.values() {
            let st = tracker.stats();
            agg.total_packets = agg.total_packets.saturating_add(st.total_packets);
            agg.total_real_frames = agg.total_real_frames.saturating_add(st.total_real_frames);
            agg.total_declared_silent_frames = agg
                .total_declared_silent_frames
                .saturating_add(st.total_declared_silent_frames);
            agg.total_synthesized_silence_frames = agg
                .total_synthesized_silence_frames
                .saturating_add(st.total_synthesized_silence_frames);
            agg.discontinuity_count = agg
                .discontinuity_count
                .saturating_add(st.discontinuity_count);
            agg.timestamp_error_count = agg
                .timestamp_error_count
                .saturating_add(st.timestamp_error_count);
            agg.resync_count = agg.resync_count.saturating_add(st.resync_count);
            if st.peak_abs_drift_ppm > agg.peak_abs_drift_ppm {
                agg.peak_abs_drift_ppm = st.peak_abs_drift_ppm;
            }
            if st.last_device_position_frames > agg.last_device_position_frames {
                agg.last_device_position_frames = st.last_device_position_frames;
            }
            if st.last_qpc_position_hns > agg.last_qpc_position_hns {
                agg.last_qpc_position_hns = st.last_qpc_position_hns;
            }
        }
        agg
    }

    pub fn render_summary(&self) -> String {
        let agg = self.aggregate_stats();
        format!(
            "回环流数量={}，总包数={}，实音帧={}，声明静音帧={}，合成静音帧={}，重同步次数={}，待重同步流={}",
            self.trackers.len(),
            agg.total_packets,
            agg.total_real_frames,
            agg.total_declared_silent_frames,
            agg.total_synthesized_silence_frames,
            agg.resync_count,
            self.resync_flags.len()
        )
    }
}

#[cfg(test)]
mod tests;
