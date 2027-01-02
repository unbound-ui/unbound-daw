use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiRefreshRateHz {
    Hz30,
    Hz60,
    Hz120,
}

impl UiRefreshRateHz {
    pub fn as_hz(self) -> u16 {
        match self {
            Self::Hz30 => 30,
            Self::Hz60 => 60,
            Self::Hz120 => 120,
        }
    }

    pub fn frame_interval_ms(self) -> f64 {
        1000.0 / f64::from(self.as_hz())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingOverflowPolicy {
    DropNewestPreserveHistory,
    OverwriteOldestKeepLatest,
    CoalesceIntoTailPeakPreserve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BallisticsProfile {
    pub peak_fall_db_per_sec: f64,
    pub rms_fall_db_per_sec: f64,
    pub gain_reduction_release_db_per_sec: f64,
    pub peak_hold_ms: u32,
    pub floor_db: f64,
    pub clip_threshold_dbfs: f64,
}

impl BallisticsProfile {
    pub fn broadcast_default() -> Self {
        Self {
            peak_fall_db_per_sec: 20.0,
            rms_fall_db_per_sec: 12.0,
            gain_reduction_release_db_per_sec: 18.0,
            peak_hold_ms: 1500,
            floor_db: -96.0,
            clip_threshold_dbfs: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if !self.peak_fall_db_per_sec.is_finite() || self.peak_fall_db_per_sec <= 0.0 {
            return Err(MeterBridgeError::InvalidBallistics {
                reason: String::from("峰值弹道衰减速率必须为大于零的有限浮点数"),
            });
        }
        if !self.rms_fall_db_per_sec.is_finite() || self.rms_fall_db_per_sec <= 0.0 {
            return Err(MeterBridgeError::InvalidBallistics {
                reason: String::from("均方根弹道衰减速率必须为大于零的有限浮点数"),
            });
        }
        if !self.gain_reduction_release_db_per_sec.is_finite()
            || self.gain_reduction_release_db_per_sec <= 0.0
        {
            return Err(MeterBridgeError::InvalidBallistics {
                reason: String::from("增益衰减释放速率必须为大于零的有限浮点数"),
            });
        }
        if !self.floor_db.is_finite() || self.floor_db >= -6.0 {
            return Err(MeterBridgeError::InvalidBallistics {
                reason: String::from("电平表底噪下限必须为有限值且低于负六分贝"),
            });
        }
        if !self.clip_threshold_dbfs.is_finite() || self.clip_threshold_dbfs <= self.floor_db {
            return Err(MeterBridgeError::InvalidBallistics {
                reason: String::from("削波判定阈值必须为有限值且高于底噪下限"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeterBridgeSpecConfig {
    pub ring_capacity_slots: usize,
    pub max_tracks: usize,
    pub max_channels_per_track: u8,
    pub audio_sample_rate_hz: u32,
    pub audio_block_frames: u32,
    pub ui_refresh_rate: UiRefreshRateHz,
    pub overflow_policy: RingOverflowPolicy,
    pub ballistics: BallisticsProfile,
}

impl MeterBridgeSpecConfig {
    pub fn studio_default() -> Self {
        Self {
            ring_capacity_slots: 16,
            max_tracks: 128,
            max_channels_per_track: 12,
            audio_sample_rate_hz: 48_000,
            audio_block_frames: 128,
            ui_refresh_rate: UiRefreshRateHz::Hz60,
            overflow_policy: RingOverflowPolicy::CoalesceIntoTailPeakPreserve,
            ballistics: BallisticsProfile::broadcast_default(),
        }
    }

    pub fn validate(&self) -> Result<(), MeterBridgeError> {
        if self.ring_capacity_slots < 2
            || self.ring_capacity_slots > 4096
            || !self.ring_capacity_slots.is_power_of_two()
        {
            return Err(MeterBridgeError::InvalidRingCapacity {
                capacity: self.ring_capacity_slots,
            });
        }
        if self.max_tracks == 0 || self.max_tracks > 512 {
            return Err(MeterBridgeError::InvalidTrackLimit {
                max_tracks: self.max_tracks,
            });
        }
        if self.max_channels_per_track == 0 || self.max_channels_per_track > 16 {
            return Err(MeterBridgeError::InvalidChannelCount {
                track_id: 0,
                channel_count: self.max_channels_per_track,
                max_allowed: 16,
            });
        }
        if self.audio_sample_rate_hz < 8_000
            || self.audio_sample_rate_hz > 384_000
            || self.audio_block_frames < 16
            || self.audio_block_frames > 8192
        {
            return Err(MeterBridgeError::InvalidAudioTiming {
                sample_rate_hz: self.audio_sample_rate_hz,
                block_frames: self.audio_block_frames,
            });
        }
        self.ballistics.validate()
    }

    pub fn audio_blocks_per_sec(&self) -> f64 {
        f64::from(self.audio_sample_rate_hz) / f64::from(self.audio_block_frames)
    }

    pub fn nominal_downsample_ratio(&self) -> f64 {
        self.audio_blocks_per_sec() / f64::from(self.ui_refresh_rate.as_hz())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MeterBridgeError {
    InvalidRingCapacity {
        capacity: usize,
    },
    InvalidTrackLimit {
        max_tracks: usize,
    },
    InvalidChannelCount {
        track_id: u32,
        channel_count: u8,
        max_allowed: u8,
    },
    InvalidAudioTiming {
        sample_rate_hz: u32,
        block_frames: u32,
    },
    InvalidBallistics {
        reason: String,
    },
    InvalidSampleMetric {
        track_id: u32,
        channel_index: u8,
        reason: String,
    },
    TrackLimitExceeded {
        current: usize,
        max_tracks: usize,
    },
    ChannelLayoutMismatch {
        track_id: u32,
        expected: u8,
        actual: u8,
    },
    UnknownTrack {
        track_id: u32,
    },
    InvalidElapsedTime {
        delta_ms: f64,
    },
}

impl fmt::Display for MeterBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRingCapacity { capacity } => write!(
                f,
                "遥测环形缓冲容量无效（{}），必须为 2 至 4096 之间的 2 的整数次幂",
                capacity
            ),
            Self::InvalidTrackLimit { max_tracks } => write!(
                f,
                "最大音轨数量配置无效（{}），合法范围为 1 至 512",
                max_tracks
            ),
            Self::InvalidChannelCount {
                track_id,
                channel_count,
                max_allowed,
            } => write!(
                f,
                "音轨 {} 通道数无效（{}），允许范围为 1 至 {}",
                track_id, channel_count, max_allowed
            ),
            Self::InvalidAudioTiming {
                sample_rate_hz,
                block_frames,
            } => write!(
                f,
                "音频时序参数无效：采样率 {} 赫兹、音频块帧数 {}",
                sample_rate_hz, block_frames
            ),
            Self::InvalidBallistics { reason } => {
                write!(f, "弹道衰减参数校验失败：{}", reason)
            }
            Self::InvalidSampleMetric {
                track_id,
                channel_index,
                reason,
            } => write!(
                f,
                "音轨 {} 通道 {} 遥测指标异常：{}",
                track_id, channel_index, reason
            ),
            Self::TrackLimitExceeded {
                current,
                max_tracks,
            } => write!(
                f,
                "遥测快照音轨总数超出上限：当前 {} 轨，上限 {} 轨",
                current, max_tracks
            ),
            Self::ChannelLayoutMismatch {
                track_id,
                expected,
                actual,
            } => write!(
                f,
                "音轨 {} 通道布局不一致：期望 {} 通道，实际 {} 通道",
                track_id, expected, actual
            ),
            Self::UnknownTrack { track_id } => {
                write!(f, "未找到编号为 {} 的音轨电平状态", track_id)
            }
            Self::InvalidElapsedTime { delta_ms } => {
                write!(
                    f,
                    "界面帧步进时长无效（{} 毫秒），必须为非负有限值",
                    delta_ms
                )
            }
        }
    }
}

impl std::error::Error for MeterBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterReading {
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub clip_latched: bool,
    pub clip_sample_count: u32,
    pub gain_reduction_db: f64,
}

impl ChannelMeterReading {
    pub fn validate(&self, track_id: u32, channel_index: u8) -> Result<(), MeterBridgeError> {
        if !self.peak_dbfs.is_finite() {
            return Err(MeterBridgeError::InvalidSampleMetric {
                track_id,
                channel_index,
                reason: String::from("峰值电平非有限浮点数"),
            });
        }
        if !self.rms_dbfs.is_finite() {
            return Err(MeterBridgeError::InvalidSampleMetric {
                track_id,
                channel_index,
                reason: String::from("均方根电平非有限浮点数"),
            });
        }
        if !self.true_peak_dbtp.is_finite() {
            return Err(MeterBridgeError::InvalidSampleMetric {
                track_id,
                channel_index,
                reason: String::from("真峰值电平非有限浮点数"),
            });
        }
        if !self.gain_reduction_db.is_finite() || self.gain_reduction_db < 0.0 {
            return Err(MeterBridgeError::InvalidSampleMetric {
                track_id,
                channel_index,
                reason: String::from("增益衰减量必须为非负有限浮点数"),
            });
        }
        Ok(())
    }

    pub fn merge_peak_preserving(&self, incoming: &Self) -> Self {
        Self {
            peak_dbfs: self.peak_dbfs.max(incoming.peak_dbfs),
            rms_dbfs: self.rms_dbfs.max(incoming.rms_dbfs),
            true_peak_dbtp: self.true_peak_dbtp.max(incoming.true_peak_dbtp),
            clip_latched: self.clip_latched || incoming.clip_latched,
            clip_sample_count: self
                .clip_sample_count
                .saturating_add(incoming.clip_sample_count),
            gain_reduction_db: self.gain_reduction_db.max(incoming.gain_reduction_db),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMeterSnapshot {
    pub track_id: u32,
    pub channels: Vec<ChannelMeterReading>,
}

impl TrackMeterSnapshot {
    pub fn validate(&self, max_channels_per_track: u8) -> Result<(), MeterBridgeError> {
        let count = self.channels.len();
        if count == 0 || count > usize::from(max_channels_per_track) {
            let reported = u8::try_from(count).unwrap_or(u8::MAX);
            return Err(MeterBridgeError::InvalidChannelCount {
                track_id: self.track_id,
                channel_count: reported,
                max_allowed: max_channels_per_track,
            });
        }
        for (idx, reading) in self.channels.iter().enumerate() {
            let ch_idx = u8::try_from(idx).unwrap_or(u8::MAX);
            reading.validate(self.track_id, ch_idx)?;
        }
        Ok(())
    }

    pub fn merge_peak_preserving(&self, incoming: &Self) -> Result<Self, MeterBridgeError> {
        if self.channels.len() != incoming.channels.len() {
            return Err(MeterBridgeError::ChannelLayoutMismatch {
                track_id: self.track_id,
                expected: u8::try_from(self.channels.len()).unwrap_or(u8::MAX),
                actual: u8::try_from(incoming.channels.len()).unwrap_or(u8::MAX),
            });
        }
        let mut merged = Vec::with_capacity(self.channels.len());
        for (lhs, rhs) in self.channels.iter().zip(incoming.channels.iter()) {
            merged.push(lhs.merge_peak_preserving(rhs));
        }
        Ok(Self {
            track_id: self.track_id,
            channels: merged,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockTelemetryFrame {
    pub sequence_id: u64,
    pub audio_time_us: u64,
    pub block_span_count: u32,
    pub tracks: BTreeMap<u32, TrackMeterSnapshot>,
}

impl AudioBlockTelemetryFrame {
    pub fn validate(
        &self,
        max_tracks: usize,
        max_channels_per_track: u8,
    ) -> Result<(), MeterBridgeError> {
        if self.tracks.len() > max_tracks {
            return Err(MeterBridgeError::TrackLimitExceeded {
                current: self.tracks.len(),
                max_tracks,
            });
        }
        for snapshot in self.tracks.values() {
            snapshot.validate(max_channels_per_track)?;
        }
        Ok(())
    }

    pub fn merge_peak_preserving(
        &self,
        incoming: &Self,
        max_tracks: usize,
    ) -> Result<Self, MeterBridgeError> {
        let mut merged_tracks = self.tracks.clone();
        for (track_id, incoming_track) in &incoming.tracks {
            if let Some(existing) = merged_tracks.get(track_id) {
                let combined = existing.merge_peak_preserving(incoming_track)?;
                merged_tracks.insert(*track_id, combined);
            } else {
                merged_tracks.insert(*track_id, incoming_track.clone());
            }
        }
        if merged_tracks.len() > max_tracks {
            return Err(MeterBridgeError::TrackLimitExceeded {
                current: merged_tracks.len(),
                max_tracks,
            });
        }
        Ok(Self {
            sequence_id: self.sequence_id.max(incoming.sequence_id),
            audio_time_us: self.audio_time_us.max(incoming.audio_time_us),
            block_span_count: self
                .block_span_count
                .saturating_add(incoming.block_span_count.max(1)),
            tracks: merged_tracks,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishOutcome {
    Enqueued {
        slot_index: usize,
        occupancy: usize,
    },
    DroppedNewest {
        sequence_id: u64,
    },
    OverwrittenOldest {
        evicted_sequence_id: u64,
        slot_index: usize,
    },
    CoalescedIntoTail {
        merged_block_span: u32,
        slot_index: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackpressureStats {
    pub published_total: u64,
    pub dropped_newest_total: u64,
    pub overwritten_oldest_total: u64,
    pub coalesced_tail_total: u64,
    pub drained_frames_total: u64,
    pub current_occupancy: usize,
    pub ring_capacity: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroBlockingPublishContract {
    pub is_single_producer_single_consumer: bool,
    pub uses_power_of_two_bitmask: bool,
    pub audio_thread_mutex_count: u8,
    pub nominal_blocks_per_ui_frame: f64,
    pub overflow_policy: RingOverflowPolicy,
    pub contract_summary: String,
}

pub struct SpscTelemetryRing {
    config: MeterBridgeSpecConfig,
    slots: Vec<Option<AudioBlockTelemetryFrame>>,
    slot_mask: usize,
    head_index: AtomicUsize,
    tail_index: AtomicUsize,
    published_total: AtomicU64,
    dropped_newest_total: AtomicU64,
    overwritten_oldest_total: AtomicU64,
    coalesced_tail_total: AtomicU64,
    drained_frames_total: AtomicU64,
}

impl SpscTelemetryRing {
    pub fn new(config: MeterBridgeSpecConfig) -> Result<Self, MeterBridgeError> {
        config.validate()?;
        let cap = config.ring_capacity_slots;
        let mut slots = Vec::with_capacity(cap);
        for _ in 0..cap {
            slots.push(None);
        }
        Ok(Self {
            config,
            slots,
            slot_mask: cap - 1,
            head_index: AtomicUsize::new(0),
            tail_index: AtomicUsize::new(0),
            published_total: AtomicU64::new(0),
            dropped_newest_total: AtomicU64::new(0),
            overwritten_oldest_total: AtomicU64::new(0),
            coalesced_tail_total: AtomicU64::new(0),
            drained_frames_total: AtomicU64::new(0),
        })
    }

    pub fn config(&self) -> &MeterBridgeSpecConfig {
        &self.config
    }

    pub fn occupancy(&self) -> usize {
        let head = self.head_index.load(Ordering::Acquire);
        let tail = self.tail_index.load(Ordering::Acquire);
        tail.wrapping_sub(head)
    }

    pub fn publish_nonblocking(
        &mut self,
        frame: AudioBlockTelemetryFrame,
    ) -> Result<PublishOutcome, MeterBridgeError> {
        frame.validate(self.config.max_tracks, self.config.max_channels_per_track)?;
        let cap = self.config.ring_capacity_slots;
        let head = self.head_index.load(Ordering::Acquire);
        let tail = self.tail_index.load(Ordering::Relaxed);
        let used = tail.wrapping_sub(head);

        if used < cap {
            let slot_index = tail & self.slot_mask;
            self.slots[slot_index] = Some(frame);
            self.tail_index
                .store(tail.wrapping_add(1), Ordering::Release);
            self.published_total.fetch_add(1, Ordering::Relaxed);
            return Ok(PublishOutcome::Enqueued {
                slot_index,
                occupancy: used + 1,
            });
        }

        match self.config.overflow_policy {
            RingOverflowPolicy::DropNewestPreserveHistory => {
                let seq = frame.sequence_id;
                self.dropped_newest_total.fetch_add(1, Ordering::Relaxed);
                Ok(PublishOutcome::DroppedNewest { sequence_id: seq })
            }
            RingOverflowPolicy::OverwriteOldestKeepLatest => {
                let oldest_slot = head & self.slot_mask;
                let evicted_sequence_id = self.slots[oldest_slot]
                    .as_ref()
                    .map(|f| f.sequence_id)
                    .unwrap_or(0);
                self.head_index
                    .store(head.wrapping_add(1), Ordering::Release);
                let slot_index = tail & self.slot_mask;
                self.slots[slot_index] = Some(frame);
                self.tail_index
                    .store(tail.wrapping_add(1), Ordering::Release);
                self.published_total.fetch_add(1, Ordering::Relaxed);
                self.overwritten_oldest_total
                    .fetch_add(1, Ordering::Relaxed);
                Ok(PublishOutcome::OverwrittenOldest {
                    evicted_sequence_id,
                    slot_index,
                })
            }
            RingOverflowPolicy::CoalesceIntoTailPeakPreserve => {
                let tail_slot = tail.wrapping_sub(1) & self.slot_mask;
                let merged_frame = match self.slots[tail_slot].as_ref() {
                    Some(existing) => {
                        existing.merge_peak_preserving(&frame, self.config.max_tracks)?
                    }
                    None => frame,
                };
                let merged_block_span = merged_frame.block_span_count;
                self.slots[tail_slot] = Some(merged_frame);
                self.published_total.fetch_add(1, Ordering::Relaxed);
                self.coalesced_tail_total.fetch_add(1, Ordering::Relaxed);
                Ok(PublishOutcome::CoalescedIntoTail {
                    merged_block_span,
                    slot_index: tail_slot,
                })
            }
        }
    }

    pub fn drain_coalesced_for_ui(
        &mut self,
    ) -> Result<Option<AudioBlockTelemetryFrame>, MeterBridgeError> {
        let mut head = self.head_index.load(Ordering::Relaxed);
        let tail = self.tail_index.load(Ordering::Acquire);
        let mut accumulated: Option<AudioBlockTelemetryFrame> = None;
        let mut drained: u64 = 0;

        while head != tail {
            let slot_index = head & self.slot_mask;
            if let Some(frame) = self.slots[slot_index].take() {
                drained += 1;
                accumulated = match accumulated {
                    Some(prev) => Some(prev.merge_peak_preserving(&frame, self.config.max_tracks)?),
                    None => Some(frame),
                };
            }
            head = head.wrapping_add(1);
        }

        if drained > 0 {
            self.head_index.store(head, Ordering::Release);
            self.drained_frames_total
                .fetch_add(drained, Ordering::Relaxed);
        }
        Ok(accumulated)
    }

    pub fn backpressure_stats(&self) -> BackpressureStats {
        BackpressureStats {
            published_total: self.published_total.load(Ordering::Relaxed),
            dropped_newest_total: self.dropped_newest_total.load(Ordering::Relaxed),
            overwritten_oldest_total: self.overwritten_oldest_total.load(Ordering::Relaxed),
            coalesced_tail_total: self.coalesced_tail_total.load(Ordering::Relaxed),
            drained_frames_total: self.drained_frames_total.load(Ordering::Relaxed),
            current_occupancy: self.occupancy(),
            ring_capacity: self.config.ring_capacity_slots,
        }
    }

    pub fn publish_contract(&self) -> ZeroBlockingPublishContract {
        let ratio = self.config.nominal_downsample_ratio();
        let policy_text = match self.config.overflow_policy {
            RingOverflowPolicy::DropNewestPreserveHistory => "满环丢弃新帧并保留历史序列",
            RingOverflowPolicy::OverwriteOldestKeepLatest => "满环覆盖最旧槽位并优先最新电平",
            RingOverflowPolicy::CoalesceIntoTailPeakPreserve => "满环尾部保峰合并以防漏削波",
        };
        ZeroBlockingPublishContract {
            is_single_producer_single_consumer: true,
            uses_power_of_two_bitmask: self.config.ring_capacity_slots.is_power_of_two(),
            audio_thread_mutex_count: 0,
            nominal_blocks_per_ui_frame: ratio,
            overflow_policy: self.config.overflow_policy,
            contract_summary: format!(
                "单生产单消费无锁环形遥测契约：容量 {} 槽，界面刷新 {} 赫兹，降采样比 {:.2}，策略：{}",
                self.config.ring_capacity_slots,
                self.config.ui_refresh_rate.as_hz(),
                ratio,
                policy_text
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelDisplayState {
    pub display_peak_dbfs: f64,
    pub display_rms_dbfs: f64,
    pub display_true_peak_dbtp: f64,
    pub peak_hold_dbfs: f64,
    pub peak_hold_remaining_ms: f64,
    pub clip_latched: bool,
    pub clip_sample_count: u32,
    pub display_gain_reduction_db: f64,
}

impl ChannelDisplayState {
    fn from_floor(floor_db: f64) -> Self {
        Self {
            display_peak_dbfs: floor_db,
            display_rms_dbfs: floor_db,
            display_true_peak_dbtp: floor_db,
            peak_hold_dbfs: floor_db,
            peak_hold_remaining_ms: 0.0,
            clip_latched: false,
            clip_sample_count: 0,
            display_gain_reduction_db: 0.0,
        }
    }

    fn apply_ballistics(
        &mut self,
        incoming: Option<&ChannelMeterReading>,
        elapsed_ms: f64,
        profile: &BallisticsProfile,
    ) {
        let dt_sec = elapsed_ms / 1000.0;
        let peak_drop = profile.peak_fall_db_per_sec * dt_sec;
        let rms_drop = profile.rms_fall_db_per_sec * dt_sec;
        let gr_release = profile.gain_reduction_release_db_per_sec * dt_sec;

        let decayed_peak = (self.display_peak_dbfs - peak_drop).max(profile.floor_db);
        let decayed_rms = (self.display_rms_dbfs - rms_drop).max(profile.floor_db);
        let decayed_tp = (self.display_true_peak_dbtp - peak_drop).max(profile.floor_db);
        let released_gr = (self.display_gain_reduction_db - gr_release).max(0.0);

        if let Some(sample) = incoming {
            self.display_peak_dbfs = sample.peak_dbfs.max(decayed_peak).max(profile.floor_db);
            self.display_rms_dbfs = sample.rms_dbfs.max(decayed_rms).max(profile.floor_db);
            self.display_true_peak_dbtp =
                sample.true_peak_dbtp.max(decayed_tp).max(profile.floor_db);
            self.display_gain_reduction_db = sample.gain_reduction_db.max(released_gr);

            let triggered_clip = sample.clip_latched
                || sample.peak_dbfs >= profile.clip_threshold_dbfs
                || sample.true_peak_dbtp >= profile.clip_threshold_dbfs;
            if triggered_clip {
                self.clip_latched = true;
            }
            self.clip_sample_count = self
                .clip_sample_count
                .saturating_add(sample.clip_sample_count);

            if sample.peak_dbfs >= self.peak_hold_dbfs {
                self.peak_hold_dbfs = sample.peak_dbfs.max(profile.floor_db);
                self.peak_hold_remaining_ms = f64::from(profile.peak_hold_ms);
            } else {
                self.advance_peak_hold(elapsed_ms, profile);
            }
        } else {
            self.display_peak_dbfs = decayed_peak;
            self.display_rms_dbfs = decayed_rms;
            self.display_true_peak_dbtp = decayed_tp;
            self.display_gain_reduction_db = released_gr;
            self.advance_peak_hold(elapsed_ms, profile);
        }
    }

    fn advance_peak_hold(&mut self, elapsed_ms: f64, profile: &BallisticsProfile) {
        if self.peak_hold_remaining_ms >= elapsed_ms {
            self.peak_hold_remaining_ms -= elapsed_ms;
        } else {
            let decay_ms = elapsed_ms - self.peak_hold_remaining_ms;
            self.peak_hold_remaining_ms = 0.0;
            let hold_drop = profile.peak_fall_db_per_sec * (decay_ms / 1000.0);
            self.peak_hold_dbfs = (self.peak_hold_dbfs - hold_drop).max(self.display_peak_dbfs);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackDisplayState {
    pub track_id: u32,
    pub channels: Vec<ChannelDisplayState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiRenderSnapshot {
    pub frame_index: u64,
    pub target_refresh_hz: u16,
    pub drained_audio_blocks: u32,
    pub active_clip_tracks: BTreeSet<u32>,
    pub tracks: BTreeMap<u32, TrackDisplayState>,
    pub backpressure: BackpressureStats,
    pub diagnostic_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiTickReport {
    ThrottledSkipped {
        accumulated_ms: f64,
        frame_interval_ms: f64,
        pending_ring_slots: usize,
    },
    Rendered(UiRenderSnapshot),
}

pub struct MeterBridgeUiEngine {
    config: MeterBridgeSpecConfig,
    accumulated_ms: f64,
    frame_index: u64,
    tracks: BTreeMap<u32, TrackDisplayState>,
}

impl MeterBridgeUiEngine {
    pub fn new(config: MeterBridgeSpecConfig) -> Result<Self, MeterBridgeError> {
        config.validate()?;
        Ok(Self {
            config,
            accumulated_ms: 0.0,
            frame_index: 0,
            tracks: BTreeMap::new(),
        })
    }

    pub fn advance_ui_tick(
        &mut self,
        ring: &mut SpscTelemetryRing,
        delta_ms: f64,
    ) -> Result<UiTickReport, MeterBridgeError> {
        if !delta_ms.is_finite() || delta_ms < 0.0 {
            return Err(MeterBridgeError::InvalidElapsedTime { delta_ms });
        }
        self.accumulated_ms += delta_ms;
        let interval_ms = self.config.ui_refresh_rate.frame_interval_ms();
        if self.accumulated_ms + 1e-6 < interval_ms {
            return Ok(UiTickReport::ThrottledSkipped {
                accumulated_ms: self.accumulated_ms,
                frame_interval_ms: interval_ms,
                pending_ring_slots: ring.occupancy(),
            });
        }

        let effective_ms = self.accumulated_ms;
        self.accumulated_ms = 0.0;
        let drained_frame = ring.drain_coalesced_for_ui()?;
        let drained_audio_blocks = drained_frame
            .as_ref()
            .map(|f| f.block_span_count)
            .unwrap_or(0);

        let mut updated_ids = BTreeSet::new();
        if let Some(frame) = drained_frame {
            for (track_id, incoming_track) in &frame.tracks {
                updated_ids.insert(*track_id);
                let state = self.tracks.entry(*track_id).or_insert_with(|| {
                    let mut channels = Vec::with_capacity(incoming_track.channels.len());
                    for _ in 0..incoming_track.channels.len() {
                        channels.push(ChannelDisplayState::from_floor(
                            self.config.ballistics.floor_db,
                        ));
                    }
                    TrackDisplayState {
                        track_id: *track_id,
                        channels,
                    }
                });

                if state.channels.len() != incoming_track.channels.len() {
                    return Err(MeterBridgeError::ChannelLayoutMismatch {
                        track_id: *track_id,
                        expected: u8::try_from(state.channels.len()).unwrap_or(u8::MAX),
                        actual: u8::try_from(incoming_track.channels.len()).unwrap_or(u8::MAX),
                    });
                }

                for (ch_state, reading) in state
                    .channels
                    .iter_mut()
                    .zip(incoming_track.channels.iter())
                {
                    ch_state.apply_ballistics(Some(reading), effective_ms, &self.config.ballistics);
                }
            }
        }

        for (track_id, state) in &mut self.tracks {
            if !updated_ids.contains(track_id) {
                for ch_state in &mut state.channels {
                    ch_state.apply_ballistics(None, effective_ms, &self.config.ballistics);
                }
            }
        }

        let mut active_clip_tracks = BTreeSet::new();
        for (track_id, state) in &self.tracks {
            if state.channels.iter().any(|ch| ch.clip_latched) {
                active_clip_tracks.insert(*track_id);
            }
        }

        self.frame_index += 1;
        let backpressure = ring.backpressure_stats();
        let diagnostic_summary = format!(
            "电平表桥第 {} 帧已渲染（{} 赫兹）：聚合音频块 {} 个，活跃音轨 {} 轨，削波锁存 {} 轨，累计丢帧 {}，覆写 {}，尾部合并 {}",
            self.frame_index,
            self.config.ui_refresh_rate.as_hz(),
            drained_audio_blocks,
            self.tracks.len(),
            active_clip_tracks.len(),
            backpressure.dropped_newest_total,
            backpressure.overwritten_oldest_total,
            backpressure.coalesced_tail_total
        );

        Ok(UiTickReport::Rendered(UiRenderSnapshot {
            frame_index: self.frame_index,
            target_refresh_hz: self.config.ui_refresh_rate.as_hz(),
            drained_audio_blocks,
            active_clip_tracks,
            tracks: self.tracks.clone(),
            backpressure,
            diagnostic_summary,
        }))
    }

    pub fn clear_track_clip_latch(&mut self, track_id: u32) -> Result<(), MeterBridgeError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(MeterBridgeError::UnknownTrack { track_id });
        };
        for ch in &mut track.channels {
            ch.clip_latched = false;
            ch.clip_sample_count = 0;
        }
        Ok(())
    }

    pub fn clear_all_clip_latches(&mut self) -> usize {
        let mut cleared = 0usize;
        for track in self.tracks.values_mut() {
            let mut had_clip = false;
            for ch in &mut track.channels {
                if ch.clip_latched || ch.clip_sample_count > 0 {
                    had_clip = true;
                }
                ch.clip_latched = false;
                ch.clip_sample_count = 0;
            }
            if had_clip {
                cleared += 1;
            }
        }
        cleared
    }
}

#[cfg(test)]
mod tests;
