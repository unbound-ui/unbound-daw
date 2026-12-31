use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MAX_PLUGINS_PER_TRACK: usize = 64;
const MAX_TAIL_MS: u64 = 120_000;
const MIN_BLOCK_SIZE: usize = 16;
const MAX_BLOCK_SIZE: usize = 16_384;
const MIN_THRESHOLD_DB: f64 = -144.0;
const MAX_THRESHOLD_DB: f64 = -6.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreezeScope {
    InstrumentOnly,
    UpToInsertSlot(usize),
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreezeSampleFormat {
    Int24,
    Float32,
    Float64,
}

impl FreezeSampleFormat {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Int24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TailStopMode {
    ClipBoundary,
    FixedDurationMs(u64),
    ThresholdHold,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BounceMode {
    OfflineFastest,
    OfflineChunked,
    RealtimeLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackFreezeStatus {
    Unfrozen,
    FrozenValid,
    FrozenStale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InvalidationReason {
    SpecFingerprintChanged,
    SampleRateChanged,
    ChannelsChanged,
    ScopeChanged,
    PluginChainChanged,
    TailModeChanged,
    BounceModeChanged,
    RegionRangeChanged,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackFreezeError {
    EmptyTrackId,
    InvalidSampleRate {
        rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
        min_channels: u16,
        max_channels: u16,
    },
    InvalidFrameRange {
        start_frame: u64,
        end_frame: u64,
    },
    InvalidBlockSize {
        block_size: usize,
        min_size: usize,
        max_size: usize,
    },
    TooManyPlugins {
        count: usize,
        limit: usize,
    },
    InsertSlotOutOfRange {
        slot_index: usize,
        plugin_count: usize,
    },
    EmptyPluginId {
        plugin_index: usize,
    },
    PluginTailExceedsMax {
        plugin_index: usize,
        tail_ms: u64,
        max_ms: u64,
    },
    InvalidThresholdDb {
        threshold_db: f64,
        min_db: f64,
        max_db: f64,
    },
    FixedTailExceedsMax {
        tail_ms: u64,
        max_ms: u64,
    },
    HoldWindowZero,
    TailBudgetOverflow,
    MemoryBudgetExceeded {
        estimated_bytes: u64,
        limit_bytes: u64,
    },
    TotalFramesExceeded {
        total_frames: u64,
        limit_frames: u64,
    },
    NonFiniteSample,
    NegativeSilenceThreshold,
    InvalidBatchTrackCount,
    FingerprintMismatch,
}

impl fmt::Display for TrackFreezeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "音轨标识不能为空"),
            Self::InvalidSampleRate {
                rate_hz,
                min_hz,
                max_hz,
            } => write!(f, "采样率 {rate_hz} Hz 超出允许范围 {min_hz}..={max_hz} Hz"),
            Self::InvalidChannelCount {
                channels,
                min_channels,
                max_channels,
            } => write!(
                f,
                "声道数 {channels} 超出允许范围 {min_channels}..={max_channels}"
            ),
            Self::InvalidFrameRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "无效帧范围：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::InvalidBlockSize {
                block_size,
                min_size,
                max_size,
            } => write!(
                f,
                "处理块大小 {block_size} 超出允许范围 {min_size}..={max_size}"
            ),
            Self::TooManyPlugins { count, limit } => {
                write!(f, "插件数量 {count} 超过单轨上限 {limit}")
            }
            Self::InsertSlotOutOfRange {
                slot_index,
                plugin_count,
            } => write!(f, "冻结插槽索引 {slot_index} 超出插件总数 {plugin_count}"),
            Self::EmptyPluginId { plugin_index } => {
                write!(f, "第 {plugin_index} 个插件标识不能为空")
            }
            Self::PluginTailExceedsMax {
                plugin_index,
                tail_ms,
                max_ms,
            } => write!(
                f,
                "第 {plugin_index} 个插件尾音时长 {tail_ms} ms 超过上限 {max_ms} ms"
            ),
            Self::InvalidThresholdDb {
                threshold_db,
                min_db,
                max_db,
            } => write!(
                f,
                "静音检测阈值 {threshold_db:.2} dBFS 超出范围 {min_db:.2}..={max_db:.2}"
            ),
            Self::FixedTailExceedsMax { tail_ms, max_ms } => {
                write!(f, "固定尾音时长 {tail_ms} ms 超过上限 {max_ms} ms")
            }
            Self::HoldWindowZero => write!(f, "静音保持窗口时长必须大于 0 ms"),
            Self::TailBudgetOverflow => write!(f, "尾音帧数或字节预算计算发生算术溢出"),
            Self::MemoryBudgetExceeded {
                estimated_bytes,
                limit_bytes,
            } => write!(
                f,
                "预估冻结缓存 {estimated_bytes} 字节超过预算上限 {limit_bytes} 字节"
            ),
            Self::TotalFramesExceeded {
                total_frames,
                limit_frames,
            } => write!(
                f,
                "预估总渲染帧数 {total_frames} 超过预算上限 {limit_frames} 帧"
            ),
            Self::NonFiniteSample => write!(f, "尾音包络检测遇到非有限采样值"),
            Self::NegativeSilenceThreshold => write!(f, "线性静音阈值不能为负数或非有限值"),
            Self::InvalidBatchTrackCount => write!(f, "批量并轨轨道列表不能为空"),
            Self::FingerprintMismatch => write!(f, "冻结缓存指纹与当前规范不匹配"),
        }
    }
}

impl Error for TrackFreezeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginTailSpec {
    pub plugin_id: String,
    pub latency_frames: u64,
    pub reported_tail_ms: u64,
    pub stateful_modulation: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreezeTrackSpec {
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub block_size: usize,
    pub sample_format: FreezeSampleFormat,
    pub scope: FreezeScope,
    pub bounce_mode: BounceMode,
    pub tail_mode: TailStopMode,
    pub region_start_frame: u64,
    pub region_end_frame: u64,
    pub silence_threshold_db: f64,
    pub silence_hold_ms: u64,
    pub safety_margin_ms: u64,
    pub plugins: Vec<PluginTailSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreezeBudgetLimits {
    pub max_memory_bytes: u64,
    pub max_total_frames: u64,
    pub max_tail_ms: u64,
}

impl Default for FreezeBudgetLimits {
    fn default() -> Self {
        Self {
            max_memory_bytes: 512 * 1024 * 1024,
            max_total_frames: 48_000 * 60 * 30,
            max_tail_ms: MAX_TAIL_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreezeCacheSnapshot {
    pub fingerprint: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub scope: FreezeScope,
    pub bounce_mode: BounceMode,
    pub tail_mode: TailStopMode,
    pub region_start_frame: u64,
    pub region_end_frame: u64,
    pub active_plugin_count: usize,
    pub cached_frames: u64,
    pub cached_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailBudgetPlan {
    pub track_id: String,
    pub fingerprint: u64,
    pub active_plugin_count: usize,
    pub content_frames: u64,
    pub latency_compensation_frames: u64,
    pub plugin_tail_frames: u64,
    pub safety_margin_frames: u64,
    pub effective_tail_frames: u64,
    pub effective_tail_ms: u64,
    pub total_render_frames: u64,
    pub render_block_count: u64,
    pub estimated_cache_bytes: u64,
    pub requires_realtime_lock: bool,
    pub tail_clamped_by_limit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BounceBatchBudget {
    pub track_count: usize,
    pub total_render_frames: u64,
    pub total_tail_frames: u64,
    pub total_estimated_bytes: u64,
    pub max_single_track_frames: u64,
    pub realtime_locked_tracks: usize,
    pub clamped_tracks: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailEnvelopeEvaluation {
    pub peak_abs: f64,
    pub tail_ended: bool,
    pub frames_above_threshold: u64,
    pub trailing_silent_frames: u64,
    pub required_hold_frames: u64,
}

pub fn ms_to_frames(duration_ms: u64, sample_rate_hz: u32) -> Result<u64, TrackFreezeError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TrackFreezeError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    let numerator = u128::from(duration_ms)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(TrackFreezeError::TailBudgetOverflow)?;
    let frames = numerator
        .checked_add(999)
        .ok_or(TrackFreezeError::TailBudgetOverflow)?
        / 1_000;
    u64::try_from(frames).map_err(|_| TrackFreezeError::TailBudgetOverflow)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<u64, TrackFreezeError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TrackFreezeError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    let rate = u128::from(sample_rate_hz);
    let numerator = u128::from(frames)
        .checked_mul(1_000)
        .ok_or(TrackFreezeError::TailBudgetOverflow)?;
    let ms = numerator
        .checked_add(rate.saturating_sub(1))
        .ok_or(TrackFreezeError::TailBudgetOverflow)?
        / rate;
    u64::try_from(ms).map_err(|_| TrackFreezeError::TailBudgetOverflow)
}

pub fn estimate_audio_bytes(
    frames: u64,
    channels: u16,
    sample_format: FreezeSampleFormat,
) -> Result<u64, TrackFreezeError> {
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels) {
        return Err(TrackFreezeError::InvalidChannelCount {
            channels,
            min_channels: MIN_CHANNELS,
            max_channels: MAX_CHANNELS,
        });
    }
    frames
        .checked_mul(u64::from(channels))
        .and_then(|v| v.checked_mul(sample_format.bytes_per_sample()))
        .ok_or(TrackFreezeError::TailBudgetOverflow)
}

fn active_plugins_for_scope(spec: &FreezeTrackSpec) -> Result<&[PluginTailSpec], TrackFreezeError> {
    match spec.scope {
        FreezeScope::InstrumentOnly => {
            if spec.plugins.is_empty() {
                Ok(&[])
            } else {
                Ok(&spec.plugins[..1])
            }
        }
        FreezeScope::UpToInsertSlot(slot_index) => {
            if slot_index >= spec.plugins.len() {
                return Err(TrackFreezeError::InsertSlotOutOfRange {
                    slot_index,
                    plugin_count: spec.plugins.len(),
                });
            }
            Ok(&spec.plugins[..=slot_index])
        }
        FreezeScope::PreFader | FreezeScope::PostFader => Ok(&spec.plugins),
    }
}

pub fn validate_freeze_spec(
    spec: &FreezeTrackSpec,
    limits: FreezeBudgetLimits,
) -> Result<(), TrackFreezeError> {
    if spec.track_id.trim().is_empty() {
        return Err(TrackFreezeError::EmptyTrackId);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate_hz) {
        return Err(TrackFreezeError::InvalidSampleRate {
            rate_hz: spec.sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&spec.channels) {
        return Err(TrackFreezeError::InvalidChannelCount {
            channels: spec.channels,
            min_channels: MIN_CHANNELS,
            max_channels: MAX_CHANNELS,
        });
    }
    if !(MIN_BLOCK_SIZE..=MAX_BLOCK_SIZE).contains(&spec.block_size) {
        return Err(TrackFreezeError::InvalidBlockSize {
            block_size: spec.block_size,
            min_size: MIN_BLOCK_SIZE,
            max_size: MAX_BLOCK_SIZE,
        });
    }
    if spec.region_start_frame >= spec.region_end_frame {
        return Err(TrackFreezeError::InvalidFrameRange {
            start_frame: spec.region_start_frame,
            end_frame: spec.region_end_frame,
        });
    }
    if spec.plugins.len() > MAX_PLUGINS_PER_TRACK {
        return Err(TrackFreezeError::TooManyPlugins {
            count: spec.plugins.len(),
            limit: MAX_PLUGINS_PER_TRACK,
        });
    }
    let _ = active_plugins_for_scope(spec)?;
    let max_tail_ms = limits.max_tail_ms.min(MAX_TAIL_MS);
    for (idx, plugin) in spec.plugins.iter().enumerate() {
        if plugin.plugin_id.trim().is_empty() {
            return Err(TrackFreezeError::EmptyPluginId { plugin_index: idx });
        }
        if plugin.reported_tail_ms > max_tail_ms {
            return Err(TrackFreezeError::PluginTailExceedsMax {
                plugin_index: idx,
                tail_ms: plugin.reported_tail_ms,
                max_ms: max_tail_ms,
            });
        }
    }
    if !spec.silence_threshold_db.is_finite()
        || !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&spec.silence_threshold_db)
    {
        return Err(TrackFreezeError::InvalidThresholdDb {
            threshold_db: spec.silence_threshold_db,
            min_db: MIN_THRESHOLD_DB,
            max_db: MAX_THRESHOLD_DB,
        });
    }
    if matches!(
        spec.tail_mode,
        TailStopMode::ThresholdHold | TailStopMode::Hybrid
    ) && spec.silence_hold_ms == 0
    {
        return Err(TrackFreezeError::HoldWindowZero);
    }
    if let TailStopMode::FixedDurationMs(ms) = spec.tail_mode
        && ms > max_tail_ms
    {
        return Err(TrackFreezeError::FixedTailExceedsMax {
            tail_ms: ms,
            max_ms: max_tail_ms,
        });
    }
    Ok(())
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_u64(hash, normalized.to_bits());
}

pub fn compute_spec_fingerprint(spec: &FreezeTrackSpec) -> Result<u64, TrackFreezeError> {
    let active = active_plugins_for_scope(spec)?;
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_bytes(&mut hash, spec.track_id.as_bytes());
    fnv1a_u64(&mut hash, u64::from(spec.sample_rate_hz));
    fnv1a_u64(&mut hash, u64::from(spec.channels));
    fnv1a_u64(&mut hash, spec.block_size as u64);
    let format_tag = match spec.sample_format {
        FreezeSampleFormat::Int24 => 1,
        FreezeSampleFormat::Float32 => 2,
        FreezeSampleFormat::Float64 => 3,
    };
    fnv1a_u64(&mut hash, format_tag);
    match spec.scope {
        FreezeScope::InstrumentOnly => fnv1a_u64(&mut hash, 1),
        FreezeScope::UpToInsertSlot(slot) => {
            fnv1a_u64(&mut hash, 2);
            fnv1a_u64(&mut hash, slot as u64);
        }
        FreezeScope::PreFader => fnv1a_u64(&mut hash, 3),
        FreezeScope::PostFader => fnv1a_u64(&mut hash, 4),
    }
    let bounce_tag = match spec.bounce_mode {
        BounceMode::OfflineFastest => 1,
        BounceMode::OfflineChunked => 2,
        BounceMode::RealtimeLocked => 3,
    };
    fnv1a_u64(&mut hash, bounce_tag);
    match spec.tail_mode {
        TailStopMode::ClipBoundary => fnv1a_u64(&mut hash, 1),
        TailStopMode::FixedDurationMs(ms) => {
            fnv1a_u64(&mut hash, 2);
            fnv1a_u64(&mut hash, ms);
        }
        TailStopMode::ThresholdHold => fnv1a_u64(&mut hash, 3),
        TailStopMode::Hybrid => fnv1a_u64(&mut hash, 4),
    }
    fnv1a_u64(&mut hash, spec.region_start_frame);
    fnv1a_u64(&mut hash, spec.region_end_frame);
    fnv1a_f64(&mut hash, spec.silence_threshold_db);
    fnv1a_u64(&mut hash, spec.silence_hold_ms);
    fnv1a_u64(&mut hash, spec.safety_margin_ms);
    fnv1a_u64(&mut hash, active.len() as u64);
    for plugin in active {
        fnv1a_bytes(&mut hash, plugin.plugin_id.as_bytes());
        fnv1a_u64(&mut hash, plugin.latency_frames);
        fnv1a_u64(&mut hash, plugin.reported_tail_ms);
        fnv1a_u64(&mut hash, u64::from(plugin.stateful_modulation));
        fnv1a_u64(&mut hash, u64::from(plugin.bypassed));
    }
    Ok(hash)
}

pub fn verify_cache_fingerprint(
    snapshot: &FreezeCacheSnapshot,
    current: &FreezeTrackSpec,
) -> Result<(), TrackFreezeError> {
    let current_fp = compute_spec_fingerprint(current)?;
    if snapshot.fingerprint == current_fp {
        Ok(())
    } else {
        Err(TrackFreezeError::FingerprintMismatch)
    }
}

pub fn plan_track_freeze(
    spec: &FreezeTrackSpec,
    limits: FreezeBudgetLimits,
) -> Result<TailBudgetPlan, TrackFreezeError> {
    validate_freeze_spec(spec, limits)?;
    let active = active_plugins_for_scope(spec)?;
    let content_frames = spec
        .region_end_frame
        .checked_sub(spec.region_start_frame)
        .ok_or(TrackFreezeError::InvalidFrameRange {
            start_frame: spec.region_start_frame,
            end_frame: spec.region_end_frame,
        })?;
    let mut latency_compensation_frames: u64 = 0;
    let mut plugin_tail_ms: u64 = 0;
    let mut requires_realtime_lock = matches!(spec.bounce_mode, BounceMode::RealtimeLocked);
    let mut active_plugin_count: usize = 0;
    for plugin in active {
        if plugin.bypassed {
            continue;
        }
        active_plugin_count += 1;
        latency_compensation_frames = latency_compensation_frames
            .checked_add(plugin.latency_frames)
            .ok_or(TrackFreezeError::TailBudgetOverflow)?;
        if plugin.reported_tail_ms > plugin_tail_ms {
            plugin_tail_ms = plugin.reported_tail_ms;
        }
        if plugin.stateful_modulation {
            requires_realtime_lock = true;
        }
    }
    let plugin_tail_frames = ms_to_frames(plugin_tail_ms, spec.sample_rate_hz)?;
    let safety_margin_frames = ms_to_frames(spec.safety_margin_ms, spec.sample_rate_hz)?;
    let hold_frames = ms_to_frames(spec.silence_hold_ms, spec.sample_rate_hz)?;
    let raw_tail_frames = match spec.tail_mode {
        TailStopMode::ClipBoundary => 0,
        TailStopMode::FixedDurationMs(ms) => ms_to_frames(ms, spec.sample_rate_hz)?,
        TailStopMode::ThresholdHold => plugin_tail_frames
            .max(hold_frames)
            .checked_add(safety_margin_frames)
            .ok_or(TrackFreezeError::TailBudgetOverflow)?,
        TailStopMode::Hybrid => plugin_tail_frames
            .checked_add(hold_frames)
            .and_then(|v| v.checked_add(safety_margin_frames))
            .ok_or(TrackFreezeError::TailBudgetOverflow)?,
    };
    let max_tail_frames = ms_to_frames(limits.max_tail_ms.min(MAX_TAIL_MS), spec.sample_rate_hz)?;
    let tail_clamped_by_limit = raw_tail_frames > max_tail_frames;
    let effective_tail_frames = raw_tail_frames.min(max_tail_frames);
    let effective_tail_ms = frames_to_ms(effective_tail_frames, spec.sample_rate_hz)?;
    let total_render_frames = content_frames
        .checked_add(latency_compensation_frames)
        .and_then(|v| v.checked_add(effective_tail_frames))
        .ok_or(TrackFreezeError::TailBudgetOverflow)?;
    if total_render_frames > limits.max_total_frames {
        return Err(TrackFreezeError::TotalFramesExceeded {
            total_frames: total_render_frames,
            limit_frames: limits.max_total_frames,
        });
    }
    let block = spec.block_size as u64;
    let render_block_count = total_render_frames
        .checked_add(block.saturating_sub(1))
        .ok_or(TrackFreezeError::TailBudgetOverflow)?
        / block;
    let estimated_cache_bytes =
        estimate_audio_bytes(total_render_frames, spec.channels, spec.sample_format)?;
    if estimated_cache_bytes > limits.max_memory_bytes {
        return Err(TrackFreezeError::MemoryBudgetExceeded {
            estimated_bytes: estimated_cache_bytes,
            limit_bytes: limits.max_memory_bytes,
        });
    }
    let fingerprint = compute_spec_fingerprint(spec)?;
    Ok(TailBudgetPlan {
        track_id: spec.track_id.clone(),
        fingerprint,
        active_plugin_count,
        content_frames,
        latency_compensation_frames,
        plugin_tail_frames,
        safety_margin_frames,
        effective_tail_frames,
        effective_tail_ms,
        total_render_frames,
        render_block_count,
        estimated_cache_bytes,
        requires_realtime_lock,
        tail_clamped_by_limit,
    })
}

pub fn evaluate_tail_envelope(
    samples: &[f64],
    silence_threshold_linear: f64,
    required_hold_frames: u64,
) -> Result<TailEnvelopeEvaluation, TrackFreezeError> {
    if !silence_threshold_linear.is_finite() || silence_threshold_linear < 0.0 {
        return Err(TrackFreezeError::NegativeSilenceThreshold);
    }
    if required_hold_frames == 0 {
        return Err(TrackFreezeError::HoldWindowZero);
    }
    let mut peak_abs = 0.0_f64;
    let mut frames_above_threshold: u64 = 0;
    let mut trailing_silent_frames: u64 = 0;
    for &sample in samples {
        if !sample.is_finite() {
            return Err(TrackFreezeError::NonFiniteSample);
        }
        let abs_val = sample.abs();
        if abs_val > peak_abs {
            peak_abs = abs_val;
        }
        if abs_val > silence_threshold_linear {
            frames_above_threshold = frames_above_threshold
                .checked_add(1)
                .ok_or(TrackFreezeError::TailBudgetOverflow)?;
            trailing_silent_frames = 0;
        } else {
            trailing_silent_frames = trailing_silent_frames
                .checked_add(1)
                .ok_or(TrackFreezeError::TailBudgetOverflow)?;
        }
    }
    let tail_ended = trailing_silent_frames >= required_hold_frames;
    Ok(TailEnvelopeEvaluation {
        peak_abs,
        tail_ended,
        frames_above_threshold,
        trailing_silent_frames,
        required_hold_frames,
    })
}

pub fn check_cache_invalidation(
    snapshot: Option<&FreezeCacheSnapshot>,
    current: &FreezeTrackSpec,
) -> Result<(TrackFreezeStatus, Vec<InvalidationReason>), TrackFreezeError> {
    let Some(snap) = snapshot else {
        return Ok((TrackFreezeStatus::Unfrozen, Vec::new()));
    };
    let current_fp = compute_spec_fingerprint(current)?;
    let mut reasons = Vec::new();
    if snap.sample_rate_hz != current.sample_rate_hz {
        reasons.push(InvalidationReason::SampleRateChanged);
    }
    if snap.channels != current.channels {
        reasons.push(InvalidationReason::ChannelsChanged);
    }
    if snap.scope != current.scope {
        reasons.push(InvalidationReason::ScopeChanged);
    }
    if snap.bounce_mode != current.bounce_mode {
        reasons.push(InvalidationReason::BounceModeChanged);
    }
    if snap.tail_mode != current.tail_mode {
        reasons.push(InvalidationReason::TailModeChanged);
    }
    if snap.region_start_frame != current.region_start_frame
        || snap.region_end_frame != current.region_end_frame
    {
        reasons.push(InvalidationReason::RegionRangeChanged);
    }
    let active = active_plugins_for_scope(current)?;
    let active_count = active.iter().filter(|p| !p.bypassed).count();
    if snap.active_plugin_count != active_count {
        reasons.push(InvalidationReason::PluginChainChanged);
    }
    if snap.fingerprint != current_fp {
        reasons.push(InvalidationReason::SpecFingerprintChanged);
    }
    if reasons.is_empty() {
        Ok((TrackFreezeStatus::FrozenValid, reasons))
    } else {
        Ok((TrackFreezeStatus::FrozenStale, reasons))
    }
}

pub fn summarize_bounce_batch(
    plans: &[TailBudgetPlan],
) -> Result<BounceBatchBudget, TrackFreezeError> {
    if plans.is_empty() {
        return Err(TrackFreezeError::InvalidBatchTrackCount);
    }
    let mut total_render_frames: u64 = 0;
    let mut total_tail_frames: u64 = 0;
    let mut total_estimated_bytes: u64 = 0;
    let mut max_single_track_frames: u64 = 0;
    let mut realtime_locked_tracks: usize = 0;
    let mut clamped_tracks: usize = 0;
    for plan in plans {
        total_render_frames = total_render_frames
            .checked_add(plan.total_render_frames)
            .ok_or(TrackFreezeError::TailBudgetOverflow)?;
        total_tail_frames = total_tail_frames
            .checked_add(plan.effective_tail_frames)
            .ok_or(TrackFreezeError::TailBudgetOverflow)?;
        total_estimated_bytes = total_estimated_bytes
            .checked_add(plan.estimated_cache_bytes)
            .ok_or(TrackFreezeError::TailBudgetOverflow)?;
        if plan.total_render_frames > max_single_track_frames {
            max_single_track_frames = plan.total_render_frames;
        }
        if plan.requires_realtime_lock {
            realtime_locked_tracks += 1;
        }
        if plan.tail_clamped_by_limit {
            clamped_tracks += 1;
        }
    }
    Ok(BounceBatchBudget {
        track_count: plans.len(),
        total_render_frames,
        total_tail_frames,
        total_estimated_bytes,
        max_single_track_frames,
        realtime_locked_tracks,
        clamped_tracks,
    })
}
