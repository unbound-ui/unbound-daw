use core::f32::consts::{FRAC_PI_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SR_HZ: u32 = 8_000;
const MAX_SR_HZ: u32 = 384_000;
const MIN_CH: u16 = 1;
const MAX_CH: u16 = 64;
const MIN_RATE: u32 = 100;
const MAX_RATE: u32 = 8_000;
const BASE_RATE: u32 = 1_000;
const BPS_SCALE: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingError {
    InvalidConfig(String),
    InvalidPlaybackRate(u32),
    InvalidLoopRegion(u64, u64, u64),
    TrackAlreadyRegistered(u32),
    TrackNotFound(u32),
    TrackLimitExceeded(usize),
    RequestNotFound(u64),
    RequestNotInFlight(u64),
    BufferOverflow(u32, usize, usize),
    ZeroLengthAudioFile(u32),
    SeekTargetOutOfRange(u64, u64),
    InvalidBlockConsumption(usize),
}

impl fmt::Display for StreamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(d) => write!(f, "流式预读配置非法：{}", d),
            Self::InvalidPlaybackRate(r) => write!(f, "无效倍速千分比 {}", r),
            Self::InvalidLoopRegion(s, e, t) => {
                write!(f, "循环区间 [{}, {}) 非法，总帧 {}", s, e, t)
            }
            Self::TrackAlreadyRegistered(id) => write!(f, "音轨 {} 已注册", id),
            Self::TrackNotFound(id) => write!(f, "未找到音轨 {}", id),
            Self::TrackLimitExceeded(m) => write!(f, "已达最大并发音轨上限 {}", m),
            Self::RequestNotFound(id) => write!(f, "未找到磁盘读取请求 {}", id),
            Self::RequestNotInFlight(id) => write!(f, "磁盘读取请求 {} 不处于在途状态", id),
            Self::BufferOverflow(id, req, free) => {
                write!(f, "音轨 {} 缓冲溢出：待写 {}，空闲 {}", id, req, free)
            }
            Self::ZeroLengthAudioFile(id) => write!(f, "音轨 {} 音频总帧数为零", id),
            Self::SeekTargetOutOfRange(t, m) => write!(f, "跳播目标帧 {} 超出上限 {}", t, m),
            Self::InvalidBlockConsumption(n) => write!(f, "音频回调消费帧数 {} 无效", n),
        }
    }
}

impl std::error::Error for StreamingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackPriorityClass {
    BackgroundAmbience,
    StemGroup,
    LeadBus,
    RecordArmed,
    SoloCritical,
}

