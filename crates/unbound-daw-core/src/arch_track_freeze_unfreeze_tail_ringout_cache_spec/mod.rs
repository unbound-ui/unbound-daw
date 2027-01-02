use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_THRESHOLD_DB_TENTHS: i32 = -1_440;
const MAX_THRESHOLD_DB_TENTHS: i32 = 0;
const FLOOR_DB_TENTHS: i32 = -1_440;
const MAX_TAIL_SECONDS: u64 = 120;
const CURRENT_SCHEMA_VERSION: u32 = 1;

pub fn min_supported_sample_rate_hz() -> u32 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_supported_sample_rate_hz() -> u32 {
    MAX_SAMPLE_RATE_HZ
}

pub fn current_cache_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeLifecycleState {
    Unfrozen,
    Preparing,
    RenderingBody,
    RenderingTail,
    ValidatingCache,
    Frozen,
    Stale,
    Unfreezing,
    Failed,
}

impl FreezeLifecycleState {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Unfrozen => 0,
            Self::Preparing => 1,
            Self::RenderingBody => 2,
            Self::RenderingTail => 3,
            Self::ValidatingCache => 4,
            Self::Frozen => 5,
            Self::Stale => 6,
            Self::Unfreezing => 7,
            Self::Failed => 8,
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (Self::Unfrozen, Self::Preparing)
                | (Self::Preparing, Self::RenderingBody)
                | (Self::Preparing, Self::Failed)
                | (Self::Preparing, Self::Unfrozen)
                | (Self::RenderingBody, Self::RenderingTail)
                | (Self::RenderingBody, Self::ValidatingCache)
                | (Self::RenderingBody, Self::Failed)
                | (Self::RenderingTail, Self::ValidatingCache)
                | (Self::RenderingTail, Self::Failed)
                | (Self::ValidatingCache, Self::Frozen)
                | (Self::ValidatingCache, Self::Failed)
                | (Self::Frozen, Self::Stale)
                | (Self::Frozen, Self::Unfreezing)
                | (Self::Stale, Self::Preparing)
                | (Self::Stale, Self::Unfreezing)
                | (Self::Stale, Self::Failed)
                | (Self::Unfreezing, Self::Unfrozen)
                | (Self::Unfreezing, Self::Failed)
                | (Self::Failed, Self::Unfrozen)
                | (Self::Failed, Self::Preparing)
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unfrozen => "未冻结",
            Self::Preparing => "准备中",
            Self::RenderingBody => "渲染主体",
            Self::RenderingTail => "渲染尾音",
            Self::ValidatingCache => "校验缓存",
            Self::Frozen => "已冻结",
            Self::Stale => "已失效",
            Self::Unfreezing => "解冻中",
            Self::Failed => "失败",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeScopeKind {
    InstrumentOnly,
    UpToInsertSlot(u16),
    PreFaderFull,
    PostFaderWithSends,
}

impl FreezeScopeKind {
    pub fn includes_slot(self, slot_index: u16) -> bool {
        match self {
            Self::InstrumentOnly => slot_index == 0,
            Self::UpToInsertSlot(last_slot) => slot_index <= last_slot,
            Self::PreFaderFull | Self::PostFaderWithSends => true,
        }
    }

