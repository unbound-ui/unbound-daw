use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_RING_CAPACITY_FRAMES: u64 = 48000 * 120;
const MIN_RING_CAPACITY_FRAMES: u64 = 64;
const MAX_RING_CAPACITY_FRAMES: u64 = 192000 * 600;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 192000;
const MAX_CHANNELS: u16 = 32;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const DEFAULT_PPQ: u32 = 960;
const MIN_SILENCE_GATE_DBFS: f64 = -96.0;
const DEFAULT_FADE_MS: f64 = 10.0;
const MAX_FADE_MS: f64 = 250.0;
const MAX_HISTORY_DEPTH: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn spec_schema_version() -> &'static str {
    "timeline_capture_retrospective_audio_ring_buffer_spec_v1"
}

pub fn default_ring_capacity_frames() -> u64 {
    DEFAULT_RING_CAPACITY_FRAMES
}

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

pub fn default_fade_ms() -> f64 {
    DEFAULT_FADE_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RetrospectiveTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RetrospectiveSessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CaptureTakeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommitRegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BeatAlignMode {
    Off,
    #[default]
    NearestSubdivision,
    FloorBar,
    CeilBar,
    FloorBeat,
    CeilBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopTruncationPolicy {
    #[default]
    KeepLatestFullWindow,
    KeepLatestLoopCycle,
    KeepUntilSilenceBoundary,
    PreservePreRollAndTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RingOverflowPolicy {
    #[default]
    OverwriteOldest,
    DropIncoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureCommitState {
    #[default]
    Idle,
    Capturing,
    ArmedForCommit,
    Committed,
    RolledBack,
}

pub fn beat_align_mode_label_zh(mode: BeatAlignMode) -> &'static str {
    match mode {
        BeatAlignMode::Off => "自由帧定位",
        BeatAlignMode::NearestSubdivision => "最近细分吸附",
        BeatAlignMode::FloorBar => "向下对齐小节",
        BeatAlignMode::CeilBar => "向上对齐小节",
        BeatAlignMode::FloorBeat => "向下对齐拍点",
        BeatAlignMode::CeilBeat => "向上对齐拍点",
    }
}

pub fn truncation_policy_label_zh(policy: LoopTruncationPolicy) -> &'static str {
    match policy {
        LoopTruncationPolicy::KeepLatestFullWindow => "保留完整环形窗口",
        LoopTruncationPolicy::KeepLatestLoopCycle => "保留最近循环周期",
        LoopTruncationPolicy::KeepUntilSilenceBoundary => "按静音边界截断",
        LoopTruncationPolicy::PreservePreRollAndTail => "保留预卷与尾音余量",
    }
}

pub fn overflow_policy_label_zh(policy: RingOverflowPolicy) -> &'static str {
    match policy {
        RingOverflowPolicy::OverwriteOldest => "覆盖最旧帧",
        RingOverflowPolicy::DropIncoming => "丢弃新入帧",
    }
}

pub fn capture_state_label_zh(state: CaptureCommitState) -> &'static str {
    match state {
        CaptureCommitState::Idle => "空闲",
        CaptureCommitState::Capturing => "后台缓存中",
        CaptureCommitState::ArmedForCommit => "待截断落盘",
        CaptureCommitState::Committed => "已对齐落盘",
        CaptureCommitState::RolledBack => "已回滚",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetrospectiveCaptureError {
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    InvalidRingCapacity(u64),
    InvalidTempoBpm,
    InvalidTimeSignature,
    InvalidPpq(u32),
    InvalidSubdivision(u32),
    InvalidFadeDuration,
    InvalidSilenceThreshold,
    InvalidCommitRange,
    EmptyRingBuffer,
    FrameOutOfRetainedWindow,
    TrackAlreadyRegistered(RetrospectiveTrackId),
    TrackNotFound(RetrospectiveTrackId),
    TakeNotFound(CaptureTakeId),
    NonFiniteSampleDetected,
    FrameLengthChannelMismatch,
    ArithmeticOverflow,
    NothingToUndo,
    NothingToRedo,
}

impl fmt::Display for RetrospectiveCaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{rate} Hz，允许范围为 8000 至 192000 Hz")
            }
            Self::InvalidChannelCount(channels) => {
                write!(f, "声道数无效：{channels}，允许范围为 1 至 32")
            }
            Self::InvalidRingCapacity(frames) => {
                write!(f, "环形缓存容量无效：{frames} 帧，超出允许区间")
            }
            Self::InvalidTempoBpm => {
                write!(f, "速度参数无效，必须为 20.0 至 400.0 之间的有限数值")
            }
            Self::InvalidTimeSignature => {
                write!(f, "拍号无效，分子须大于 0 且分母须为 1、2、4、8、16 或 32")
            }
            Self::InvalidPpq(ppq) => {
                write!(f, "每四分音符刻度数无效：{ppq}，必须大于 0")
            }
            Self::InvalidSubdivision(sub) => {
                write!(f, "每拍细分精度无效：{sub}，必须大于 0")
            }
            Self::InvalidFadeDuration => {
                write!(
                    f,
                    "淡入淡出时长无效，必须为 0.0 至 250.0 毫秒之间的有限数值"
                )
            }
            Self::InvalidSilenceThreshold => {
                write!(f, "静音阈值无效，必须为 -96.0 至 0.0 dBFS 之间的有限数值")
            }
            Self::InvalidCommitRange => {
                write!(f, "截断落盘范围无效，结束帧必须严格大于起始帧")
            }
            Self::EmptyRingBuffer => {
                write!(f, "环形缓存为空，无法执行回顾式截断落盘")
            }
            Self::FrameOutOfRetainedWindow => {
                write!(f, "请求截断的帧区间超出环形缓存当前保留窗口")
            }
            Self::TrackAlreadyRegistered(track_id) => {
                write!(f, "轨道 {} 已注册回顾式录音缓存", track_id.0)
            }
            Self::TrackNotFound(track_id) => {
                write!(f, "找不到轨道 {} 的回顾式录音缓存", track_id.0)
            }
            Self::TakeNotFound(take_id) => {
                write!(f, "找不到回顾式录音片段 {}", take_id.0)
            }
            Self::NonFiniteSampleDetected => {
                write!(f, "输入音频包含非有限采样值（NaN 或无穷大）")
            }
            Self::FrameLengthChannelMismatch => {
                write!(f, "交错音频采样长度不能被声道数整除")
            }
            Self::ArithmeticOverflow => {
                write!(f, "帧号或节拍刻度计算发生溢出")
            }
            Self::NothingToUndo => {
                write!(f, "回顾式落盘历史为空，无可撤销记录")
            }
            Self::NothingToRedo => {
                write!(f, "回顾式落盘重做栈为空，无可重做记录")
            }
        }
    }
}