impl TrackPriorityClass {
    pub fn base_weight(self) -> u64 {
        match self {
            Self::SoloCritical => 5_000,
            Self::RecordArmed => 4_000,
            Self::LeadBus => 3_000,
            Self::StemGroup => 2_000,
            Self::BackgroundAmbience => 1_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadRequestKind {
    SteadyPrefetch,
    LoopPrewarm,
    EmergencyRefill,
    SeekPrime,
}

impl ReadRequestKind {
    pub fn tier_weight(self) -> u64 {
        match self {
            Self::SeekPrime => 40_000,
            Self::EmergencyRefill => 30_000,
            Self::LoopPrewarm => 20_000,
            Self::SteadyPrefetch => 10_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadRequestState {
    Queued,
    InFlight,
    Completed,
    CancelledStaleEpoch,
    CancelledTrackRemoved,
    FailedIo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveShape {
    Linear,
    RaisedCosine,
    QuarterSine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarvationState {
    Healthy,
    LowWatermarkWarn,
    MicroFadeOut,
    StarvedMuted,
    RecoveryRebuffering,
    MicroFadeIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingBufferSlotRole {
    PrimaryStream,
    LoopHeadShadow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkBand {
    Critical,
    Low,
    Nominal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkPolicy {
    pub ring_capacity_frames: usize,
    pub steady_block_frames: usize,
    pub prime_block_frames: usize,
    pub critical_watermark_frames: usize,
    pub low_watermark_frames: usize,
    pub high_watermark_frames: usize,
    pub recovery_watermark_frames: usize,
    pub loop_prewarm_lead_frames: usize,
    pub loop_shadow_capacity_frames: usize,
    pub max_playback_rate_millis: u32,
}

impl WatermarkPolicy {
    pub fn validate(&self) -> Result<(), StreamingError> {
        let (cap, sb) = (self.ring_capacity_frames, self.steady_block_frames);
        if sb == 0 || cap < sb.saturating_mul(2) {
            return Err(cfg_err("环形缓冲容量必须至少为稳态块大小的两倍"));
        }
        if self.prime_block_frames == 0 || self.prime_block_frames > sb {
            return Err(cfg_err("跳播首块填充帧数非法"));
        }
        let (c, l, h) = (
            self.critical_watermark_frames,
            self.low_watermark_frames,
            self.high_watermark_frames,
        );
        if c == 0 || c >= l || l >= h || h > cap {
            return Err(cfg_err("预取水位阈值必须满足紧急 < 低 < 高 <= 容量"));
        }
        if self.recovery_watermark_frames == 0
            || self.recovery_watermark_frames > h
            || self.loop_shadow_capacity_frames == 0
            || self.loop_shadow_capacity_frames > cap
        {
            return Err(cfg_err("恢复水位或循环双缓冲容量非法"));
        }
        if !(MIN_RATE..=MAX_RATE).contains(&self.max_playback_rate_millis) {
            return Err(StreamingError::InvalidPlaybackRate(
                self.max_playback_rate_millis,
            ));
        }
        Ok(())
    }

    pub fn effective_watermarks(&self, rate_millis: u32) -> (usize, usize, usize) {
        let r = rate_millis.clamp(BASE_RATE, self.max_playback_rate_millis) as u128;
        let d = BASE_RATE as u128;
        let cap = self.ring_capacity_frames;
        let sc = |b: usize| -> usize {
            (((b as u128).saturating_mul(r).saturating_add(d - 1) / d) as usize).min(cap)
        };
        let high = sc(self.high_watermark_frames);
        let low = sc(self.low_watermark_frames).min(high.saturating_sub(1).max(1));
        let crit = sc(self.critical_watermark_frames).min(low.saturating_sub(1).max(1));
        (crit, low, high)
    }

    pub fn classify_band(&self, buffered: usize, rate: u32) -> WatermarkBand {
        let (crit, low, high) = self.effective_watermarks(rate);
        if buffered <= crit {
            WatermarkBand::Critical
        } else if buffered <= low {
            WatermarkBand::Low
        } else if buffered >= high {
            WatermarkBand::High
        } else {
            WatermarkBand::Nominal
        }
    }

    pub fn should_schedule_prefetch(&self, projected: usize, latched: bool, rate: u32) -> bool {
        let (_c, low, high) = self.effective_watermarks(rate);
        if latched {
            projected < high
        } else {
            projected <= low
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarvationGuardConfig {
    pub fade_out_frames: usize,
    pub fade_in_frames: usize,
    pub recovery_min_frames: usize,
    pub recovery_hold_blocks: u32,
    pub fade_curve: FadeCurveShape,
    pub allow_partial_fade_drain: bool,
}

impl StarvationGuardConfig {
    pub fn validate(&self, cap: usize) -> Result<(), StreamingError> {
        if self.fade_out_frames == 0
            || self.fade_in_frames == 0
            || self.recovery_min_frames == 0
            || self.recovery_min_frames > cap
        {
            return Err(cfg_err("饥饿保护淡出、淡入或恢复水位参数非法"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IoSchedulerConfig {
    pub sample_rate_hz: u32,
    pub max_tracks: usize,
    pub max_concurrent_reads: usize,
    pub max_frames_per_io_tick: usize,
    pub starvation_age_boost_per_tick: u32,
    pub max_age_boost: u32,
    pub seek_coalesce_window_ticks: u64,
    pub watermark: WatermarkPolicy,
    pub starvation_guard: StarvationGuardConfig,
}

impl IoSchedulerConfig {
    pub fn default_multitrack_studio() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_tracks: 128,
            max_concurrent_reads: 8,
            max_frames_per_io_tick: 65_536,
            starvation_age_boost_per_tick: 250,
            max_age_boost: 8_000,
            seek_coalesce_window_ticks: 2,
            watermark: WatermarkPolicy {
                ring_capacity_frames: 65_536,
                steady_block_frames: 8_192,
                prime_block_frames: 2_048,
                critical_watermark_frames: 4_096,
                low_watermark_frames: 16_384,
                high_watermark_frames: 49_152,
                recovery_watermark_frames: 12_288,
                loop_prewarm_lead_frames: 24_576,
                loop_shadow_capacity_frames: 16_384,
                max_playback_rate_millis: 2_000,
            },
            starvation_guard: StarvationGuardConfig {
                fade_out_frames: 128,
                fade_in_frames: 192,
                recovery_min_frames: 12_288,
                recovery_hold_blocks: 2,
                fade_curve: FadeCurveShape::RaisedCosine,
                allow_partial_fade_drain: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), StreamingError> {
        if !(MIN_SR_HZ..=MAX_SR_HZ).contains(&self.sample_rate_hz) {
            return Err(cfg_err("采样率超出允许范围"));
        }
        if self.max_tracks == 0 {
            return Err(StreamingError::TrackLimitExceeded(0));
        }
        if self.max_concurrent_reads == 0 || self.max_frames_per_io_tick == 0 {
            return Err(cfg_err("磁盘并发槽位与单周期帧预算必须大于零"));
        }
        self.watermark.validate()?;
        self.starvation_guard
            .validate(self.watermark.ring_capacity_frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub enabled: bool,
}

impl LoopRegion {
    pub fn new(start_frame: u64, end_frame: u64, enabled: bool) -> Self {
        Self {
            start_frame,
            end_frame,
            enabled,
        }
    }

    pub fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn validate(&self, total: u64) -> Result<(), StreamingError> {
        if self.end_frame <= self.start_frame || self.end_frame > total {
            return Err(StreamingError::InvalidLoopRegion(
                self.start_frame,
                self.end_frame,
                total,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct RingBufferState {
    pub capacity_frames: usize,
    read_index: usize,
    write_index: usize,
    pub buffered_frames: usize,
    pub in_flight_frames: usize,
    pub write_cursor_file_frame: u64,
    pub prefetch_latched: bool,
    samples: Vec<f32>,
}

impl RingBufferState {
    pub fn new(capacity_frames: usize, start_frame: u64) -> Self {
        Self {
            capacity_frames,
            read_index: 0,
            write_index: 0,
            buffered_frames: 0,
            in_flight_frames: 0,
            write_cursor_file_frame: start_frame,
            prefetch_latched: true,
            samples: vec![0.0_f32; capacity_frames],
        }
    }

    pub fn reset_to_frame(&mut self, target: u64) {
        self.read_index = 0;
        self.write_index = 0;
        self.buffered_frames = 0;
        self.in_flight_frames = 0;
        self.write_cursor_file_frame = target;
        self.prefetch_latched = true;
    }

    pub fn push_samples(&mut self, track_id: u32, input: &[f32]) -> Result<usize, StreamingError> {
        let free = self.capacity_frames.saturating_sub(self.buffered_frames);
        let n = input.len();
        if n > free {
            return Err(StreamingError::BufferOverflow(track_id, n, free));
        }
        for s in input {
            self.samples[self.write_index] = sanitize_sample(*s);
            self.write_index = (self.write_index + 1) % self.capacity_frames;
        }
        self.buffered_frames = self.buffered_frames.saturating_add(n);
        self.write_cursor_file_frame = self.write_cursor_file_frame.saturating_add(n as u64);
        Ok(n)
    }

    pub fn pop_samples_into(&mut self, max_frames: usize, dst: &mut Vec<f32>) -> usize {
        let n = max_frames.min(self.buffered_frames);
        dst.reserve(n);
        for _ in 0..n {
            dst.push(self.samples[self.read_index]);
            self.read_index = (self.read_index + 1) % self.capacity_frames;
        }
        self.buffered_frames = self.buffered_frames.saturating_sub(n);
        n
    }

    pub fn fill_ratio_bps(&self) -> u16 {
        if self.capacity_frames == 0 {
            return 0;
        }
        let num = (self.buffered_frames as u64).saturating_mul(BPS_SCALE);
        (num / (self.capacity_frames as u64)).min(BPS_SCALE) as u16
    }
}

#[derive(Debug, Clone)]
pub struct LoopShadowBuffer {
    pub loop_start_frame: u64,
    pub capacity_frames: usize,
    pub buffered_frames: usize,
    pub in_flight_frames: usize,
    pub warm_epoch: u64,
    pub swap_count: u64,
    pub miss_count: u64,
    samples: Vec<f32>,
}

impl LoopShadowBuffer {
    pub fn new(capacity_frames: usize) -> Self {
        Self {
            loop_start_frame: 0,
            capacity_frames,
            buffered_frames: 0,
            in_flight_frames: 0,
            warm_epoch: 0,
            swap_count: 0,
            miss_count: 0,
            samples: Vec::with_capacity(capacity_frames),
        }
    }

    fn clear_data(&mut self) {
        self.buffered_frames = 0;
        self.in_flight_frames = 0;
        self.samples.clear();
    }

    pub fn retarget_loop_start(&mut self, start: u64, epoch: u64) {
        if self.loop_start_frame != start || self.warm_epoch != epoch {
            self.loop_start_frame = start;
            self.warm_epoch = epoch;
            self.clear_data();
        }
    }

    pub fn push_prewarm_samples(
        &mut self,
        tid: u32,
        input: &[f32],
    ) -> Result<usize, StreamingError> {
        let free = self.capacity_frames.saturating_sub(self.buffered_frames);
        if input.len() > free {
            return Err(StreamingError::BufferOverflow(tid, input.len(), free));
        }
        self.samples
            .extend(input.iter().map(|s| sanitize_sample(*s)));
        self.buffered_frames = self.samples.len();
        Ok(input.len())
    }

    pub fn is_warm_for(&self, start: u64, min_frames: usize) -> bool {
        self.loop_start_frame == start && self.buffered_frames >= min_frames
    }

    pub fn swap_into_primary(
        &mut self,
        tid: u32,
        start: u64,
        primary: &mut RingBufferState,
    ) -> Result<bool, StreamingError> {
        primary.reset_to_frame(start);
        if self.loop_start_frame == start && self.buffered_frames > 0 {
            let n = self.buffered_frames.min(primary.capacity_frames);
            primary.push_samples(tid, &self.samples[..n])?;
            self.swap_count = self.swap_count.saturating_add(1);
            Ok(true)
        } else {
            self.miss_count = self.miss_count.saturating_add(1);
            Ok(false)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockConsumeReport {
    pub frames_requested: usize,
    pub frames_from_ring: usize,
    pub frames_muted: usize,
    pub wrapped_via_loop_shadow: bool,
    pub state_before: StarvationState,
    pub state_after: StarvationState,
    pub max_adjacent_delta: f32,
}

#[derive(Debug, Clone)]
pub struct StarvationGuardStateMachine {
    pub state: StarvationState,
    fade_cursor: usize,
    fade_anchor: f32,
    pub current_gain: f32,
    stable_blocks: u32,
    pub underrun_events: u64,
    last_out: f32,
    last_ring: f32,
}

impl StarvationGuardStateMachine {
    pub fn new() -> Self {
        Self {
            state: StarvationState::Healthy,
            fade_cursor: 0,
            fade_anchor: 1.0_f32,
            current_gain: 1.0_f32,
            stable_blocks: 0,
            underrun_events: 0,
            last_out: 0.0_f32,
            last_ring: 0.0_f32,
        }
    }

    pub fn reset_for_seek(&mut self) {
        self.fade_anchor = self.current_gain;
        self.fade_cursor = 0;
        self.stable_blocks = 0;
        self.state = if self.current_gain > 0.0_f32 {
            StarvationState::MicroFadeOut
        } else {
            StarvationState::StarvedMuted
        };
    }

    pub fn on_seek_primed(&mut self) {
        if matches!(
            self.state,
            StarvationState::MicroFadeOut | StarvationState::StarvedMuted
        ) {
            self.fade_anchor = 0.0_f32;
            self.current_gain = 0.0_f32;
            self.fade_cursor = 0;
            self.stable_blocks = 0;
            self.state = StarvationState::MicroFadeIn;
        }
    }

    pub fn evaluate_curve(curve: FadeCurveShape, step: usize, total: usize, up: bool) -> f32 {
        if total == 0 {
            return if up { 1.0_f32 } else { 0.0_f32 };
        }
        let t = (step.min(total) as f32) / (total as f32);
        let norm = match curve {
            FadeCurveShape::Linear => t,
            FadeCurveShape::RaisedCosine => 0.5_f32 * (1.0_f32 - (PI * t).cos()),
            FadeCurveShape::QuarterSine => (FRAC_PI_2 * t).sin(),
        };
        (if up { norm } else { 1.0_f32 - norm }).clamp(0.0_f32, 1.0_f32)
    }

    pub fn process_audio_block(
        &mut self,
        cfg: &StarvationGuardConfig,
        ring: &[f32],
        req_frames: usize,
        buf_after: usize,
        band: WatermarkBand,
        wrapped: bool,
        out: &mut Vec<f32>,
    ) -> BlockConsumeReport {
        let before = self.state;
        let ring_n = ring.len().min(req_frames);
        let starving = ring_n < req_frames;
        match self.state {
            StarvationState::Healthy | StarvationState::LowWatermarkWarn => {
                if starving {
                    self.enter_fade(false);
                } else {
                    self.state = healthy_for_band(band);
                }
            }
            StarvationState::MicroFadeOut => {}
            StarvationState::StarvedMuted | StarvationState::RecoveryRebuffering => {
                if starving || buf_after < cfg.recovery_min_frames {
                    self.stable_blocks = 0;
                    self.state = StarvationState::StarvedMuted;
                } else {
                    self.stable_blocks = self.stable_blocks.saturating_add(1);
                    if self.stable_blocks >= cfg.recovery_hold_blocks {
                        self.enter_fade(true);
                    } else {
                        self.state = StarvationState::RecoveryRebuffering;
                    }
                }
            }
            StarvationState::MicroFadeIn if starving => self.enter_fade(false),
            StarvationState::MicroFadeIn => {}
        }

        out.clear();
        out.reserve(req_frames);
        let (mut muted, mut max_d) = (0_usize, 0.0_f32);
        for i in 0..req_frames {
            let raw = if i < ring_n {
                let s = sanitize_sample(ring[i]);
                self.last_ring = s;
                s
            } else if cfg.allow_partial_fade_drain && self.state == StarvationState::MicroFadeOut {
                self.last_ring
            } else {
                0.0_f32
            };
            let y = match self.state {
                StarvationState::Healthy | StarvationState::LowWatermarkWarn => {
                    self.current_gain = 1.0_f32;
                    raw
                }
                StarvationState::MicroFadeOut => {
                    self.fade_cursor = self.fade_cursor.saturating_add(1);
                    let c = Self::evaluate_curve(
                        cfg.fade_curve,
                        self.fade_cursor,
                        cfg.fade_out_frames,
                        false,
                    );
                    self.current_gain = (self.fade_anchor * c).clamp(0.0_f32, 1.0_f32);
                    if self.fade_cursor >= cfg.fade_out_frames {
                        self.current_gain = 0.0_f32;
                        self.state = StarvationState::StarvedMuted;
                    }
                    raw * self.current_gain
                }
                StarvationState::StarvedMuted | StarvationState::RecoveryRebuffering => {
                    self.current_gain = 0.0_f32;
                    muted = muted.saturating_add(1);
                    0.0_f32
                }
                StarvationState::MicroFadeIn => {
                    self.fade_cursor = self.fade_cursor.saturating_add(1);
                    let c = Self::evaluate_curve(
                        cfg.fade_curve,
                        self.fade_cursor,
                        cfg.fade_in_frames,
                        true,
                    );
                    let g = self.fade_anchor + (1.0_f32 - self.fade_anchor) * c;
                    self.current_gain = g.clamp(0.0_f32, 1.0_f32);
                    if self.fade_cursor >= cfg.fade_in_frames {
                        self.current_gain = 1.0_f32;
                        self.state = healthy_for_band(band);
                    }
                    raw * self.current_gain
                }
            };
            max_d = max_d.max((y - self.last_out).abs());
            self.last_out = y;
            out.push(y);
        }

        BlockConsumeReport {
            frames_requested: req_frames,
            frames_from_ring: ring_n,
            frames_muted: muted,
            wrapped_via_loop_shadow: wrapped,
            state_before: before,
            state_after: self.state,
            max_adjacent_delta: max_d,
        }
    }

    fn enter_fade(&mut self, up: bool) {
        self.fade_anchor = self.current_gain;
        self.fade_cursor = 0;
        if up {
            self.state = StarvationState::MicroFadeIn;
        } else {
            self.underrun_events = self.underrun_events.saturating_add(1);
            self.stable_blocks = 0;
            self.state = StarvationState::MicroFadeOut;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskReadRequest {
    pub request_id: u64,
    pub track_id: u32,
    pub seek_epoch: u64,
    pub kind: ReadRequestKind,
    pub slot_role: RingBufferSlotRole,
    pub file_start_frame: u64,
    pub frame_count: usize,
    pub enqueued_tick: u64,
    pub priority_score: u64,
    pub state: ReadRequestState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackStreamSpec {
    pub track_id: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub priority_class: TrackPriorityClass,
    pub playback_rate_millis: u32,
    pub muted_by_mixer: bool,
}

impl TrackStreamSpec {
    pub fn new(track_id: u32, ch: u16, total: u64, prio: TrackPriorityClass) -> Self {
        Self {
            track_id,
            channels: ch,
            total_frames: total,
            priority_class: prio,
            playback_rate_millis: BASE_RATE,
            muted_by_mixer: false,
        }
    }

    pub fn validate(&self, max_rate: u32) -> Result<(), StreamingError> {
        if !(MIN_CH..=MAX_CH).contains(&self.channels) {
            return Err(cfg_err("声道数量超出允许范围"));
        }
        if self.total_frames == 0 {
            return Err(StreamingError::ZeroLengthAudioFile(self.track_id));
        }
        if !(MIN_RATE..=max_rate).contains(&self.playback_rate_millis) {
            return Err(StreamingError::InvalidPlaybackRate(
                self.playback_rate_millis,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct TrackStreamContext {
    spec: TrackStreamSpec,
    primary_ring: RingBufferState,
    loop_shadow: LoopShadowBuffer,
    guard: StarvationGuardStateMachine,
    loop_region: Option<LoopRegion>,
    playhead_frame: u64,
    active_seek_epoch: u64,
    primed_for_current_epoch: bool,
    pending_request_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeekCancellationReport {
    pub new_epoch: u64,
    pub target_frame: u64,
    pub cancelled_queued_count: usize,
    pub cancelled_in_flight_count: usize,
    pub prime_requests_enqueued: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoTickDispatchReport {
    pub tick: u64,
    pub dispatched_request_ids: Vec<u64>,
    pub dispatched_frames: usize,
    pub remaining_queued_count: usize,
    pub in_flight_count: usize,
    pub budget_exhausted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadCompletionOutcome {
    pub request_id: u64,
    pub track_id: u32,
    pub applied_frames: usize,
    pub discarded_stale_epoch: bool,
    pub priming_completed: bool,
    pub target_role: RingBufferSlotRole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackTelemetrySnapshot {
    pub track_id: u32,
    pub playhead_frame: u64,
    pub primary_buffered_frames: usize,
    pub watermark_band: WatermarkBand,
    pub starvation_state: StarvationState,
    pub primed_for_current_epoch: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineTelemetrySnapshot {
    pub current_tick: u64,
    pub global_seek_epoch: u64,
    pub total_completed_reads: u64,
    pub total_cancelled_stale_reads: u64,
    pub total_failed_reads: u64,
    pub total_loop_shadow_swaps: u64,
    pub total_loop_shadow_misses: u64,
    pub total_underrun_events: u64,
    pub tracks: BTreeMap<u32, TrackTelemetrySnapshot>,
}

#[derive(Debug, Clone)]
pub struct AudioDiskStreamingEngine {
    config: IoSchedulerConfig,
    tracks: BTreeMap<u32, TrackStreamContext>,
    queued: BTreeMap<u64, DiskReadRequest>,
    in_flight: BTreeMap<u64, DiskReadRequest>,
    states: BTreeMap<u64, ReadRequestState>,
    tick: u64,
    epoch: u64,
    next_id: u64,
    last_seek_tick: u64,
    completed: u64,
    cancelled_stale: u64,
    failed: u64,
}

impl AudioDiskStreamingEngine {
    pub fn new(config: IoSchedulerConfig) -> Result<Self, StreamingError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            queued: BTreeMap::new(),
            in_flight: BTreeMap::new(),
            states: BTreeMap::new(),
            tick: 0,
            epoch: 1,
            next_id: 1,
            last_seek_tick: 0,
            completed: 0,
            cancelled_stale: 0,
            failed: 0,
        })
    }

    pub fn config(&self) -> &IoSchedulerConfig {
        &self.config
    }

    pub fn is_within_seek_coalesce_window(&self) -> bool {
        self.last_seek_tick > 0
            && self.tick.saturating_sub(self.last_seek_tick)
                <= self.config.seek_coalesce_window_ticks
    }

    pub fn register_track(&mut self, spec: TrackStreamSpec) -> Result<(), StreamingError> {
        spec.validate(self.config.watermark.max_playback_rate_millis)?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(StreamingError::TrackAlreadyRegistered(spec.track_id));
        }
        if self.tracks.len() >= self.config.max_tracks {
            return Err(StreamingError::TrackLimitExceeded(self.config.max_tracks));
        }
        let wm = &self.config.watermark;
        self.tracks.insert(
            spec.track_id,
            TrackStreamContext {
                spec,
                primary_ring: RingBufferState::new(wm.ring_capacity_frames, 0),
                loop_shadow: LoopShadowBuffer::new(wm.loop_shadow_capacity_frames),
                guard: StarvationGuardStateMachine::new(),
                loop_region: None,
                playhead_frame: 0,
                active_seek_epoch: self.epoch,
                primed_for_current_epoch: false,
                pending_request_ids: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn unregister_track(&mut self, tid: u32) -> Result<usize, StreamingError> {
        let rem = self
            .tracks
            .remove(&tid)
            .ok_or(StreamingError::TrackNotFound(tid))?;
        let st = ReadRequestState::CancelledTrackRemoved;
        let (cq, cif) = self.cancel_ids(&rem.pending_request_ids, st, false);
        Ok(cq.saturating_add(cif))
    }

    fn track_mut(&mut self, tid: u32) -> Result<&mut TrackStreamContext, StreamingError> {
        self.tracks
            .get_mut(&tid)
            .ok_or(StreamingError::TrackNotFound(tid))
    }

    pub fn set_track_priority(
        &mut self,
        tid: u32,
        p: TrackPriorityClass,
    ) -> Result<(), StreamingError> {
        self.track_mut(tid)?.spec.priority_class = p;
        Ok(())
    }

    pub fn set_track_playback_rate(&mut self, tid: u32, rate: u32) -> Result<(), StreamingError> {
        if !(MIN_RATE..=self.config.watermark.max_playback_rate_millis).contains(&rate) {
            return Err(StreamingError::InvalidPlaybackRate(rate));
        }
        self.track_mut(tid)?.spec.playback_rate_millis = rate;
        Ok(())
    }

    pub fn set_track_mixer_mute(&mut self, tid: u32, muted: bool) -> Result<(), StreamingError> {
        self.track_mut(tid)?.spec.muted_by_mixer = muted;
        Ok(())
    }

    pub fn configure_loop_region(
        &mut self,
        tid: u32,
        region: Option<LoopRegion>,
    ) -> Result<(), StreamingError> {
        let ctx = self.track_mut(tid)?;
        if let Some(l) = region {
            l.validate(ctx.spec.total_frames)?;
            ctx.loop_region = Some(l);
            if l.enabled {
                ctx.loop_shadow
                    .retarget_loop_start(l.start_frame, ctx.active_seek_epoch);
                return Ok(());
            }
        } else {
            ctx.loop_region = None;
        }
        ctx.loop_shadow.clear_data();
        Ok(())
    }

    pub fn seek_all_tracks(
        &mut self,
        target: u64,
    ) -> Result<SeekCancellationReport, StreamingError> {
        let ids: Vec<u32> = self.tracks.keys().copied().collect();
        self.seek_subset(&ids, target)
    }

    pub fn seek_track(
        &mut self,
        tid: u32,
        target: u64,
    ) -> Result<SeekCancellationReport, StreamingError> {
        if !self.tracks.contains_key(&tid) {
            return Err(StreamingError::TrackNotFound(tid));
        }
        self.seek_subset(&[tid], target)
    }

    fn seek_subset(
        &mut self,
        ids: &[u32],
        target: u64,
    ) -> Result<SeekCancellationReport, StreamingError> {
        for id in ids {
            let Some(ctx) = self.tracks.get(id) else {
                return Err(StreamingError::TrackNotFound(*id));
            };
            if target >= ctx.spec.total_frames {
                return Err(StreamingError::SeekTargetOutOfRange(
                    target,
                    ctx.spec.total_frames.saturating_sub(1),
                ));
            }
        }
        self.epoch = self.epoch.saturating_add(1);
        self.last_seek_tick = self.tick;
        let ep = self.epoch;
        let (mut cq_all, mut cif_all, mut pr_all) = (0_usize, 0_usize, 0_usize);
        for id in ids {
            let pending = self
                .tracks
                .get(id)
                .ok_or(StreamingError::TrackNotFound(*id))?
                .pending_request_ids
                .clone();
            let (cq, cif) = self.cancel_ids(&pending, ReadRequestState::CancelledStaleEpoch, true);
            let prime_blk = self.config.watermark.prime_block_frames;
            let prime_len = {
                let ctx = self.track_mut(*id)?;
                ctx.pending_request_ids.clear();
                ctx.playhead_frame = target;
                ctx.active_seek_epoch = ep;
                ctx.primed_for_current_epoch = false;
                ctx.primary_ring.reset_to_frame(target);
                ctx.guard.reset_for_seek();
                if let Some(l) = ctx.loop_region
                    && l.enabled
                {
                    ctx.loop_shadow.retarget_loop_start(l.start_frame, ep);
                }
                let bound = match ctx.loop_region {
                    Some(l) if l.enabled && target < l.end_frame => l.end_frame - target,
                    _ => ctx.spec.total_frames.saturating_sub(target),
                } as usize;
                prime_blk.min(bound).min(ctx.primary_ring.capacity_frames)
            };
            if prime_len > 0 {
                self.enqueue(
                    *id,
                    ep,
                    ReadRequestKind::SeekPrime,
                    RingBufferSlotRole::PrimaryStream,
                    target,
                    prime_len,
                );
                pr_all = pr_all.saturating_add(1);
            }
            cq_all = cq_all.saturating_add(cq);
            cif_all = cif_all.saturating_add(cif);
        }
        Ok(SeekCancellationReport {
            new_epoch: ep,
            target_frame: target,
            cancelled_queued_count: cq_all,
            cancelled_in_flight_count: cif_all,
            prime_requests_enqueued: pr_all,
        })
    }

    fn cancel_ids(
        &mut self,
        ids: &BTreeSet<u64>,
        state: ReadRequestState,
        count_stale: bool,
    ) -> (usize, usize) {
        let (mut cq, mut cif) = (0_usize, 0_usize);
        for id in ids {
            let hit = if self.queued.remove(id).is_some() {
                cq = cq.saturating_add(1);
                true
            } else if let Some(req) = self.in_flight.get_mut(id) {
                req.state = state;
                cif = cif.saturating_add(1);
                true
            } else {
                false
            };
            if hit {
                self.states.insert(*id, state);
                if count_stale {
                    self.cancelled_stale = self.cancelled_stale.saturating_add(1);
                }
            }
        }
        (cq, cif)
    }

    fn enqueue(
        &mut self,
        tid: u32,
        ep: u64,
        kind: ReadRequestKind,
        role: RingBufferSlotRole,
        start: u64,
        count: usize,
    ) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let mut req = DiskReadRequest {
            request_id: id,
            track_id: tid,
            seek_epoch: ep,
            kind,
            slot_role: role,
            file_start_frame: start,
            frame_count: count,
            enqueued_tick: self.tick,
            priority_score: 0,
            state: ReadRequestState::Queued,
        };
        if let Some(ctx) = self.tracks.get_mut(&tid) {
            adjust_in_flight(ctx, role, count, true);
            ctx.pending_request_ids.insert(id);
            req.priority_score = compute_score(&self.config, self.tick, &req, ctx);
        }
        self.queued.insert(id, req);
        self.states.insert(id, ReadRequestState::Queued);
        id
    }

    pub fn plan_prefetch_requests(&mut self) -> Vec<u64> {
        let ids: Vec<u32> = self.tracks.keys().copied().collect();
        let mut out = Vec::new();
        for id in ids {
            if let Some((ep, kind, s, n)) = self.plan_primary(id) {
                out.push(self.enqueue(id, ep, kind, RingBufferSlotRole::PrimaryStream, s, n));
            }
            if let Some((ep, s, n)) = self.plan_loop(id) {
                out.push(self.enqueue(
                    id,
                    ep,
                    ReadRequestKind::LoopPrewarm,
                    RingBufferSlotRole::LoopHeadShadow,
                    s,
                    n,
                ));
            }
        }
        out
    }

    fn plan_primary(&mut self, tid: u32) -> Option<(u64, ReadRequestKind, u64, usize)> {
        let wm = self.config.watermark;
        let ctx = self.tracks.get_mut(&tid)?;
        let rate = ctx.spec.playback_rate_millis;
        let r = &mut ctx.primary_ring;
        let proj = r.buffered_frames.saturating_add(r.in_flight_frames);
        let (_c, low, high) = wm.effective_watermarks(rate);
        if proj <= low {
            r.prefetch_latched = true;
        } else if proj >= high {
            r.prefetch_latched = false;
        }
        if !wm.should_schedule_prefetch(proj, r.prefetch_latched, rate) {
            return None;
        }
        let start = r
            .write_cursor_file_frame
            .saturating_add(r.in_flight_frames as u64);
        let end = match ctx.loop_region {
            Some(l) if l.enabled && start < l.end_frame => l.end_frame,
            _ => ctx.spec.total_frames,
        };
        if start >= end {
            return None;
        }
        let unprimed = !ctx.primed_for_current_epoch && proj == 0;
        let blk = if unprimed {
            wm.prime_block_frames
        } else {
            wm.steady_block_frames
        };
        let n = blk
            .min((end - start) as usize)
            .min(r.capacity_frames.saturating_sub(proj));
        if n == 0 {
            return None;
        }
        let kind = if unprimed {
            ReadRequestKind::SeekPrime
        } else if wm.classify_band(r.buffered_frames, rate) == WatermarkBand::Critical {
            ReadRequestKind::EmergencyRefill
        } else {
            ReadRequestKind::SteadyPrefetch
        };
        Some((ctx.active_seek_epoch, kind, start, n))
    }

    fn plan_loop(&self, tid: u32) -> Option<(u64, u64, usize)> {
        let ctx = self.tracks.get(&tid)?;
        let l = ctx.loop_region?;
        if !l.enabled
            || l.end_frame.saturating_sub(ctx.playhead_frame)
                > self.config.watermark.loop_prewarm_lead_frames as u64
        {
            return None;
        }
        let sh = &ctx.loop_shadow;
        let target = sh.capacity_frames.min(l.length_frames() as usize);
        let proj = sh.buffered_frames.saturating_add(sh.in_flight_frames);
        let n = target
            .saturating_sub(proj)
            .min(self.config.watermark.steady_block_frames);
        (n > 0).then_some((
            ctx.active_seek_epoch,
            sh.loop_start_frame.saturating_add(proj as u64),
            n,
        ))
    }

    pub fn dispatch_io_tick(&mut self) -> IoTickDispatchReport {
        self.tick = self.tick.saturating_add(1);
        let _ = self.plan_prefetch_requests();
        let mut scored: Vec<(u64, u64, u64)> = Vec::with_capacity(self.queued.len());
        for (&id, req) in &mut self.queued {
            req.priority_score = self
                .tracks
                .get(&req.track_id)
                .map_or(0, |ctx| compute_score(&self.config, self.tick, req, ctx));
            scored.push((req.priority_score, req.enqueued_tick, id));
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let (mut ids, mut frames, mut exhausted) = (Vec::new(), 0_usize, false);
        for (_, _, id) in scored {
            if self.in_flight.len() >= self.config.max_concurrent_reads {
                exhausted = true;
                break;
            }
            let Some(n) = self.queued.get(&id).map(|r| r.frame_count) else {
                continue;
            };
            if frames > 0 && frames.saturating_add(n) > self.config.max_frames_per_io_tick {
                exhausted = true;
                continue;
            }
            if let Some(mut req) = self.queued.remove(&id) {
                req.state = ReadRequestState::InFlight;
                frames = frames.saturating_add(req.frame_count);
                self.in_flight.insert(id, req);
                self.states.insert(id, ReadRequestState::InFlight);
                ids.push(id);
            }
        }
        IoTickDispatchReport {
            tick: self.tick,
            dispatched_request_ids: ids,
            dispatched_frames: frames,
            remaining_queued_count: self.queued.len(),
            in_flight_count: self.in_flight.len(),
            budget_exhausted: exhausted,
        }
    }

    fn take_in_flight(&mut self, id: u64) -> Result<DiskReadRequest, StreamingError> {
        match self.in_flight.remove(&id) {
            Some(r) => Ok(r),
            None if self.states.contains_key(&id) => Err(StreamingError::RequestNotInFlight(id)),
            None => Err(StreamingError::RequestNotFound(id)),
        }
    }

    pub fn complete_read_request(
        &mut self,
        id: u64,
        samples: &[f32],
    ) -> Result<ReadCompletionOutcome, StreamingError> {
        let req = self.take_in_flight(id)?;
        let mk = |applied: usize, stale: bool, primed: bool| ReadCompletionOutcome {
            request_id: id,
            track_id: req.track_id,
            applied_frames: applied,
            discarded_stale_epoch: stale,
            priming_completed: primed,
            target_role: req.slot_role,
        };
        if matches!(
            req.state,
            ReadRequestState::CancelledStaleEpoch | ReadRequestState::CancelledTrackRemoved
        ) {
            return Ok(mk(0, true, false));
        }
        let Some(ctx) = self.tracks.get_mut(&req.track_id) else {
            self.states
                .insert(id, ReadRequestState::CancelledTrackRemoved);
            return Ok(mk(0, true, false));
        };
        ctx.pending_request_ids.remove(&id);
        if req.seek_epoch != ctx.active_seek_epoch {
            self.states
                .insert(id, ReadRequestState::CancelledStaleEpoch);
            self.cancelled_stale = self.cancelled_stale.saturating_add(1);
            return Ok(mk(0, true, false));
        }
        adjust_in_flight(ctx, req.slot_role, req.frame_count, false);
        let slice = &samples[..samples.len().min(req.frame_count)];
        let applied = match req.slot_role {
            RingBufferSlotRole::PrimaryStream => {
                ctx.primary_ring.push_samples(req.track_id, slice)?
            }
            RingBufferSlotRole::LoopHeadShadow => {
                ctx.loop_shadow.push_prewarm_samples(req.track_id, slice)?
            }
        };
        let primed = req.kind == ReadRequestKind::SeekPrime && applied > 0;
        if primed {
            ctx.primed_for_current_epoch = true;
            ctx.guard.on_seek_primed();
        }
        self.completed = self.completed.saturating_add(1);
        self.states.insert(id, ReadRequestState::Completed);
        Ok(mk(applied, false, primed))
    }

    pub fn fail_read_request(&mut self, id: u64) -> Result<(), StreamingError> {
        let req = self.take_in_flight(id)?;
        if let Some(ctx) = self.tracks.get_mut(&req.track_id) {
            ctx.pending_request_ids.remove(&id);
            if req.seek_epoch == ctx.active_seek_epoch {
                adjust_in_flight(ctx, req.slot_role, req.frame_count, false);
            }
        }
        self.failed = self.failed.saturating_add(1);
        self.states.insert(id, ReadRequestState::FailedIo);
        Ok(())
    }

    pub fn consume_audio_block(
        &mut self,
        tid: u32,
        req_frames: usize,
        out: &mut Vec<f32>,
    ) -> Result<BlockConsumeReport, StreamingError> {
        if req_frames == 0 {
            return Err(StreamingError::InvalidBlockConsumption(0));
        }
        let wm = self.config.watermark;
        let sg = self.config.starvation_guard;
        let ctx = self.track_mut(tid)?;
        let mut scratch = Vec::with_capacity(req_frames);
        let mut wrapped = false;
        if let Some(l) = ctx.loop_region
            && l.enabled
            && ctx.playhead_frame < l.end_frame
        {
            let to_end = (l.end_frame - ctx.playhead_frame) as usize;
            let n1 = ctx
                .primary_ring
                .pop_samples_into(to_end.min(req_frames), &mut scratch);
            ctx.playhead_frame = ctx.playhead_frame.saturating_add(n1 as u64);
            if ctx.playhead_frame == l.end_frame {
                wrapped =
                    ctx.loop_shadow
                        .swap_into_primary(tid, l.start_frame, &mut ctx.primary_ring)?;
                ctx.playhead_frame = l.start_frame;
                let rem = req_frames.saturating_sub(n1);
                if rem > 0 {
                    let n2 = ctx.primary_ring.pop_samples_into(rem, &mut scratch);
                    ctx.playhead_frame = ctx.playhead_frame.saturating_add(n2 as u64);
                }
            }
        } else {
            let n = ctx.primary_ring.pop_samples_into(req_frames, &mut scratch);
            ctx.playhead_frame = ctx
                .playhead_frame
                .saturating_add(n as u64)
                .min(ctx.spec.total_frames);
        }
        let buf = ctx.primary_ring.buffered_frames;
        let band = wm.classify_band(buf, ctx.spec.playback_rate_millis);
        Ok(ctx
            .guard
            .process_audio_block(&sg, &scratch, req_frames, buf, band, wrapped, out))
    }

    pub fn request_state(&self, id: u64) -> Option<ReadRequestState> {
        self.states.get(&id).copied()
    }

    pub fn inspect_queued_request(&self, id: u64) -> Option<&DiskReadRequest> {
        self.queued.get(&id)
    }

    pub fn inspect_in_flight_request(&self, id: u64) -> Option<&DiskReadRequest> {
        self.in_flight.get(&id)
    }

    pub fn is_loop_shadow_warm(&self, tid: u32, min_frames: usize) -> Option<bool> {
        let ctx = self.tracks.get(&tid)?;
        let l = ctx.loop_region?;
        Some(l.enabled && ctx.loop_shadow.is_warm_for(l.start_frame, min_frames))
    }

    pub fn telemetry_snapshot(&self) -> EngineTelemetrySnapshot {
        let mut tracks_map = BTreeMap::new();
        let (mut swaps, mut misses, mut xruns) = (0_u64, 0_u64, 0_u64);
        for (&id, ctx) in &self.tracks {
            let buf = ctx.primary_ring.buffered_frames;
            swaps = swaps.saturating_add(ctx.loop_shadow.swap_count);
            misses = misses.saturating_add(ctx.loop_shadow.miss_count);
            xruns = xruns.saturating_add(ctx.guard.underrun_events);
            let wm = self.config.watermark;
            tracks_map.insert(
                id,
                TrackTelemetrySnapshot {
                    track_id: id,
                    playhead_frame: ctx.playhead_frame,
                    primary_buffered_frames: buf,
                    watermark_band: wm.classify_band(buf, ctx.spec.playback_rate_millis),
                    starvation_state: ctx.guard.state,
                    primed_for_current_epoch: ctx.primed_for_current_epoch,
                },
            );
        }
        EngineTelemetrySnapshot {
            current_tick: self.tick,
            global_seek_epoch: self.epoch,
            total_completed_reads: self.completed,
            total_cancelled_stale_reads: self.cancelled_stale,
            total_failed_reads: self.failed,
            total_loop_shadow_swaps: swaps,
            total_loop_shadow_misses: misses,
            total_underrun_events: xruns,
            tracks: tracks_map,
        }
    }
}

fn adjust_in_flight(ctx: &mut TrackStreamContext, role: RingBufferSlotRole, n: usize, add: bool) {
    let slot = match role {
        RingBufferSlotRole::PrimaryStream => &mut ctx.primary_ring.in_flight_frames,
        RingBufferSlotRole::LoopHeadShadow => &mut ctx.loop_shadow.in_flight_frames,
    };
    *slot = if add {
        slot.saturating_add(n)
    } else {
        slot.saturating_sub(n)
    };
}

fn cfg_err(msg: &str) -> StreamingError {
    StreamingError::InvalidConfig(String::from(msg))
}

fn compute_score(
    cfg: &IoSchedulerConfig,
    tick: u64,
    req: &DiskReadRequest,
    ctx: &TrackStreamContext,
) -> u64 {
    let base = ctx.spec.priority_class.base_weight();
    let tw = if ctx.spec.muted_by_mixer {
        base / 4
    } else {
        base
    };
    let urgency = match cfg.watermark.classify_band(
        ctx.primary_ring.buffered_frames,
        ctx.spec.playback_rate_millis,
    ) {
        WatermarkBand::Critical => 6_000,
        WatermarkBand::Low => 2_500,
        WatermarkBand::Nominal => 500,
        WatermarkBand::High => 0,
    };
    let speed = ctx.spec.playback_rate_millis.saturating_sub(BASE_RATE) as u64 * 2;
    let age = tick
        .saturating_sub(req.enqueued_tick)
        .saturating_mul(cfg.starvation_age_boost_per_tick as u64)
        .min(cfg.max_age_boost as u64);
    req.kind.tier_weight() + tw + urgency + speed + age
}

fn healthy_for_band(band: WatermarkBand) -> StarvationState {
    if band <= WatermarkBand::Low {
        StarvationState::LowWatermarkWarn
    } else {
        StarvationState::Healthy
    }
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-4.0_f32, 4.0_f32)
    } else {
        0.0_f32
    }
}

#[cfg(test)]
mod tests;