    pub fn digest_into(self, mut state: u64) -> u64 {
        match self {
            Self::InstrumentOnly => fnv_update_u8(state, 1),
            Self::UpToInsertSlot(slot) => {
                state = fnv_update_u8(state, 2);
                fnv_update_u16(state, slot)
            }
            Self::PreFaderFull => fnv_update_u8(state, 3),
            Self::PostFaderWithSends => fnv_update_u8(state, 4),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailStopReason {
    SilenceDetected,
    HardMaxFramesReached,
    PluginTailHintExhausted,
    EnergyConverged,
    ForcedByOfflineExport,
    ZeroTailConfigured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailMode {
    AutoSilence,
    FixedFrames(u64),
    PluginReportedWithCap,
    Disabled,
}

impl TailMode {
    pub fn digest_into(self, mut state: u64) -> u64 {
        match self {
            Self::AutoSilence => fnv_update_u8(state, 1),
            Self::FixedFrames(frames) => {
                state = fnv_update_u8(state, 2);
                fnv_update_u64(state, frames)
            }
            Self::PluginReportedWithCap => fnv_update_u8(state, 3),
            Self::Disabled => fnv_update_u8(state, 4),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DspTailCategory {
    DryZeroTail,
    DelayFeedback,
    ReverbDecay,
    ModulationFilter,
    PhysicalModel,
    ExternalSidechain,
}

impl DspTailCategory {
    pub fn default_tail_ms(self) -> u64 {
        match self {
            Self::DryZeroTail => 0,
            Self::DelayFeedback => 4_000,
            Self::ReverbDecay => 6_000,
            Self::ModulationFilter => 500,
            Self::PhysicalModel => 3_000,
            Self::ExternalSidechain => 1_500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CacheInvalidationCause {
    ClipBoundaryOrPitchChanged,
    MidiEventEdited,
    InsertChainReordered,
    InsertParamModified,
    InsertBypassToggled,
    AutomationCurveChanged,
    SampleRateChanged,
    BitDepthOrFormatChanged,
    TempoMapChanged,
    SidechainUpstreamChanged,
    PluginVersionChanged,
    TailPolicyChanged,
    AssetMissing,
    ChecksumMismatch,
    ManualForceRefresh,
}

impl CacheInvalidationCause {
    pub fn base_severity(self) -> InvalidationSeverity {
        match self {
            Self::TailPolicyChanged => InvalidationSeverity::TailOnlyReRender,
            Self::ClipBoundaryOrPitchChanged
            | Self::MidiEventEdited
            | Self::AutomationCurveChanged => InvalidationSeverity::IncrementalSegment,
            Self::InsertChainReordered
            | Self::InsertParamModified
            | Self::InsertBypassToggled
            | Self::SampleRateChanged
            | Self::BitDepthOrFormatChanged
            | Self::TempoMapChanged
            | Self::SidechainUpstreamChanged
            | Self::PluginVersionChanged
            | Self::AssetMissing
            | Self::ChecksumMismatch
            | Self::ManualForceRefresh => InvalidationSeverity::FullReRender,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationSeverity {
    None,
    TailOnlyReRender,
    IncrementalSegment,
    FullReRender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EvictionPolicy {
    LeastRecentlyUsed,
    LargestFootprintFirst,
    StaleThenOldest,
    PinnedProtectedLru,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnfreezeSnapshotPolicy {
    RestoreExactBypassAndParams,
    KeepPostFreezeInsertsLive,
    PromptOnPostFreezeEdits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PcmStorageFormat {
    Float32Interleaved,
    Float32Planar,
    Int24Packed,
}

impl PcmStorageFormat {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Float32Interleaved | Self::Float32Planar => 4,
            Self::Int24Packed => 3,
        }
    }

    pub fn as_code(self) -> u8 {
        match self {
            Self::Float32Interleaved => 1,
            Self::Float32Planar => 2,
            Self::Int24Packed => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeTailCacheError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidRange {
        start_frame: u64,
        end_frame: u64,
    },
    InvalidThresholdDb {
        threshold_db_tenths: i32,
    },
    InvalidTailLimit {
        min_frames: u64,
        max_frames: u64,
    },
    InvalidFadeFrames {
        fade_frames: u64,
        available_frames: u64,
    },
    InvalidBudgetBytes {
        budget_bytes: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    CycleDetected {
        track_id: u64,
    },
    AlreadyFrozen {
        track_id: u64,
    },
    NotFrozen {
        track_id: u64,
    },
    InvalidTransition {
        track_id: u64,
        from: FreezeLifecycleState,
        to: FreezeLifecycleState,
    },
    CacheEntryNotFound {
        track_id: u64,
    },
    CacheCorrupted {
        track_id: u64,
        expected_hash: u64,
        actual_hash: u64,
    },
    BufferSizeMismatch {
        expected: usize,
        actual: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    QuotaExceeded {
        required_bytes: u64,
        budget_bytes: u64,
    },
    InvalidVersion {
        version: u32,
    },
    PostFreezeEditRequiresPrompt {
        track_id: u64,
    },
}

impl fmt::Display for FreezeTailCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出有效范围 ({MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ})"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "声道数 {channels} 超出有效范围 ({MIN_CHANNELS}..={MAX_CHANNELS})"
                )
            }
            Self::InvalidRange {
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "音频区间非法：起始帧 {start_frame} 大于或等于结束帧 {end_frame}"
                )
            }
            Self::InvalidThresholdDb {
                threshold_db_tenths,
            } => {
                write!(
                    f,
                    "静音检测阈值 {threshold_db_tenths}（0.1 dBFS）超出有效范围"
                )
            }
            Self::InvalidTailLimit {
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "尾音帧数上限配置非法：最小 {min_frames} 大于最大 {max_frames}"
                )
            }
            Self::InvalidFadeFrames {
                fade_frames,
                available_frames,
            } => {
                write!(
                    f,
                    "淡出帧数 {fade_frames} 超过可用缓冲帧数 {available_frames}"
                )
            }
            Self::InvalidBudgetBytes { budget_bytes } => {
                write!(f, "缓存容量预算必须大于 0 字节，当前为 {budget_bytes}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到轨道 {track_id}")
            }
            Self::CycleDetected { track_id } => {
                write!(f, "检测到侧链依赖循环，涉及轨道 {track_id}")
            }
            Self::AlreadyFrozen { track_id } => {
                write!(f, "轨道 {track_id} 已处于冻结状态，不可重复冻结")
            }
            Self::NotFrozen { track_id } => {
                write!(f, "轨道 {track_id} 当前未冻结，无法执行解冻操作")
            }
            Self::InvalidTransition { track_id, from, to } => {
                write!(
                    f,
                    "轨道 {track_id} 冻结状态迁移非法：{} -> {}",
                    from.label_zh(),
                    to.label_zh()
                )
            }
            Self::CacheEntryNotFound { track_id } => {
                write!(f, "未找到轨道 {track_id} 对应的冻结缓存记录")
            }
            Self::CacheCorrupted {
                track_id,
                expected_hash,
                actual_hash,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 缓存校验失败：期望 {expected_hash:#018x}，实际 {actual_hash:#018x}"
                )
            }
            Self::BufferSizeMismatch { expected, actual } => {
                write!(f, "采样缓冲长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::QuotaExceeded {
                required_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "缓存空间不足：需要 {required_bytes} 字节，但总预算仅为 {budget_bytes} 字节"
                )
            }
            Self::InvalidVersion { version } => {
                write!(
                    f,
                    "缓存协议版本 {version} 不受支持，当前支持版本 {CURRENT_SCHEMA_VERSION}"
                )
            }
            Self::PostFreezeEditRequiresPrompt { track_id } => {
                write!(f, "轨道 {track_id} 在冻结后存在参数变更，需确认解冻策略")
            }
        }
    }
}

impl Error for FreezeTailCacheError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailRenderPolicy {
    pub mode: TailMode,
    pub silence_threshold_db_tenths: i32,
    pub hold_silence_frames: u64,
    pub min_tail_frames: u64,
    pub max_tail_frames: u64,
    pub fade_out_frames: u64,
    pub dc_block_enabled: bool,
}

impl TailRenderPolicy {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Result<Self, FreezeTailCacheError> {
        validate_sample_rate(sample_rate_hz)?;
        let sr = u64::from(sample_rate_hz);
        Ok(Self {
            mode: TailMode::AutoSilence,
            silence_threshold_db_tenths: -720,
            hold_silence_frames: sr / 4,
            min_tail_frames: sr / 20,
            max_tail_frames: sr * 12,
            fade_out_frames: sr / 50,
            dc_block_enabled: true,
        })
    }

    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), FreezeTailCacheError> {
        validate_sample_rate(sample_rate_hz)?;
        if self.silence_threshold_db_tenths < MIN_THRESHOLD_DB_TENTHS
            || self.silence_threshold_db_tenths > MAX_THRESHOLD_DB_TENTHS
        {
            return Err(FreezeTailCacheError::InvalidThresholdDb {
                threshold_db_tenths: self.silence_threshold_db_tenths,
            });
        }
        if self.min_tail_frames > self.max_tail_frames {
            return Err(FreezeTailCacheError::InvalidTailLimit {
                min_frames: self.min_tail_frames,
                max_frames: self.max_tail_frames,
            });
        }
        let hard_cap = u64::from(sample_rate_hz)
            .checked_mul(MAX_TAIL_SECONDS)
            .ok_or(FreezeTailCacheError::ArithmeticOverflow {
                context: "最大尾音帧数上限",
            })?;
        if self.max_tail_frames > hard_cap {
            return Err(FreezeTailCacheError::InvalidTailLimit {
                min_frames: self.max_tail_frames,
                max_frames: hard_cap,
            });
        }
        if let TailMode::FixedFrames(fixed) = self.mode
            && fixed > hard_cap
        {
            return Err(FreezeTailCacheError::InvalidTailLimit {
                min_frames: fixed,
                max_frames: hard_cap,
            });
        }
        if self.fade_out_frames > self.max_tail_frames && self.max_tail_frames > 0 {
            return Err(FreezeTailCacheError::InvalidFadeFrames {
                fade_frames: self.fade_out_frames,
                available_frames: self.max_tail_frames,
            });
        }
        Ok(())
    }

    pub fn digest(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = self.mode.digest_into(h);
        h = fnv_update_i32(h, self.silence_threshold_db_tenths);
        h = fnv_update_u64(h, self.hold_silence_frames);
        h = fnv_update_u64(h, self.min_tail_frames);
        h = fnv_update_u64(h, self.max_tail_frames);
        h = fnv_update_u64(h, self.fade_out_frames);
        h = fnv_update_bool(h, self.dc_block_enabled);
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAudioRegionSpec {
    pub start_frame: u64,
    pub end_frame: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub loop_enabled: bool,
}

impl TrackAudioRegionSpec {
    pub fn validate(&self) -> Result<(), FreezeTailCacheError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_channels(self.channels)?;
        if self.start_frame >= self.end_frame {
            return Err(FreezeTailCacheError::InvalidRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        Ok(())
    }

    pub fn body_frames(&self) -> Result<u64, FreezeTailCacheError> {
        self.validate()?;
        Ok(self.end_frame - self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertSlotSpec {
    pub slot_index: u16,
    pub plugin_id: String,
    pub plugin_version: u32,
    pub bypassed: bool,
    pub tail_category: DspTailCategory,
    pub reported_tail_frames: u64,
    pub param_digest: u64,
    pub latency_frames: u32,
}

impl InsertSlotSpec {
    pub fn digest_into(&self, mut state: u64) -> u64 {
        state = fnv_update_u16(state, self.slot_index);
        state = fnv_update_bytes(state, self.plugin_id.as_bytes());
        state = fnv_update_u32(state, self.plugin_version);
        state = fnv_update_bool(state, self.bypassed);
        state = fnv_update_u64(state, self.reported_tail_frames);
        state = fnv_update_u64(state, self.param_digest);
        state = fnv_update_u32(state, self.latency_frames);
        state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDependencyDigest {
    pub clips_digest: u64,
    pub midi_digest: u64,
    pub automation_digest: u64,
    pub tempo_map_digest: u64,
    pub dsp_chain_digest: u64,
    pub plugin_versions_digest: u64,
    pub insert_bypass_digest: u64,
    pub sample_rate_hz: u32,
    pub storage_format: PcmStorageFormat,
    pub tail_policy_digest: u64,
    pub scope: FreezeScopeKind,
    pub upstream_sidechain_digests: BTreeMap<u64, u64>,
}

impl TrackDependencyDigest {
    pub fn combined_digest(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv_update_u64(h, self.clips_digest);
        h = fnv_update_u64(h, self.midi_digest);
        h = fnv_update_u64(h, self.automation_digest);
        h = fnv_update_u64(h, self.tempo_map_digest);
        h = fnv_update_u64(h, self.dsp_chain_digest);
        h = fnv_update_u64(h, self.plugin_versions_digest);
        h = fnv_update_u64(h, self.insert_bypass_digest);
        h = fnv_update_u32(h, self.sample_rate_hz);
        h = fnv_update_u8(h, self.storage_format.as_code());
        h = fnv_update_u64(h, self.tail_policy_digest);
        h = self.scope.digest_into(h);
        h = fnv_update_u64(h, self.upstream_sidechain_digests.len() as u64);
        for (up_id, up_digest) in &self.upstream_sidechain_digests {
            h = fnv_update_u64(h, *up_id);
            h = fnv_update_u64(h, *up_digest);
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailMeasurementResult {
    pub body_frames: u64,
    pub tail_frames: u64,
    pub total_frames: u64,
    pub stop_reason: TailStopReason,
    pub peak_dbfs_tenths: i32,
    pub tail_rms_dbfs_tenths: i32,
    pub applied_fade_out_frames: u64,
    pub silence_run_frames: u64,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheEntryRecord {
    pub track_id: u64,
    pub cache_key: u64,
    pub content_checksum: u64,
    pub revision: u64,
    pub lifecycle: FreezeLifecycleState,
    pub scope: FreezeScopeKind,
    pub body_frames: u64,
    pub tail_frames: u64,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub format: PcmStorageFormat,
    pub size_bytes: u64,
    pub last_access_tick: u64,
    pub pinned: bool,
    pub asset_present: bool,
    pub digest: TrackDependencyDigest,
    pub saved_insert_bypass: BTreeMap<u16, bool>,
    pub saved_insert_params: BTreeMap<u16, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationDecision {
    pub track_id: u64,
    pub severity: InvalidationSeverity,
    pub causes: Vec<CacheInvalidationCause>,
    pub dirty_window: Option<(u64, u64)>,
    pub requires_tail_rerender: bool,
    pub requires_full_rerender: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfreezeRestorePlan {
    pub track_id: u64,
    pub policy: UnfreezeSnapshotPolicy,
    pub restore_bypass_map: BTreeMap<u16, bool>,
    pub restore_param_digests: BTreeMap<u16, u64>,
    pub preserved_live_slots: BTreeSet<u16>,
    pub released_cache_bytes: u64,
    pub post_freeze_drift_detected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheBudgetReport {
    pub budget_bytes: u64,
    pub used_bytes: u64,
    pub reclaimable_bytes: u64,
    pub evicted_track_ids: Vec<u64>,
    pub retained_track_ids: Vec<u64>,
    pub entry_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSegmentPlan {
    pub track_id: u64,
    pub body_start_frame: u64,
    pub body_end_frame: u64,
    pub tail_start_frame: u64,
    pub tail_max_end_frame: u64,
    pub latency_preroll_frames: u64,
    pub latency_compensation_frames: u64,
    pub estimated_peak_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheDiagnosticsSnapshot {
    pub schema_version: u32,
    pub budget_bytes: u64,
    pub used_bytes: u64,
    pub pinned_bytes: u64,
    pub frozen_count: usize,
    pub stale_count: usize,
    pub missing_asset_count: usize,
    pub total_entries: usize,
    pub track_states: BTreeMap<u64, FreezeLifecycleState>,
}

fn fnv_update_bytes(mut state: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(FNV1A_PRIME);
    }
    state
}

fn fnv_update_u8(state: u64, value: u8) -> u64 {
    fnv_update_bytes(state, &[value])
}

fn fnv_update_u16(state: u64, value: u16) -> u64 {
    fnv_update_bytes(state, &value.to_le_bytes())
}

fn fnv_update_u32(state: u64, value: u32) -> u64 {
    fnv_update_bytes(state, &value.to_le_bytes())
}

fn fnv_update_u64(state: u64, value: u64) -> u64 {
    fnv_update_bytes(state, &value.to_le_bytes())
}

fn fnv_update_i32(state: u64, value: i32) -> u64 {
    fnv_update_bytes(state, &value.to_le_bytes())
}

fn fnv_update_bool(state: u64, value: bool) -> u64 {
    fnv_update_u8(state, u8::from(value))
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), FreezeTailCacheError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FreezeTailCacheError::InvalidSampleRate {
            rate_hz: sample_rate_hz,
        });
    }
    Ok(())
}

fn validate_channels(channels: u16) -> Result<(), FreezeTailCacheError> {
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels) {
        return Err(FreezeTailCacheError::InvalidChannelCount { channels });
    }
    Ok(())
}

pub fn linear_to_dbfs_tenths(amplitude: f64) -> i32 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return FLOOR_DB_TENTHS;
    }
    let db = 20.0 * amplitude.log10();
    let tenths = (db * 10.0).round();
    if tenths <= f64::from(FLOOR_DB_TENTHS) {
        FLOOR_DB_TENTHS
    } else if tenths >= 240.0 {
        240
    } else {
        tenths as i32
    }
}

pub fn dbfs_tenths_to_linear(db_tenths: i32) -> f64 {
    let clamped = db_tenths.clamp(FLOOR_DB_TENTHS, 240);
    10.0_f64.powf(f64::from(clamped) / 200.0)
}

pub fn estimate_pcm_bytes(
    total_frames: u64,
    channels: u16,
    format: PcmStorageFormat,
) -> Result<u64, FreezeTailCacheError> {
    validate_channels(channels)?;
    let frame_bytes = u64::from(channels)
        .checked_mul(format.bytes_per_sample())
        .ok_or(FreezeTailCacheError::ArithmeticOverflow {
            context: "单帧字节数",
        })?;
    total_frames
        .checked_mul(frame_bytes)
        .ok_or(FreezeTailCacheError::ArithmeticOverflow {
            context: "PCM 总字节数",
        })
}

pub fn compute_insert_chain_digest(slots: &[InsertSlotSpec], scope: FreezeScopeKind) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    let mut sorted: Vec<&InsertSlotSpec> = slots
        .iter()
        .filter(|s| scope.includes_slot(s.slot_index))
        .collect();
    sorted.sort_by_key(|s| s.slot_index);
    for slot in sorted {
        h = slot.digest_into(h);
    }
    h
}

pub fn compute_scope_latency_and_tail(
    slots: &[InsertSlotSpec],
    scope: FreezeScopeKind,
    sample_rate_hz: u32,
) -> Result<(u64, u64), FreezeTailCacheError> {
    validate_sample_rate(sample_rate_hz)?;
    let mut total_latency = 0_u64;
    let mut total_tail = 0_u64;
    for slot in slots {
        if !scope.includes_slot(slot.slot_index) || slot.bypassed {
            continue;
        }
        total_latency = total_latency
            .checked_add(u64::from(slot.latency_frames))
            .ok_or(FreezeTailCacheError::ArithmeticOverflow {
                context: "插件链延迟帧累加",
            })?;
        let slot_tail = if slot.reported_tail_frames > 0 {
            slot.reported_tail_frames
        } else {
            u64::from(sample_rate_hz)
                .checked_mul(slot.tail_category.default_tail_ms())
                .ok_or(FreezeTailCacheError::ArithmeticOverflow {
                    context: "默认尾音毫秒转帧",
                })?
                / 1_000
        };
        total_tail =
            total_tail
                .checked_add(slot_tail)
                .ok_or(FreezeTailCacheError::ArithmeticOverflow {
                    context: "插件链尾音帧累加",
                })?;
    }
    Ok((total_latency, total_tail))
}

pub fn apply_cosine_fade_out(
    samples: &mut [f32],
    channels: u16,
    fade_frames: u64,
) -> Result<u64, FreezeTailCacheError> {
    validate_channels(channels)?;
    let ch = usize::from(channels);
    if !samples.len().is_multiple_of(ch) {
        return Err(FreezeTailCacheError::BufferSizeMismatch {
            expected: (samples.len() / ch + 1) * ch,
            actual: samples.len(),
        });
    }
    let total_frames = (samples.len() / ch) as u64;
    if fade_frames == 0 || total_frames == 0 {
        return Ok(0);
    }
    let effective_fade = fade_frames.min(total_frames);
    let fade_len = effective_fade as usize;
    let start_frame = (total_frames - effective_fade) as usize;
    let denom = effective_fade as f64;
    for offset in 0..fade_len {
        let progress = (offset + 1) as f64 / denom;
        let gain = 0.5 * (1.0 + (core::f64::consts::PI * progress).cos());
        let base = (start_frame + offset) * ch;
        for c in 0..ch {
            let s = f64::from(samples[base + c]) * gain;
            samples[base + c] = s as f32;
        }
    }
    Ok(effective_fade)
}

pub fn measure_tail_from_samples(
    body_frames: u64,
    channels: u16,
    tail_samples: &[f32],
    policy: &TailRenderPolicy,
    sample_rate_hz: u32,
    plugin_hint_frames: u64,
    format: PcmStorageFormat,
) -> Result<TailMeasurementResult, FreezeTailCacheError> {
    validate_channels(channels)?;
    policy.validate(sample_rate_hz)?;
    let ch = usize::from(channels);
    if !tail_samples.len().is_multiple_of(ch) {
        return Err(FreezeTailCacheError::BufferSizeMismatch {
            expected: (tail_samples.len() / ch + 1) * ch,
            actual: tail_samples.len(),
        });
    }
    let available_frames = (tail_samples.len() / ch) as u64;

    let (raw_tail_frames, stop_reason, silence_run) = match policy.mode {
        TailMode::Disabled => (0_u64, TailStopReason::ZeroTailConfigured, 0_u64),
        TailMode::FixedFrames(fixed) => {
            let clamped = fixed.min(available_frames).min(policy.max_tail_frames);
            (clamped, TailStopReason::HardMaxFramesReached, 0_u64)
        }
        TailMode::PluginReportedWithCap => {
            let target = plugin_hint_frames
                .max(policy.min_tail_frames)
                .min(policy.max_tail_frames);
            let clamped = target.min(available_frames);
            let reason = if plugin_hint_frames > policy.max_tail_frames {
                TailStopReason::HardMaxFramesReached
            } else {
                TailStopReason::PluginTailHintExhausted
            };
            (clamped, reason, 0_u64)
        }
        TailMode::AutoSilence => {
            let threshold_lin = dbfs_tenths_to_linear(policy.silence_threshold_db_tenths);
            let limit = available_frames.min(policy.max_tail_frames);
            let mut silent_run = 0_u64;
            let mut found_end: Option<u64> = None;
            let limit_usize = limit as usize;
            for frame in 0..limit_usize {
                let base = frame * ch;
                let mut frame_peak = 0.0_f64;
                for c in 0..ch {
                    let abs_val = f64::from(tail_samples[base + c]).abs();
                    if abs_val > frame_peak {
                        frame_peak = abs_val;
                    }
                }
                if frame_peak <= threshold_lin {
                    silent_run += 1;
                    let frame_idx = (frame + 1) as u64;
                    if frame_idx >= policy.min_tail_frames
                        && silent_run >= policy.hold_silence_frames
                    {
                        found_end = Some(frame_idx);
                        break;
                    }
                } else {
                    silent_run = 0;
                }
            }
            match found_end {
                Some(end_frame) => (end_frame, TailStopReason::SilenceDetected, silent_run),
                None => (limit, TailStopReason::HardMaxFramesReached, silent_run),
            }
        }
    };

    let mut peak = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let used_samples = (raw_tail_frames as usize) * ch;
    for sample in &tail_samples[..used_samples] {
        let v = f64::from(*sample);
        let a = v.abs();
        if a > peak {
            peak = a;
        }
        sum_sq += v * v;
    }
    let rms = if used_samples > 0 {
        (sum_sq / used_samples as f64).sqrt()
    } else {
        0.0
    };

    let total_frames = body_frames.checked_add(raw_tail_frames).ok_or(
        FreezeTailCacheError::ArithmeticOverflow {
            context: "主体与尾音总帧数",
        },
    )?;
    let applied_fade = policy.fade_out_frames.min(raw_tail_frames);
    let estimated_bytes = estimate_pcm_bytes(total_frames, channels, format)?;

    Ok(TailMeasurementResult {
        body_frames,
        tail_frames: raw_tail_frames,
        total_frames,
        stop_reason,
        peak_dbfs_tenths: linear_to_dbfs_tenths(peak),
        tail_rms_dbfs_tenths: linear_to_dbfs_tenths(rms),
        applied_fade_out_frames: applied_fade,
        silence_run_frames: silence_run,
        estimated_bytes,
    })
}

pub fn build_render_segment_plan(
    track_id: u64,
    region: &TrackAudioRegionSpec,
    slots: &[InsertSlotSpec],
    scope: FreezeScopeKind,
    policy: &TailRenderPolicy,
    format: PcmStorageFormat,
) -> Result<RenderSegmentPlan, FreezeTailCacheError> {
    let body_frames = region.body_frames()?;
    policy.validate(region.sample_rate_hz)?;
    let (latency_frames, plugin_tail_frames) =
        compute_scope_latency_and_tail(slots, scope, region.sample_rate_hz)?;

    let planned_tail = match policy.mode {
        TailMode::Disabled => 0,
        TailMode::FixedFrames(fixed) => fixed.min(policy.max_tail_frames),
        TailMode::PluginReportedWithCap => plugin_tail_frames
            .max(policy.min_tail_frames)
            .min(policy.max_tail_frames),
        TailMode::AutoSilence => policy.max_tail_frames,
    };

    let tail_max_end = region.end_frame.checked_add(planned_tail).ok_or(
        FreezeTailCacheError::ArithmeticOverflow {
            context: "尾音结束帧位置",
        },
    )?;
    let total_frames =
        body_frames
            .checked_add(planned_tail)
            .ok_or(FreezeTailCacheError::ArithmeticOverflow {
                context: "计划渲染总帧数",
            })?;
    let estimated_peak_bytes = estimate_pcm_bytes(total_frames, region.channels, format)?;

    Ok(RenderSegmentPlan {
        track_id,
        body_start_frame: region.start_frame,
        body_end_frame: region.end_frame,
        tail_start_frame: region.end_frame,
        tail_max_end_frame: tail_max_end,
        latency_preroll_frames: latency_frames,
        latency_compensation_frames: latency_frames,
        estimated_peak_bytes,
    })
}

pub fn evaluate_invalidation(
    entry: &CacheEntryRecord,
    current_digest: &TrackDependencyDigest,
    current_asset_checksum: Option<u64>,
    manual_force_refresh: bool,
) -> InvalidationDecision {
    let mut causes = Vec::new();
    if manual_force_refresh {
        causes.push(CacheInvalidationCause::ManualForceRefresh);
    }
    if !entry.asset_present {
        causes.push(CacheInvalidationCause::AssetMissing);
    } else if let Some(actual_sum) = current_asset_checksum
        && actual_sum != entry.content_checksum
    {
        causes.push(CacheInvalidationCause::ChecksumMismatch);
    }
    if entry.digest.sample_rate_hz != current_digest.sample_rate_hz {
        causes.push(CacheInvalidationCause::SampleRateChanged);
    }
    if entry.digest.storage_format != current_digest.storage_format {
        causes.push(CacheInvalidationCause::BitDepthOrFormatChanged);
    }
    if entry.digest.tempo_map_digest != current_digest.tempo_map_digest {
        causes.push(CacheInvalidationCause::TempoMapChanged);
    }
    if entry.digest.plugin_versions_digest != current_digest.plugin_versions_digest {
        causes.push(CacheInvalidationCause::PluginVersionChanged);
    }
    if entry.digest.insert_bypass_digest != current_digest.insert_bypass_digest {
        causes.push(CacheInvalidationCause::InsertBypassToggled);
    }
    if entry.digest.dsp_chain_digest != current_digest.dsp_chain_digest {
        causes.push(CacheInvalidationCause::InsertParamModified);
    }
    if entry.digest.scope != current_digest.scope {
        causes.push(CacheInvalidationCause::InsertChainReordered);
    }
    if entry.digest.upstream_sidechain_digests != current_digest.upstream_sidechain_digests {
        causes.push(CacheInvalidationCause::SidechainUpstreamChanged);
    }
    if entry.digest.clips_digest != current_digest.clips_digest {
        causes.push(CacheInvalidationCause::ClipBoundaryOrPitchChanged);
    }
    if entry.digest.midi_digest != current_digest.midi_digest {
        causes.push(CacheInvalidationCause::MidiEventEdited);
    }
    if entry.digest.automation_digest != current_digest.automation_digest {
        causes.push(CacheInvalidationCause::AutomationCurveChanged);
    }
    if entry.digest.tail_policy_digest != current_digest.tail_policy_digest {
        causes.push(CacheInvalidationCause::TailPolicyChanged);
    }

    let mut severity = InvalidationSeverity::None;
    for cause in &causes {
        let s = cause.base_severity();
        if s > severity {
            severity = s;
        }
    }

    let dirty_window = match severity {
        InvalidationSeverity::None => None,
        InvalidationSeverity::TailOnlyReRender => {
            Some((entry.body_frames, entry.body_frames + entry.tail_frames))
        }
        InvalidationSeverity::IncrementalSegment | InvalidationSeverity::FullReRender => {
            Some((0, entry.body_frames + entry.tail_frames))
        }
    };

    InvalidationDecision {
        track_id: entry.track_id,
        severity,
        causes,
        dirty_window,
        requires_tail_rerender: severity >= InvalidationSeverity::TailOnlyReRender,
        requires_full_rerender: severity == InvalidationSeverity::FullReRender,
    }
}

pub fn propagate_sidechain_invalidation(
    root_tracks: &[u64],
    sidechain_edges: &BTreeMap<u64, BTreeSet<u64>>,
) -> Result<BTreeSet<u64>, FreezeTailCacheError> {
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    for root in root_tracks {
        if visited.insert(*root) {
            queue.push_back(*root);
        }
    }
    let mut max_steps = sidechain_edges.len().saturating_mul(16).saturating_add(64);
    while let Some(current) = queue.pop_front() {
        if max_steps == 0 {
            return Err(FreezeTailCacheError::CycleDetected { track_id: current });
        }
        max_steps -= 1;
        if let Some(downstream) = sidechain_edges.get(&current) {
            for next in downstream {
                if root_tracks.contains(next) && *next != current {
                    return Err(FreezeTailCacheError::CycleDetected { track_id: *next });
                }
                if visited.insert(*next) {
                    queue.push_back(*next);
                }
            }
        }
    }
    Ok(visited)
}

#[derive(Debug, Clone)]
pub struct FreezeTailCacheManager {
    entries: BTreeMap<u64, CacheEntryRecord>,
    sidechain_edges: BTreeMap<u64, BTreeSet<u64>>,
    budget_bytes: u64,
    clock_tick: u64,
    eviction_policy: EvictionPolicy,
    schema_version: u32,
}

impl FreezeTailCacheManager {
    pub fn new(
        budget_bytes: u64,
        eviction_policy: EvictionPolicy,
    ) -> Result<Self, FreezeTailCacheError> {
        if budget_bytes == 0 {
            return Err(FreezeTailCacheError::InvalidBudgetBytes { budget_bytes });
        }
        Ok(Self {
            entries: BTreeMap::new(),
            sidechain_edges: BTreeMap::new(),
            budget_bytes,
            clock_tick: 0,
            eviction_policy,
            schema_version: CURRENT_SCHEMA_VERSION,
        })
    }

    pub fn with_schema_version(mut self, version: u32) -> Result<Self, FreezeTailCacheError> {
        if version != CURRENT_SCHEMA_VERSION {
            return Err(FreezeTailCacheError::InvalidVersion { version });
        }
        self.schema_version = version;
        Ok(self)
    }

    pub fn register_sidechain_edge(
        &mut self,
        upstream_id: u64,
        downstream_id: u64,
    ) -> Result<(), FreezeTailCacheError> {
        if upstream_id == downstream_id {
            return Err(FreezeTailCacheError::CycleDetected {
                track_id: upstream_id,
            });
        }
        if self.can_reach(downstream_id, upstream_id) {
            return Err(FreezeTailCacheError::CycleDetected {
                track_id: downstream_id,
            });
        }
        self.sidechain_edges
            .entry(upstream_id)
            .or_default()
            .insert(downstream_id);
        Ok(())
    }

    pub fn remove_sidechain_edge(&mut self, upstream_id: u64, downstream_id: u64) {
        if let Some(targets) = self.sidechain_edges.get_mut(&upstream_id) {
            targets.remove(&downstream_id);
            if targets.is_empty() {
                self.sidechain_edges.remove(&upstream_id);
            }
        }
    }

    fn can_reach(&self, start: u64, target: u64) -> bool {
        let mut seen = BTreeSet::new();
        let mut queue = VecDeque::new();
        seen.insert(start);
        queue.push_back(start);
        while let Some(node) = queue.pop_front() {
            if node == target {
                return true;
            }
            if let Some(nexts) = self.sidechain_edges.get(&node) {
                for next in nexts {
                    if seen.insert(*next) {
                        queue.push_back(*next);
                    }
                }
            }
        }
        false
    }

    pub fn transition_state(
        &mut self,
        track_id: u64,
        next: FreezeLifecycleState,
    ) -> Result<FreezeLifecycleState, FreezeTailCacheError> {
        let entry = self
            .entries
            .get_mut(&track_id)
            .ok_or(FreezeTailCacheError::TrackNotFound { track_id })?;
        if !entry.lifecycle.can_transition_to(next) {
            return Err(FreezeTailCacheError::InvalidTransition {
                track_id,
                from: entry.lifecycle,
                to: next,
            });
        }
        entry.lifecycle = next;
        Ok(entry.lifecycle)
    }

    pub fn commit_freeze(
        &mut self,
        mut record: CacheEntryRecord,
    ) -> Result<CacheBudgetReport, FreezeTailCacheError> {
        validate_sample_rate(record.sample_rate_hz)?;
        validate_channels(record.channels)?;
        if record.size_bytes > self.budget_bytes {
            return Err(FreezeTailCacheError::QuotaExceeded {
                required_bytes: record.size_bytes,
                budget_bytes: self.budget_bytes,
            });
        }
        if let Some(existing) = self.entries.get(&record.track_id)
            && existing.lifecycle == FreezeLifecycleState::Frozen
        {
            return Err(FreezeTailCacheError::AlreadyFrozen {
                track_id: record.track_id,
            });
        }
        self.clock_tick = self.clock_tick.saturating_add(1);
        record.last_access_tick = self.clock_tick;
        record.lifecycle = FreezeLifecycleState::Frozen;
        record.cache_key = record.digest.combined_digest();
        self.entries.insert(record.track_id, record);
        Ok(self.enforce_budget())
    }

    pub fn lookup_valid(
        &mut self,
        track_id: u64,
        current_digest: &TrackDependencyDigest,
        actual_checksum: Option<u64>,
    ) -> Result<InvalidationDecision, FreezeTailCacheError> {
        let decision = {
            let entry = self
                .entries
                .get(&track_id)
                .ok_or(FreezeTailCacheError::CacheEntryNotFound { track_id })?;
            evaluate_invalidation(entry, current_digest, actual_checksum, false)
        };
        self.clock_tick = self.clock_tick.saturating_add(1);
        if let Some(entry) = self.entries.get_mut(&track_id) {
            entry.last_access_tick = self.clock_tick;
            if decision.severity != InvalidationSeverity::None
                && entry.lifecycle == FreezeLifecycleState::Frozen
            {
                entry.lifecycle = FreezeLifecycleState::Stale;
            }
        }
        Ok(decision)
    }

    pub fn invalidate_with_propagation(
        &mut self,
        root_track_id: u64,
    ) -> Result<Vec<u64>, FreezeTailCacheError> {
        if !self.entries.contains_key(&root_track_id) {
            return Err(FreezeTailCacheError::TrackNotFound {
                track_id: root_track_id,
            });
        }
        let affected = propagate_sidechain_invalidation(&[root_track_id], &self.sidechain_edges)?;
        let mut invalidated = Vec::new();
        for tid in affected {
            if let Some(entry) = self.entries.get_mut(&tid)
                && entry.lifecycle == FreezeLifecycleState::Frozen
            {
                entry.lifecycle = FreezeLifecycleState::Stale;
                invalidated.push(tid);
            }
        }
        Ok(invalidated)
    }

    pub fn plan_unfreeze(
        &self,
        track_id: u64,
        policy: UnfreezeSnapshotPolicy,
        current_bypass: &BTreeMap<u16, bool>,
        current_params: &BTreeMap<u16, u64>,
    ) -> Result<UnfreezeRestorePlan, FreezeTailCacheError> {
        let entry = self
            .entries
            .get(&track_id)
            .ok_or(FreezeTailCacheError::CacheEntryNotFound { track_id })?;
        if entry.lifecycle != FreezeLifecycleState::Frozen
            && entry.lifecycle != FreezeLifecycleState::Stale
        {
            return Err(FreezeTailCacheError::NotFrozen { track_id });
        }

        let drift_detected = current_bypass != &entry.saved_insert_bypass
            || current_params != &entry.saved_insert_params;
        if policy == UnfreezeSnapshotPolicy::PromptOnPostFreezeEdits && drift_detected {
            return Err(FreezeTailCacheError::PostFreezeEditRequiresPrompt { track_id });
        }

        let mut preserved_live_slots = BTreeSet::new();
        if policy == UnfreezeSnapshotPolicy::KeepPostFreezeInsertsLive {
            for slot in current_bypass.keys() {
                if !entry.scope.includes_slot(*slot) {
                    preserved_live_slots.insert(*slot);
                }
            }
            for slot in current_params.keys() {
                if !entry.scope.includes_slot(*slot) {
                    preserved_live_slots.insert(*slot);
                }
            }
        }

        let mut restore_bypass_map = entry.saved_insert_bypass.clone();
        let mut restore_param_digests = entry.saved_insert_params.clone();
        for slot in &preserved_live_slots {
            restore_bypass_map.remove(slot);
            restore_param_digests.remove(slot);
        }

        Ok(UnfreezeRestorePlan {
            track_id,
            policy,
            restore_bypass_map,
            restore_param_digests,
            preserved_live_slots,
            released_cache_bytes: entry.size_bytes,
            post_freeze_drift_detected: drift_detected,
        })
    }

    pub fn execute_unfreeze(
        &mut self,
        track_id: u64,
        policy: UnfreezeSnapshotPolicy,
        current_bypass: &BTreeMap<u16, bool>,
        current_params: &BTreeMap<u16, u64>,
    ) -> Result<UnfreezeRestorePlan, FreezeTailCacheError> {
        let plan = self.plan_unfreeze(track_id, policy, current_bypass, current_params)?;
        self.entries.remove(&track_id);
        Ok(plan)
    }

    pub fn set_pinned(&mut self, track_id: u64, pinned: bool) -> Result<(), FreezeTailCacheError> {
        let entry = self
            .entries
            .get_mut(&track_id)
            .ok_or(FreezeTailCacheError::CacheEntryNotFound { track_id })?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn enforce_budget(&mut self) -> CacheBudgetReport {
        let mut used_bytes: u64 = self.entries.values().map(|e| e.size_bytes).sum();
        let mut evicted = Vec::new();
        while used_bytes > self.budget_bytes {
            let candidate = self.pick_eviction_candidate();
            match candidate {
                Some(tid) => {
                    if let Some(removed) = self.entries.remove(&tid) {
                        used_bytes = used_bytes.saturating_sub(removed.size_bytes);
                        evicted.push(tid);
                    }
                }
                None => break,
            }
        }
        let reclaimable_bytes: u64 = self
            .entries
            .values()
            .filter(|e| !e.pinned)
            .map(|e| e.size_bytes)
            .sum();
        let retained_track_ids = self.entries.keys().copied().collect();
        CacheBudgetReport {
            budget_bytes: self.budget_bytes,
            used_bytes,
            reclaimable_bytes,
            evicted_track_ids: evicted,
            retained_track_ids,
            entry_count: self.entries.len(),
        }
    }

    fn pick_eviction_candidate(&self) -> Option<u64> {
        match self.eviction_policy {
            EvictionPolicy::LeastRecentlyUsed => self
                .entries
                .values()
                .min_by_key(|e| (e.last_access_tick, e.track_id))
                .map(|e| e.track_id),
            EvictionPolicy::LargestFootprintFirst => self
                .entries
                .values()
                .max_by_key(|e| (e.size_bytes, u64::MAX - e.last_access_tick))
                .map(|e| e.track_id),
            EvictionPolicy::StaleThenOldest => self
                .entries
                .values()
                .min_by_key(|e| {
                    let stale_rank = u8::from(e.lifecycle != FreezeLifecycleState::Stale);
                    (stale_rank, e.last_access_tick, e.track_id)
                })
                .map(|e| e.track_id),
            EvictionPolicy::PinnedProtectedLru => self
                .entries
                .values()
                .filter(|e| !e.pinned)
                .min_by_key(|e| (e.last_access_tick, e.track_id))
                .map(|e| e.track_id),
        }
    }

    pub fn verify_all_integrity(
        &self,
        actual_checksums: &BTreeMap<u64, u64>,
    ) -> Vec<FreezeTailCacheError> {
        let mut errors = Vec::new();
        for (tid, entry) in &self.entries {
            if !entry.asset_present {
                errors.push(FreezeTailCacheError::CacheEntryNotFound { track_id: *tid });
                continue;
            }
            match actual_checksums.get(tid) {
                Some(actual) if *actual != entry.content_checksum => {
                    errors.push(FreezeTailCacheError::CacheCorrupted {
                        track_id: *tid,
                        expected_hash: entry.content_checksum,
                        actual_hash: *actual,
                    });
                }
                None => {
                    errors.push(FreezeTailCacheError::CacheEntryNotFound { track_id: *tid });
                }
                Some(_) => {}
            }
        }
        errors
    }

    pub fn export_diagnostics(&self) -> CacheDiagnosticsSnapshot {
        let mut used_bytes = 0_u64;
        let mut pinned_bytes = 0_u64;
        let mut frozen_count = 0_usize;
        let mut stale_count = 0_usize;
        let mut missing_asset_count = 0_usize;
        let mut track_states = BTreeMap::new();
        for (tid, entry) in &self.entries {
            used_bytes = used_bytes.saturating_add(entry.size_bytes);
            if entry.pinned {
                pinned_bytes = pinned_bytes.saturating_add(entry.size_bytes);
            }
            if entry.lifecycle == FreezeLifecycleState::Frozen {
                frozen_count += 1;
            } else if entry.lifecycle == FreezeLifecycleState::Stale {
                stale_count += 1;
            }
            if !entry.asset_present {
                missing_asset_count += 1;
            }
            track_states.insert(*tid, entry.lifecycle);
        }
        CacheDiagnosticsSnapshot {
            schema_version: self.schema_version,
            budget_bytes: self.budget_bytes,
            used_bytes,
            pinned_bytes,
            frozen_count,
            stale_count,
            missing_asset_count,
            total_entries: self.entries.len(),
            track_states,
        }
    }
}