impl Error for RetrospectiveCaptureError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoGridSpec {
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub ppq: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub bar_offset_ticks: u64,
}

impl TempoGridSpec {
    pub fn validate(&self) -> Result<(), RetrospectiveCaptureError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(RetrospectiveCaptureError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm < MIN_BPM || self.tempo_bpm > MAX_BPM {
            return Err(RetrospectiveCaptureError::InvalidTempoBpm);
        }
        if self.ppq == 0 {
            return Err(RetrospectiveCaptureError::InvalidPpq(self.ppq));
        }
        let valid_den = matches!(self.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.time_sig_numerator == 0 || !valid_den {
            return Err(RetrospectiveCaptureError::InvalidTimeSignature);
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self) -> Result<u64, RetrospectiveCaptureError> {
        self.validate()?;
        let num = u64::from(self.ppq)
            .checked_mul(4)
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;
        let den = u64::from(self.time_sig_denominator);
        let ticks = num / den;
        if ticks == 0 {
            return Err(RetrospectiveCaptureError::InvalidTimeSignature);
        }
        Ok(ticks)
    }

    pub fn ticks_per_bar(&self) -> Result<u64, RetrospectiveCaptureError> {
        let per_beat = self.ticks_per_beat()?;
        per_beat
            .checked_mul(u64::from(self.time_sig_numerator))
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)
    }

    pub fn frames_per_tick(&self) -> Result<f64, RetrospectiveCaptureError> {
        self.validate()?;
        let frames_per_quarter = (f64::from(self.sample_rate_hz) * 60.0) / self.tempo_bpm;
        Ok(frames_per_quarter / f64::from(self.ppq))
    }

    pub fn frame_to_tick(&self, frame: u64) -> Result<u64, RetrospectiveCaptureError> {
        let fpt = self.frames_per_tick()?;
        let raw = (frame as f64 / fpt).round();
        if !raw.is_finite() || raw < 0.0 || raw > u64::MAX as f64 {
            return Err(RetrospectiveCaptureError::ArithmeticOverflow);
        }
        Ok(raw as u64)
    }

    pub fn tick_to_frame(&self, tick: u64) -> Result<u64, RetrospectiveCaptureError> {
        let fpt = self.frames_per_tick()?;
        let raw = (tick as f64 * fpt).round();
        if !raw.is_finite() || raw < 0.0 || raw > u64::MAX as f64 {
            return Err(RetrospectiveCaptureError::ArithmeticOverflow);
        }
        Ok(raw as u64)
    }

    pub fn align_frame(
        &self,
        frame: u64,
        mode: BeatAlignMode,
        subdivision_per_beat: u32,
    ) -> Result<u64, RetrospectiveCaptureError> {
        self.validate()?;
        if mode == BeatAlignMode::Off {
            return Ok(frame);
        }
        if subdivision_per_beat == 0 {
            return Err(RetrospectiveCaptureError::InvalidSubdivision(
                subdivision_per_beat,
            ));
        }
        let tick = self.frame_to_tick(frame)?;
        let beat_ticks = self.ticks_per_beat()?;
        let bar_ticks = self.ticks_per_bar()?;
        let relative_tick = tick.saturating_sub(self.bar_offset_ticks);
        let aligned_rel = match mode {
            BeatAlignMode::Off => relative_tick,
            BeatAlignMode::NearestSubdivision => {
                let step = (beat_ticks / u64::from(subdivision_per_beat)).max(1);
                let rem = relative_tick % step;
                let base = relative_tick - rem;
                if rem * 2 >= step {
                    base.checked_add(step)
                        .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?
                } else {
                    base
                }
            }
            BeatAlignMode::FloorBar => (relative_tick / bar_ticks) * bar_ticks,
            BeatAlignMode::CeilBar => {
                let rem = relative_tick % bar_ticks;
                if rem == 0 {
                    relative_tick
                } else {
                    relative_tick
                        .checked_add(bar_ticks - rem)
                        .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?
                }
            }
            BeatAlignMode::FloorBeat => (relative_tick / beat_ticks) * beat_ticks,
            BeatAlignMode::CeilBeat => {
                let rem = relative_tick % beat_ticks;
                if rem == 0 {
                    relative_tick
                } else {
                    relative_tick
                        .checked_add(beat_ticks - rem)
                        .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?
                }
            }
        };
        let aligned_tick = self
            .bar_offset_ticks
            .checked_add(aligned_rel)
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;
        self.tick_to_frame(aligned_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetrospectiveRingConfig {
    pub capacity_frames: u64,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub overflow_policy: RingOverflowPolicy,
    pub truncation_policy: LoopTruncationPolicy,
    pub pre_roll_frames: u64,
    pub tail_pad_frames: u64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub loop_cycle_frames: Option<u64>,
    pub silence_threshold_dbfs: f64,
}

impl RetrospectiveRingConfig {
    pub fn validate(&self) -> Result<(), RetrospectiveCaptureError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(RetrospectiveCaptureError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(RetrospectiveCaptureError::InvalidChannelCount(
                self.channels,
            ));
        }
        if self.capacity_frames < MIN_RING_CAPACITY_FRAMES
            || self.capacity_frames > MAX_RING_CAPACITY_FRAMES
        {
            return Err(RetrospectiveCaptureError::InvalidRingCapacity(
                self.capacity_frames,
            ));
        }
        if !self.fade_in_ms.is_finite()
            || self.fade_in_ms < 0.0
            || self.fade_in_ms > MAX_FADE_MS
            || !self.fade_out_ms.is_finite()
            || self.fade_out_ms < 0.0
            || self.fade_out_ms > MAX_FADE_MS
        {
            return Err(RetrospectiveCaptureError::InvalidFadeDuration);
        }
        if !self.silence_threshold_dbfs.is_finite()
            || self.silence_threshold_dbfs < MIN_SILENCE_GATE_DBFS
            || self.silence_threshold_dbfs > 0.0
        {
            return Err(RetrospectiveCaptureError::InvalidSilenceThreshold);
        }
        if let Some(cycle) = self.loop_cycle_frames
            && cycle == 0
        {
            return Err(RetrospectiveCaptureError::InvalidCommitRange);
        }
        Ok(())
    }

    pub fn retained_duration_ms(&self) -> f64 {
        (self.capacity_frames as f64 * 1000.0) / f64::from(self.sample_rate_hz)
    }

    pub fn fade_ms_to_frames(&self, ms: f64) -> u64 {
        let raw = (ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if !raw.is_finite() || raw <= 0.0 {
            0
        } else {
            raw as u64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushSummary {
    pub accepted_frames: u64,
    pub dropped_frames: u64,
    pub wrap_events: u64,
    pub retained_start_frame: u64,
    pub retained_end_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CaptureTruncateRequest {
    pub requested_start_frame: Option<u64>,
    pub requested_end_frame: Option<u64>,
    pub beat_align_mode: BeatAlignMode,
    pub subdivision_per_beat: u32,
    pub override_policy: Option<LoopTruncationPolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruncatedWindowPlan {
    pub raw_start_frame: u64,
    pub raw_end_frame: u64,
    pub aligned_start_frame: u64,
    pub aligned_end_frame: u64,
    pub aligned_start_tick: u64,
    pub aligned_end_tick: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub truncation_policy: LoopTruncationPolicy,
    pub beat_align_mode: BeatAlignMode,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub clipped_to_retained_bounds: bool,
}

#[derive(Debug, Clone)]
pub struct AudioRingBuffer {
    config: RetrospectiveRingConfig,
    samples: Vec<f32>,
    write_pos_frame: usize,
    retained_start_frame: u64,
    retained_end_frame: u64,
    dropped_frames_total: u64,
    wrap_count: u64,
}

impl AudioRingBuffer {
    pub fn new(config: RetrospectiveRingConfig) -> Result<Self, RetrospectiveCaptureError> {
        config.validate()?;
        let total_samples = (config.capacity_frames as usize)
            .checked_mul(usize::from(config.channels))
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;
        Ok(Self {
            config,
            samples: vec![0.0_f32; total_samples],
            write_pos_frame: 0,
            retained_start_frame: 0,
            retained_end_frame: 0,
            dropped_frames_total: 0,
            wrap_count: 0,
        })
    }

    pub fn config(&self) -> &RetrospectiveRingConfig {
        &self.config
    }

    pub fn retained_span(&self) -> (u64, u64) {
        (self.retained_start_frame, self.retained_end_frame)
    }

    pub fn retained_frames(&self) -> u64 {
        self.retained_end_frame
            .saturating_sub(self.retained_start_frame)
    }

    pub fn dropped_frames_total(&self) -> u64 {
        self.dropped_frames_total
    }

    pub fn wrap_count(&self) -> u64 {
        self.wrap_count
    }

    pub fn clear(&mut self) {
        for slot in &mut self.samples {
            *slot = 0.0_f32;
        }
        self.write_pos_frame = 0;
        self.retained_start_frame = 0;
        self.retained_end_frame = 0;
    }

    pub fn push_interleaved(
        &mut self,
        interleaved: &[f32],
    ) -> Result<PushSummary, RetrospectiveCaptureError> {
        let ch = usize::from(self.config.channels);
        if !interleaved.len().is_multiple_of(ch) {
            return Err(RetrospectiveCaptureError::FrameLengthChannelMismatch);
        }
        for sample in interleaved {
            if !sample.is_finite() {
                return Err(RetrospectiveCaptureError::NonFiniteSampleDetected);
            }
        }
        let incoming_frames = (interleaved.len() / ch) as u64;
        if incoming_frames == 0 {
            return Ok(PushSummary {
                accepted_frames: 0,
                dropped_frames: 0,
                wrap_events: 0,
                retained_start_frame: self.retained_start_frame,
                retained_end_frame: self.retained_end_frame,
            });
        }
        let cap = self.config.capacity_frames;
        let cap_usize = cap as usize;
        let mut accepted = 0_u64;
        let mut dropped = 0_u64;
        let mut wraps = 0_u64;

        for frame_idx in 0..(incoming_frames as usize) {
            let currently_retained = self.retained_frames();
            if self.config.overflow_policy == RingOverflowPolicy::DropIncoming
                && currently_retained >= cap
            {
                dropped += 1;
                self.dropped_frames_total = self.dropped_frames_total.saturating_add(1);
                continue;
            }
            let dst_base = self.write_pos_frame * ch;
            let src_base = frame_idx * ch;
            for c in 0..ch {
                if let (Some(dst), Some(src)) = (
                    self.samples.get_mut(dst_base + c),
                    interleaved.get(src_base + c),
                ) {
                    *dst = *src;
                }
            }
            self.write_pos_frame += 1;
            if self.write_pos_frame >= cap_usize {
                self.write_pos_frame = 0;
                wraps += 1;
                self.wrap_count = self.wrap_count.saturating_add(1);
            }
            self.retained_end_frame = self
                .retained_end_frame
                .checked_add(1)
                .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;
            if self
                .retained_end_frame
                .saturating_sub(self.retained_start_frame)
                > cap
            {
                self.retained_start_frame = self.retained_end_frame.saturating_sub(cap);
                self.dropped_frames_total = self.dropped_frames_total.saturating_add(1);
                dropped += 1;
            }
            accepted += 1;
        }

        Ok(PushSummary {
            accepted_frames: accepted,
            dropped_frames: dropped,
            wrap_events: wraps,
            retained_start_frame: self.retained_start_frame,
            retained_end_frame: self.retained_end_frame,
        })
    }

    pub fn read_frame_range(
        &self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<Vec<f32>, RetrospectiveCaptureError> {
        if self.retained_frames() == 0 {
            return Err(RetrospectiveCaptureError::EmptyRingBuffer);
        }
        if end_frame <= start_frame {
            return Err(RetrospectiveCaptureError::InvalidCommitRange);
        }
        if start_frame < self.retained_start_frame || end_frame > self.retained_end_frame {
            return Err(RetrospectiveCaptureError::FrameOutOfRetainedWindow);
        }
        let ch = usize::from(self.config.channels);
        let cap = self.config.capacity_frames as usize;
        let frame_count = (end_frame - start_frame) as usize;
        let mut out = Vec::with_capacity(
            frame_count
                .checked_mul(ch)
                .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?,
        );
        let base_slot = (self.write_pos_frame + cap - (self.retained_frames() as usize)) % cap;
        let offset_from_retained = (start_frame - self.retained_start_frame) as usize;

        for idx in 0..frame_count {
            let slot = (base_slot + offset_from_retained + idx) % cap;
            let src_base = slot * ch;
            for c in 0..ch {
                let sample = self.samples.get(src_base + c).copied().unwrap_or(0.0_f32);
                out.push(sample);
            }
        }
        Ok(out)
    }

    pub fn compute_truncated_window(
        &self,
        request: &CaptureTruncateRequest,
        tempo: &TempoGridSpec,
    ) -> Result<TruncatedWindowPlan, RetrospectiveCaptureError> {
        tempo.validate()?;
        if self.retained_frames() == 0 {
            return Err(RetrospectiveCaptureError::EmptyRingBuffer);
        }
        let policy = request
            .override_policy
            .unwrap_or(self.config.truncation_policy);
        let retained_start = self.retained_start_frame;
        let retained_end = self.retained_end_frame;

        let (mut raw_start, mut raw_end) = match policy {
            LoopTruncationPolicy::KeepLatestFullWindow => (
                request.requested_start_frame.unwrap_or(retained_start),
                request.requested_end_frame.unwrap_or(retained_end),
            ),
            LoopTruncationPolicy::KeepLatestLoopCycle => {
                let end = request.requested_end_frame.unwrap_or(retained_end);
                let cycle = self
                    .config
                    .loop_cycle_frames
                    .unwrap_or(self.config.capacity_frames);
                let start = end.saturating_sub(cycle);
                (start, end)
            }
            LoopTruncationPolicy::KeepUntilSilenceBoundary => {
                let base_start = request.requested_start_frame.unwrap_or(retained_start);
                let base_end = request.requested_end_frame.unwrap_or(retained_end);
                let clamped_s = base_start.max(retained_start);
                let clamped_e = base_end.min(retained_end);
                if clamped_e <= clamped_s {
                    return Err(RetrospectiveCaptureError::InvalidCommitRange);
                }
                let data = self.read_frame_range(clamped_s, clamped_e)?;
                let threshold_lin = 10.0_f64.powf(self.config.silence_threshold_dbfs / 20.0);
                let (first_active, last_active) =
                    find_active_bounds(&data, usize::from(self.config.channels), threshold_lin);
                (clamped_s + first_active, clamped_s + last_active)
            }
            LoopTruncationPolicy::PreservePreRollAndTail => {
                let req_s = request.requested_start_frame.unwrap_or(retained_start);
                let req_e = request.requested_end_frame.unwrap_or(retained_end);
                (
                    req_s.saturating_sub(self.config.pre_roll_frames),
                    req_e.saturating_add(self.config.tail_pad_frames),
                )
            }
        };

        let mut clipped = false;
        if raw_start < retained_start {
            raw_start = retained_start;
            clipped = true;
        }
        if raw_end > retained_end {
            raw_end = retained_end;
            clipped = true;
        }
        if raw_end <= raw_start {
            return Err(RetrospectiveCaptureError::InvalidCommitRange);
        }

        let mut aligned_start = tempo.align_frame(
            raw_start,
            request.beat_align_mode,
            request.subdivision_per_beat,
        )?;
        let mut aligned_end = tempo.align_frame(
            raw_end,
            request.beat_align_mode,
            request.subdivision_per_beat,
        )?;

        if aligned_start < retained_start {
            aligned_start = retained_start;
            clipped = true;
        }
        if aligned_end > retained_end {
            aligned_end = retained_end;
            clipped = true;
        }
        if aligned_end <= aligned_start {
            aligned_start = raw_start;
            aligned_end = raw_end;
        }

        let span = aligned_end.saturating_sub(aligned_start);
        let half_span = span / 2;
        let fade_in_frames = self
            .config
            .fade_ms_to_frames(self.config.fade_in_ms)
            .min(half_span);
        let fade_out_frames = self
            .config
            .fade_ms_to_frames(self.config.fade_out_ms)
            .min(half_span);

        let aligned_start_tick = tempo.frame_to_tick(aligned_start)?;
        let aligned_end_tick = tempo.frame_to_tick(aligned_end)?;
        let window_samples = self.read_frame_range(aligned_start, aligned_end)?;
        let (peak_dbfs, rms_dbfs) = compute_level_metrics(&window_samples);

        Ok(TruncatedWindowPlan {
            raw_start_frame: raw_start,
            raw_end_frame: raw_end,
            aligned_start_frame: aligned_start,
            aligned_end_frame: aligned_end,
            aligned_start_tick,
            aligned_end_tick,
            fade_in_frames,
            fade_out_frames,
            truncation_policy: policy,
            beat_align_mode: request.beat_align_mode,
            peak_dbfs,
            rms_dbfs,
            clipped_to_retained_bounds: clipped,
        })
    }
}

fn find_active_bounds(interleaved: &[f32], channels: usize, threshold_lin: f64) -> (u64, u64) {
    if channels == 0 || interleaved.is_empty() {
        return (0, 0);
    }
    let frame_count = interleaved.len() / channels;
    let mut first: Option<usize> = None;
    let mut last: usize = 0;

    for f in 0..frame_count {
        let base = f * channels;
        let mut active = false;
        for c in 0..channels {
            let amp = interleaved
                .get(base + c)
                .map(|v| f64::from(v.abs()))
                .unwrap_or(0.0);
            if amp >= threshold_lin {
                active = true;
                break;
            }
        }
        if active {
            if first.is_none() {
                first = Some(f);
            }
            last = f + 1;
        }
    }

    match first {
        Some(start) => (start as u64, last as u64),
        None => (0, frame_count as u64),
    }
}

fn compute_level_metrics(samples: &[f32]) -> (f64, f64) {
    if samples.is_empty() {
        return (MIN_SILENCE_GATE_DBFS, MIN_SILENCE_GATE_DBFS);
    }
    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for s in samples {
        let v = f64::from(s.abs());
        if v > peak {
            peak = v;
        }
        sum_sq += v * v;
    }
    let rms = (sum_sq / samples.len() as f64).sqrt();
    let peak_dbfs = if peak <= 0.0 {
        MIN_SILENCE_GATE_DBFS
    } else {
        (20.0 * peak.log10()).max(MIN_SILENCE_GATE_DBFS)
    };
    let rms_dbfs = if rms <= 0.0 {
        MIN_SILENCE_GATE_DBFS
    } else {
        (20.0 * rms.log10()).max(MIN_SILENCE_GATE_DBFS)
    };
    (peak_dbfs, rms_dbfs)
}

fn compute_fnv1a_f32(samples: &[f32]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for sample in samples {
        for byte in sample.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureCommitManifest {
    pub take_id: CaptureTakeId,
    pub region_id: CommitRegionId,
    pub track_id: RetrospectiveTrackId,
    pub raw_start_frame: u64,
    pub raw_end_frame: u64,
    pub aligned_start_frame: u64,
    pub aligned_end_frame: u64,
    pub aligned_start_tick: u64,
    pub aligned_end_tick: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub truncation_policy: LoopTruncationPolicy,
    pub beat_align_mode: BeatAlignMode,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub sample_count: usize,
    pub checksum_fnv1a: u64,
    pub state: CaptureCommitState,
}

#[derive(Debug, Clone, PartialEq)]
struct CommittedTakeEntry {
    manifest: CaptureCommitManifest,
    audio_samples: Vec<f32>,
}

#[derive(Debug, Clone)]
struct TrackCaptureSlot {
    ring: AudioRingBuffer,
    state: CaptureCommitState,
    take_ids: BTreeSet<CaptureTakeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditSnapshot {
    pub session_id: RetrospectiveSessionId,
    pub schema_version: &'static str,
    pub active_tracks: BTreeSet<RetrospectiveTrackId>,
    pub committed_take_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub total_retained_frames: u64,
    pub total_dropped_frames: u64,
    pub total_committed_samples: usize,
}

#[derive(Debug, Clone)]
pub struct RetrospectiveCaptureRegistry {
    session_id: RetrospectiveSessionId,
    tracks: BTreeMap<RetrospectiveTrackId, TrackCaptureSlot>,
    committed_takes: BTreeMap<CaptureTakeId, CommittedTakeEntry>,
    undo_stack: Vec<CommittedTakeEntry>,
    redo_stack: Vec<CommittedTakeEntry>,
    next_take_id: u64,
    next_region_id: u64,
}

impl RetrospectiveCaptureRegistry {
    pub fn new(session_id: RetrospectiveSessionId) -> Self {
        Self {
            session_id,
            tracks: BTreeMap::new(),
            committed_takes: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_take_id: 1,
            next_region_id: 1,
        }
    }

    pub fn register_track(
        &mut self,
        track_id: RetrospectiveTrackId,
        config: RetrospectiveRingConfig,
    ) -> Result<(), RetrospectiveCaptureError> {
        if self.tracks.contains_key(&track_id) {
            return Err(RetrospectiveCaptureError::TrackAlreadyRegistered(track_id));
        }
        let ring = AudioRingBuffer::new(config)?;
        self.tracks.insert(
            track_id,
            TrackCaptureSlot {
                ring,
                state: CaptureCommitState::Idle,
                take_ids: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn track_state(
        &self,
        track_id: RetrospectiveTrackId,
    ) -> Result<CaptureCommitState, RetrospectiveCaptureError> {
        self.tracks
            .get(&track_id)
            .map(|slot| slot.state)
            .ok_or(RetrospectiveCaptureError::TrackNotFound(track_id))
    }

    pub fn push_audio(
        &mut self,
        track_id: RetrospectiveTrackId,
        interleaved: &[f32],
    ) -> Result<PushSummary, RetrospectiveCaptureError> {
        let slot = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RetrospectiveCaptureError::TrackNotFound(track_id))?;
        let summary = slot.ring.push_interleaved(interleaved)?;
        if summary.accepted_frames > 0 {
            slot.state = CaptureCommitState::Capturing;
        }
        Ok(summary)
    }

    pub fn commit_capture(
        &mut self,
        track_id: RetrospectiveTrackId,
        request: &CaptureTruncateRequest,
        tempo: &TempoGridSpec,
    ) -> Result<CaptureCommitManifest, RetrospectiveCaptureError> {
        let slot = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RetrospectiveCaptureError::TrackNotFound(track_id))?;
        slot.state = CaptureCommitState::ArmedForCommit;
        let plan = slot.ring.compute_truncated_window(request, tempo)?;
        let mut samples = slot
            .ring
            .read_frame_range(plan.aligned_start_frame, plan.aligned_end_frame)?;
        apply_linear_fades(
            &mut samples,
            usize::from(slot.ring.config().channels),
            plan.fade_in_frames as usize,
            plan.fade_out_frames as usize,
        );
        let checksum_fnv1a = compute_fnv1a_f32(&samples);
        let take_id = CaptureTakeId(self.next_take_id);
        let region_id = CommitRegionId(self.next_region_id);
        self.next_take_id = self
            .next_take_id
            .checked_add(1)
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;
        self.next_region_id = self
            .next_region_id
            .checked_add(1)
            .ok_or(RetrospectiveCaptureError::ArithmeticOverflow)?;

        let manifest = CaptureCommitManifest {
            take_id,
            region_id,
            track_id,
            raw_start_frame: plan.raw_start_frame,
            raw_end_frame: plan.raw_end_frame,
            aligned_start_frame: plan.aligned_start_frame,
            aligned_end_frame: plan.aligned_end_frame,
            aligned_start_tick: plan.aligned_start_tick,
            aligned_end_tick: plan.aligned_end_tick,
            fade_in_frames: plan.fade_in_frames,
            fade_out_frames: plan.fade_out_frames,
            truncation_policy: plan.truncation_policy,
            beat_align_mode: plan.beat_align_mode,
            peak_dbfs: plan.peak_dbfs,
            rms_dbfs: plan.rms_dbfs,
            sample_count: samples.len(),
            checksum_fnv1a,
            state: CaptureCommitState::Committed,
        };
        let entry = CommittedTakeEntry {
            manifest: manifest.clone(),
            audio_samples: samples,
        };
        slot.take_ids.insert(take_id);
        slot.state = CaptureCommitState::Committed;
        self.committed_takes.insert(take_id, entry.clone());
        self.undo_stack.push(entry);
        if self.undo_stack.len() > MAX_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        Ok(manifest)
    }

    pub fn undo_last_commit(&mut self) -> Result<CaptureCommitManifest, RetrospectiveCaptureError> {
        let mut entry = self
            .undo_stack
            .pop()
            .ok_or(RetrospectiveCaptureError::NothingToUndo)?;
        entry.manifest.state = CaptureCommitState::RolledBack;
        self.committed_takes.remove(&entry.manifest.take_id);
        if let Some(slot) = self.tracks.get_mut(&entry.manifest.track_id) {
            slot.take_ids.remove(&entry.manifest.take_id);
            slot.state = if slot.take_ids.is_empty() {
                if slot.ring.retained_frames() > 0 {
                    CaptureCommitState::Capturing
                } else {
                    CaptureCommitState::Idle
                }
            } else {
                CaptureCommitState::Committed
            };
        }
        let manifest = entry.manifest.clone();
        self.redo_stack.push(entry);
        Ok(manifest)
    }

    pub fn redo_last_commit(&mut self) -> Result<CaptureCommitManifest, RetrospectiveCaptureError> {
        let mut entry = self
            .redo_stack
            .pop()
            .ok_or(RetrospectiveCaptureError::NothingToRedo)?;
        entry.manifest.state = CaptureCommitState::Committed;
        let take_id = entry.manifest.take_id;
        let track_id = entry.manifest.track_id;
        if let Some(slot) = self.tracks.get_mut(&track_id) {
            slot.take_ids.insert(take_id);
            slot.state = CaptureCommitState::Committed;
        }
        let manifest = entry.manifest.clone();
        self.committed_takes.insert(take_id, entry.clone());
        self.undo_stack.push(entry);
        Ok(manifest)
    }

    pub fn take_audio_samples(
        &self,
        take_id: CaptureTakeId,
    ) -> Result<&[f32], RetrospectiveCaptureError> {
        self.committed_takes
            .get(&take_id)
            .map(|entry| entry.audio_samples.as_slice())
            .ok_or(RetrospectiveCaptureError::TakeNotFound(take_id))
    }

    pub fn build_audit_snapshot(&self) -> RegistryAuditSnapshot {
        let active_tracks: BTreeSet<RetrospectiveTrackId> = self.tracks.keys().copied().collect();
        let mut total_retained_frames = 0_u64;
        let mut total_dropped_frames = 0_u64;
        for slot in self.tracks.values() {
            total_retained_frames =
                total_retained_frames.saturating_add(slot.ring.retained_frames());
            total_dropped_frames =
                total_dropped_frames.saturating_add(slot.ring.dropped_frames_total());
        }
        let mut total_committed_samples = 0_usize;
        for entry in self.committed_takes.values() {
            total_committed_samples =
                total_committed_samples.saturating_add(entry.audio_samples.len());
        }
        RegistryAuditSnapshot {
            session_id: self.session_id,
            schema_version: spec_schema_version(),
            active_tracks,
            committed_take_count: self.committed_takes.len(),
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            total_retained_frames,
            total_dropped_frames,
            total_committed_samples,
        }
    }
}

fn apply_linear_fades(
    interleaved: &mut [f32],
    channels: usize,
    fade_in_frames: usize,
    fade_out_frames: usize,
) {
    if channels == 0 || interleaved.is_empty() {
        return;
    }
    let frame_count = interleaved.len() / channels;
    let fi = fade_in_frames.min(frame_count);
    let fo = fade_out_frames.min(frame_count);

    for f in 0..fi {
        let gain = if fi <= 1 {
            1.0_f32
        } else {
            f as f32 / (fi - 1) as f32
        };
        let base = f * channels;
        for c in 0..channels {
            if let Some(sample) = interleaved.get_mut(base + c) {
                *sample *= gain;
            }
        }
    }
    for f in 0..fo {
        let gain = if fo <= 1 {
            1.0_f32
        } else {
            (fo - 1 - f) as f32 / (fo - 1) as f32
        };
        let frame_idx = frame_count.saturating_sub(fo) + f;
        let base = frame_idx * channels;
        for c in 0..channels {
            if let Some(sample) = interleaved.get_mut(base + c) {
                *sample *= gain;
            }
        }
    }
}

#[cfg(test)]
mod tests;
