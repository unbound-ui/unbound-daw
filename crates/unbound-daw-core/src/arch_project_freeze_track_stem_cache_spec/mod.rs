use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const MIN_ALLOWED_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_ALLOWED_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_ALLOWED_CHANNELS: u16 = 64;
const MIN_PAN_PERMILLE: i32 = -1_000;
const MAX_PAN_PERMILLE: i32 = 1_000;
const MIN_THRESHOLD_CDBFS: i32 = -12_000;
const MAX_THRESHOLD_CDBFS: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeLifecycleState {
    Active,
    Freezing,
    Frozen,
    Unfreezing,
    Invalidated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidCachePath {
        path: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: u16,
    },
    InvalidFrameCount {
        frame_count: u64,
    },
    InvalidByteLength {
        byte_length: u64,
    },
    InvalidPan {
        pan_permille: i32,
    },
    InvalidStateTransition {
        from: FreezeLifecycleState,
        to: FreezeLifecycleState,
    },
    DigestHashMismatch {
        expected: u64,
        actual: u64,
    },
    DigestByteLengthMismatch {
        expected: u64,
        actual: u64,
    },
    DigestSampleRateMismatch {
        expected: u32,
        actual: u32,
    },
    DigestChannelCountMismatch {
        expected: u16,
        actual: u16,
    },
    DigestFrameCountMismatch {
        expected: u64,
        actual: u64,
    },
    DuplicatePluginSlotIndex {
        slot_index: u32,
    },
    UnsortedAutomationLane {
        lane_id: String,
        previous_tick: u64,
        current_tick: u64,
    },
    SnapshotFingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    UnfreezeStateNotAllowed {
        state: FreezeLifecycleState,
    },
    InvalidTailPolicy {
        reason: &'static str,
    },
    TailTruncatedAbruptly {
        peak_cdbfs: i32,
        threshold_cdbfs: i32,
        available_extension_frames: u64,
    },
    DuplicateTrackRegistration {
        track_id: String,
    },
    CacheKeyCollision {
        cache_key: String,
        existing_track_id: String,
        new_track_id: String,
    },
    TrackNotRegistered {
        track_id: String,
    },
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {} 不能为空", field)
            }
            Self::InvalidCachePath { path } => {
                write!(f, "缓存路径非法或存在越界风险: {}", path)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率超出允许范围: {} Hz", sample_rate_hz)
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "声道数超出允许范围: {}", channel_count)
            }
            Self::InvalidFrameCount { frame_count } => {
                write!(f, "帧数非法: {}", frame_count)
            }
            Self::InvalidByteLength { byte_length } => {
                write!(f, "缓存字节长度非法: {}", byte_length)
            }
            Self::InvalidPan { pan_permille } => {
                write!(f, "声像千分比超出范围 [-1000, 1000]: {}", pan_permille)
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法冻结状态转移: {:?} -> {:?}", from, to)
            }
            Self::DigestHashMismatch { expected, actual } => {
                write!(
                    f,
                    "缓存文件哈希校验失败，期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::DigestByteLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "缓存文件字节长度不匹配，期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::DigestSampleRateMismatch { expected, actual } => {
                write!(
                    f,
                    "缓存文件采样率不匹配，期望 {} Hz，实际 {} Hz",
                    expected, actual
                )
            }
            Self::DigestChannelCountMismatch { expected, actual } => {
                write!(
                    f,
                    "缓存文件声道数不匹配，期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::DigestFrameCountMismatch { expected, actual } => {
                write!(f, "缓存文件帧数不匹配，期望 {}，实际 {}", expected, actual)
            }
            Self::DuplicatePluginSlotIndex { slot_index } => {
                write!(f, "插件槽位序号重复: {}", slot_index)
            }
            Self::UnsortedAutomationLane {
                lane_id,
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "自动化包络 {} 未按时间升序排列: {} > {}",
                    lane_id, previous_tick, current_tick
                )
            }
            Self::SnapshotFingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "解冻快照指纹不一致，期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::UnfreezeStateNotAllowed { state } => {
                write!(f, "当前状态不允许执行解冻恢复: {:?}", state)
            }
            Self::InvalidTailPolicy { reason } => {
                write!(f, "尾音保护策略非法: {}", reason)
            }
            Self::TailTruncatedAbruptly {
                peak_cdbfs,
                threshold_cdbfs,
                available_extension_frames,
            } => {
                write!(
                    f,
                    "检测到尾音被提前截断，当前峰值 {} cDBFS 高于阈值 {} cDBFS，仅延伸 {} 帧",
                    peak_cdbfs, threshold_cdbfs, available_extension_frames
                )
            }
            Self::DuplicateTrackRegistration { track_id } => {
                write!(f, "音轨已处于冻结登记中: {}", track_id)
            }
            Self::CacheKeyCollision {
                cache_key,
                existing_track_id,
                new_track_id,
            } => {
                write!(
                    f,
                    "缓存键冲突 {}，已被音轨 {} 占用，无法分配给 {}",
                    cache_key, existing_track_id, new_track_id
                )
            }
            Self::TrackNotRegistered { track_id } => {
                write!(f, "未找到已登记的冻结音轨: {}", track_id)
            }
        }
    }
}

impl std::error::Error for FreezeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StemCacheDigest {
    pub content_hash_fnv64: u64,
    pub byte_length: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frame_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemCacheEntry {
    pub track_id: String,
    pub cache_key: String,
    pub relative_path: String,
    pub digest: StemCacheDigest,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheIntegrityReport {
    pub verified_hash_fnv64: u64,
    pub verified_byte_length: u64,
    pub verified_frame_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPluginSlot {
    pub slot_index: u32,
    pub plugin_id: String,
    pub bypassed: bool,
    pub preset_hash: u64,
    pub state_blob_hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackAutomationPoint {
    pub tick: u64,
    pub value_permille: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFreezeSnapshot {
    pub track_id: String,
    pub revision: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub fader_gain_mdbfs: i32,
    pub pan_permille: i32,
    pub muted: bool,
    pub soloed: bool,
    pub plugin_slots: Vec<TrackPluginSlot>,
    pub automation_lanes: BTreeMap<String, Vec<TrackAutomationPoint>>,
    pub sends_mdbfs: BTreeMap<String, i32>,
    pub snapshot_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfreezeRestorePlan {
    pub track_id: String,
    pub target_revision: u64,
    pub fader_gain_mdbfs: i32,
    pub pan_permille: i32,
    pub muted: bool,
    pub soloed: bool,
    pub ordered_plugins: Vec<TrackPluginSlot>,
    pub automation_lanes: BTreeMap<String, Vec<TrackAutomationPoint>>,
    pub sends_mdbfs: BTreeMap<String, i32>,
    pub used_invalidated_fallback: bool,
    pub verified_fingerprint: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailProtectionPolicy {
    pub sample_rate_hz: u32,
    pub silence_threshold_cdbfs: i32,
    pub min_tail_hold_frames: u64,
    pub max_tail_extension_frames: u64,
    pub fade_out_guard_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailProtectionMode {
    NoTailNeeded,
    NaturalDecayComplete,
    ClampedWithFadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailProtectionDecision {
    pub mode: TailProtectionMode,
    pub recommended_end_frame: u64,
    pub extension_frames: u64,
    pub fade_out_frames: u64,
    pub truncated_warning: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FreezeCacheRegistry {
    entries: BTreeMap<String, StemCacheEntry>,
    snapshots: BTreeMap<String, TrackFreezeSnapshot>,
    states: BTreeMap<String, FreezeLifecycleState>,
    key_to_track: BTreeMap<String, String>,
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

fn feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME_64);
    }
}

fn feed_u32(hash: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME_64);
    }
}

fn feed_i32(hash: &mut u64, value: i32) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME_64);
    }
}

fn feed_bytes(hash: &mut u64, bytes: &[u8]) {
    feed_u64(hash, bytes.len() as u64);
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME_64);
    }
}

fn validate_non_empty(value: &str, field: &'static str) -> Result<(), FreezeSpecError> {
    if value.trim().is_empty() {
        return Err(FreezeSpecError::EmptyIdentifier { field });
    }
    Ok(())
}

pub fn validate_relative_cache_path(path: &str) -> Result<(), FreezeSpecError> {
    if path.trim().is_empty() || path.contains('\0') {
        return Err(FreezeSpecError::InvalidCachePath {
            path: path.to_owned(),
        });
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(FreezeSpecError::InvalidCachePath {
            path: path.to_owned(),
        });
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return Err(FreezeSpecError::InvalidCachePath {
            path: path.to_owned(),
        });
    }
    for segment in path.split(['/', '\\']) {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(FreezeSpecError::InvalidCachePath {
                path: path.to_owned(),
            });
        }
    }
    Ok(())
}

pub fn validate_digest_metadata(digest: &StemCacheDigest) -> Result<(), FreezeSpecError> {
    if !(MIN_ALLOWED_SAMPLE_RATE_HZ..=MAX_ALLOWED_SAMPLE_RATE_HZ).contains(&digest.sample_rate_hz) {
        return Err(FreezeSpecError::InvalidSampleRate {
            sample_rate_hz: digest.sample_rate_hz,
        });
    }
    if digest.channel_count == 0 || digest.channel_count > MAX_ALLOWED_CHANNELS {
        return Err(FreezeSpecError::InvalidChannelCount {
            channel_count: digest.channel_count,
        });
    }
    if digest.frame_count == 0 {
        return Err(FreezeSpecError::InvalidFrameCount {
            frame_count: digest.frame_count,
        });
    }
    if digest.byte_length == 0 {
        return Err(FreezeSpecError::InvalidByteLength {
            byte_length: digest.byte_length,
        });
    }
    Ok(())
}

pub fn verify_cache_entry_integrity(
    entry: &StemCacheEntry,
    actual: &StemCacheDigest,
) -> Result<CacheIntegrityReport, FreezeSpecError> {
    validate_non_empty(&entry.track_id, "track_id")?;
    validate_non_empty(&entry.cache_key, "cache_key")?;
    validate_relative_cache_path(&entry.relative_path)?;
    validate_digest_metadata(&entry.digest)?;
    validate_digest_metadata(actual)?;

    if entry.digest.content_hash_fnv64 != actual.content_hash_fnv64 {
        return Err(FreezeSpecError::DigestHashMismatch {
            expected: entry.digest.content_hash_fnv64,
            actual: actual.content_hash_fnv64,
        });
    }
    if entry.digest.byte_length != actual.byte_length {
        return Err(FreezeSpecError::DigestByteLengthMismatch {
            expected: entry.digest.byte_length,
            actual: actual.byte_length,
        });
    }
    if entry.digest.sample_rate_hz != actual.sample_rate_hz {
        return Err(FreezeSpecError::DigestSampleRateMismatch {
            expected: entry.digest.sample_rate_hz,
            actual: actual.sample_rate_hz,
        });
    }
    if entry.digest.channel_count != actual.channel_count {
        return Err(FreezeSpecError::DigestChannelCountMismatch {
            expected: entry.digest.channel_count,
            actual: actual.channel_count,
        });
    }
    if entry.digest.frame_count != actual.frame_count {
        return Err(FreezeSpecError::DigestFrameCountMismatch {
            expected: entry.digest.frame_count,
            actual: actual.frame_count,
        });
    }

    Ok(CacheIntegrityReport {
        verified_hash_fnv64: actual.content_hash_fnv64,
        verified_byte_length: actual.byte_length,
        verified_frame_count: actual.frame_count,
    })
}

pub fn verify_cache_payload_bytes(
    entry: &StemCacheEntry,
    payload_bytes: &[u8],
    actual_sample_rate_hz: u32,
    actual_channel_count: u16,
    actual_frame_count: u64,
) -> Result<CacheIntegrityReport, FreezeSpecError> {
    let actual_digest = StemCacheDigest {
        content_hash_fnv64: compute_fnv1a_64(payload_bytes),
        byte_length: payload_bytes.len() as u64,
        sample_rate_hz: actual_sample_rate_hz,
        channel_count: actual_channel_count,
        frame_count: actual_frame_count,
    };
    verify_cache_entry_integrity(entry, &actual_digest)
}

pub fn validate_state_transition(
    from: FreezeLifecycleState,
    to: FreezeLifecycleState,
) -> Result<(), FreezeSpecError> {
    let allowed = matches!(
        (from, to),
        (FreezeLifecycleState::Active, FreezeLifecycleState::Freezing)
            | (FreezeLifecycleState::Freezing, FreezeLifecycleState::Frozen)
            | (FreezeLifecycleState::Freezing, FreezeLifecycleState::Active)
            | (
                FreezeLifecycleState::Frozen,
                FreezeLifecycleState::Unfreezing
            )
            | (
                FreezeLifecycleState::Frozen,
                FreezeLifecycleState::Invalidated
            )
            | (
                FreezeLifecycleState::Invalidated,
                FreezeLifecycleState::Unfreezing
            )
            | (
                FreezeLifecycleState::Invalidated,
                FreezeLifecycleState::Freezing
            )
            | (
                FreezeLifecycleState::Unfreezing,
                FreezeLifecycleState::Active
            )
    );
    if !allowed {
        return Err(FreezeSpecError::InvalidStateTransition { from, to });
    }
    Ok(())
}

pub fn compute_snapshot_fingerprint(snapshot: &TrackFreezeSnapshot) -> u64 {
    let mut hash = FNV_OFFSET_BASIS_64;
    feed_bytes(&mut hash, snapshot.track_id.as_bytes());
    feed_u64(&mut hash, snapshot.revision);
    feed_u32(&mut hash, snapshot.sample_rate_hz);
    feed_u32(&mut hash, u32::from(snapshot.channel_count));
    feed_i32(&mut hash, snapshot.fader_gain_mdbfs);
    feed_i32(&mut hash, snapshot.pan_permille);
    feed_u32(&mut hash, u32::from(snapshot.muted));
    feed_u32(&mut hash, u32::from(snapshot.soloed));

    let mut ordered_slots: Vec<&TrackPluginSlot> = snapshot.plugin_slots.iter().collect();
    ordered_slots.sort_by_key(|slot| slot.slot_index);
    feed_u64(&mut hash, ordered_slots.len() as u64);
    for slot in ordered_slots {
        feed_u32(&mut hash, slot.slot_index);
        feed_bytes(&mut hash, slot.plugin_id.as_bytes());
        feed_u32(&mut hash, u32::from(slot.bypassed));
        feed_u64(&mut hash, slot.preset_hash);
        feed_u64(&mut hash, slot.state_blob_hash);
    }

    feed_u64(&mut hash, snapshot.automation_lanes.len() as u64);
    for (lane_id, points) in &snapshot.automation_lanes {
        feed_bytes(&mut hash, lane_id.as_bytes());
        feed_u64(&mut hash, points.len() as u64);
        for point in points {
            feed_u64(&mut hash, point.tick);
            feed_i32(&mut hash, point.value_permille);
        }
    }

    feed_u64(&mut hash, snapshot.sends_mdbfs.len() as u64);
    for (bus_id, gain_mdbfs) in &snapshot.sends_mdbfs {
        feed_bytes(&mut hash, bus_id.as_bytes());
        feed_i32(&mut hash, *gain_mdbfs);
    }

    hash
}

pub fn validate_snapshot(snapshot: &TrackFreezeSnapshot) -> Result<(), FreezeSpecError> {
    validate_non_empty(&snapshot.track_id, "track_id")?;
    if !(MIN_ALLOWED_SAMPLE_RATE_HZ..=MAX_ALLOWED_SAMPLE_RATE_HZ).contains(&snapshot.sample_rate_hz)
    {
        return Err(FreezeSpecError::InvalidSampleRate {
            sample_rate_hz: snapshot.sample_rate_hz,
        });
    }
    if snapshot.channel_count == 0 || snapshot.channel_count > MAX_ALLOWED_CHANNELS {
        return Err(FreezeSpecError::InvalidChannelCount {
            channel_count: snapshot.channel_count,
        });
    }
    if !(MIN_PAN_PERMILLE..=MAX_PAN_PERMILLE).contains(&snapshot.pan_permille) {
        return Err(FreezeSpecError::InvalidPan {
            pan_permille: snapshot.pan_permille,
        });
    }

    let mut seen_slots = BTreeSet::new();
    for slot in &snapshot.plugin_slots {
        validate_non_empty(&slot.plugin_id, "plugin_id")?;
        if !seen_slots.insert(slot.slot_index) {
            return Err(FreezeSpecError::DuplicatePluginSlotIndex {
                slot_index: slot.slot_index,
            });
        }
    }

    for (lane_id, points) in &snapshot.automation_lanes {
        validate_non_empty(lane_id, "lane_id")?;
        let mut previous_tick: Option<u64> = None;
        for point in points {
            if let Some(prev) = previous_tick
                && point.tick < prev
            {
                return Err(FreezeSpecError::UnsortedAutomationLane {
                    lane_id: lane_id.clone(),
                    previous_tick: prev,
                    current_tick: point.tick,
                });
            }
            previous_tick = Some(point.tick);
        }
    }

    for bus_id in snapshot.sends_mdbfs.keys() {
        validate_non_empty(bus_id, "bus_id")?;
    }

    let computed = compute_snapshot_fingerprint(snapshot);
    if computed != snapshot.snapshot_fingerprint {
        return Err(FreezeSpecError::SnapshotFingerprintMismatch {
            expected: snapshot.snapshot_fingerprint,
            actual: computed,
        });
    }

    Ok(())
}

pub fn build_unfreeze_restore_plan(
    snapshot: &TrackFreezeSnapshot,
    current_state: FreezeLifecycleState,
    allow_invalidated_fallback: bool,
) -> Result<UnfreezeRestorePlan, FreezeSpecError> {
    let used_invalidated_fallback = match current_state {
        FreezeLifecycleState::Frozen => false,
        FreezeLifecycleState::Invalidated if allow_invalidated_fallback => true,
        _ => {
            return Err(FreezeSpecError::UnfreezeStateNotAllowed {
                state: current_state,
            });
        }
    };

    validate_snapshot(snapshot)?;

    let mut ordered_plugins = snapshot.plugin_slots.clone();
    ordered_plugins.sort_by_key(|slot| slot.slot_index);

    Ok(UnfreezeRestorePlan {
        track_id: snapshot.track_id.clone(),
        target_revision: snapshot.revision,
        fader_gain_mdbfs: snapshot.fader_gain_mdbfs,
        pan_permille: snapshot.pan_permille,
        muted: snapshot.muted,
        soloed: snapshot.soloed,
        ordered_plugins,
        automation_lanes: snapshot.automation_lanes.clone(),
        sends_mdbfs: snapshot.sends_mdbfs.clone(),
        used_invalidated_fallback,
        verified_fingerprint: snapshot.snapshot_fingerprint,
    })
}

pub fn validate_tail_policy(policy: &TailProtectionPolicy) -> Result<(), FreezeSpecError> {
    if !(MIN_ALLOWED_SAMPLE_RATE_HZ..=MAX_ALLOWED_SAMPLE_RATE_HZ).contains(&policy.sample_rate_hz) {
        return Err(FreezeSpecError::InvalidSampleRate {
            sample_rate_hz: policy.sample_rate_hz,
        });
    }
    if !(MIN_THRESHOLD_CDBFS..=MAX_THRESHOLD_CDBFS).contains(&policy.silence_threshold_cdbfs) {
        return Err(FreezeSpecError::InvalidTailPolicy {
            reason: "静音阈值必须位于 [-12000, 0] cDBFS",
        });
    }
    if policy.min_tail_hold_frames == 0 {
        return Err(FreezeSpecError::InvalidTailPolicy {
            reason: "静音保持帧数必须大于零",
        });
    }
    if policy.max_tail_extension_frames < policy.min_tail_hold_frames {
        return Err(FreezeSpecError::InvalidTailPolicy {
            reason: "最大尾音延伸帧数不能小于静音保持帧数",
        });
    }
    if policy.fade_out_guard_frames > policy.max_tail_extension_frames {
        return Err(FreezeSpecError::InvalidTailPolicy {
            reason: "淡出保护帧数不能超过最大尾音延伸帧数",
        });
    }
    Ok(())
}

pub fn evaluate_tail_protection(
    policy: &TailProtectionPolicy,
    content_end_frame: u64,
    block_frames: u64,
    rendered_tail_levels_cdbfs: &[i32],
) -> Result<TailProtectionDecision, FreezeSpecError> {
    validate_tail_policy(policy)?;
    if block_frames == 0 {
        return Err(FreezeSpecError::InvalidTailPolicy {
            reason: "尾音分析块帧数必须大于零",
        });
    }

    if rendered_tail_levels_cdbfs.is_empty() {
        return Ok(TailProtectionDecision {
            mode: TailProtectionMode::NoTailNeeded,
            recommended_end_frame: content_end_frame,
            extension_frames: 0,
            fade_out_frames: 0,
            truncated_warning: false,
        });
    }

    let mut consecutive_quiet_frames: u64 = 0;
    let mut scanned_frames: u64 = 0;
    let mut last_peak_cdbfs = MIN_THRESHOLD_CDBFS;

    for level in rendered_tail_levels_cdbfs {
        last_peak_cdbfs = *level;
        scanned_frames = scanned_frames.saturating_add(block_frames);

        if *level <= policy.silence_threshold_cdbfs {
            consecutive_quiet_frames = consecutive_quiet_frames.saturating_add(block_frames);
            if consecutive_quiet_frames >= policy.min_tail_hold_frames {
                let capped_extension = scanned_frames.min(policy.max_tail_extension_frames);
                return Ok(TailProtectionDecision {
                    mode: TailProtectionMode::NaturalDecayComplete,
                    recommended_end_frame: content_end_frame.saturating_add(capped_extension),
                    extension_frames: capped_extension,
                    fade_out_frames: 0,
                    truncated_warning: false,
                });
            }
        } else {
            consecutive_quiet_frames = 0;
        }

        if scanned_frames >= policy.max_tail_extension_frames {
            return Ok(TailProtectionDecision {
                mode: TailProtectionMode::ClampedWithFadeOut,
                recommended_end_frame: content_end_frame
                    .saturating_add(policy.max_tail_extension_frames),
                extension_frames: policy.max_tail_extension_frames,
                fade_out_frames: policy.fade_out_guard_frames,
                truncated_warning: true,
            });
        }
    }

    if last_peak_cdbfs > policy.silence_threshold_cdbfs {
        return Err(FreezeSpecError::TailTruncatedAbruptly {
            peak_cdbfs: last_peak_cdbfs,
            threshold_cdbfs: policy.silence_threshold_cdbfs,
            available_extension_frames: scanned_frames,
        });
    }

    Ok(TailProtectionDecision {
        mode: TailProtectionMode::NaturalDecayComplete,
        recommended_end_frame: content_end_frame.saturating_add(scanned_frames),
        extension_frames: scanned_frames,
        fade_out_frames: 0,
        truncated_warning: false,
    })
}

impl FreezeCacheRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_frozen_track(
        &mut self,
        entry: StemCacheEntry,
        snapshot: TrackFreezeSnapshot,
    ) -> Result<(), FreezeSpecError> {
        validate_non_empty(&entry.track_id, "track_id")?;
        validate_non_empty(&entry.cache_key, "cache_key")?;
        validate_relative_cache_path(&entry.relative_path)?;
        validate_digest_metadata(&entry.digest)?;
        validate_snapshot(&snapshot)?;

        if self.entries.contains_key(&entry.track_id) {
            return Err(FreezeSpecError::DuplicateTrackRegistration {
                track_id: entry.track_id,
            });
        }
        if let Some(existing_track_id) = self.key_to_track.get(&entry.cache_key) {
            return Err(FreezeSpecError::CacheKeyCollision {
                cache_key: entry.cache_key,
                existing_track_id: existing_track_id.clone(),
                new_track_id: entry.track_id,
            });
        }

        let track_id = entry.track_id.clone();
        self.key_to_track
            .insert(entry.cache_key.clone(), track_id.clone());
        self.entries.insert(track_id.clone(), entry);
        self.snapshots.insert(track_id.clone(), snapshot);
        self.states.insert(track_id, FreezeLifecycleState::Frozen);
        Ok(())
    }

    pub fn mark_invalidated(&mut self, track_id: &str) -> Result<(), FreezeSpecError> {
        let state =
            self.states
                .get_mut(track_id)
                .ok_or_else(|| FreezeSpecError::TrackNotRegistered {
                    track_id: track_id.to_owned(),
                })?;
        validate_state_transition(*state, FreezeLifecycleState::Invalidated)?;
        *state = FreezeLifecycleState::Invalidated;
        Ok(())
    }

    pub fn collect_orphaned_cache_keys(
        &self,
        existing_disk_keys: &BTreeSet<String>,
    ) -> Vec<String> {
        existing_disk_keys
            .iter()
            .filter(|key| !self.key_to_track.contains_key(*key))
            .cloned()
            .collect()
    }

    pub fn unregister_and_plan_unfreeze(
        &mut self,
        track_id: &str,
        allow_invalidated_fallback: bool,
    ) -> Result<UnfreezeRestorePlan, FreezeSpecError> {
        let current_state = self.states.get(track_id).copied().ok_or_else(|| {
            FreezeSpecError::TrackNotRegistered {
                track_id: track_id.to_owned(),
            }
        })?;
        let snapshot =
            self.snapshots
                .get(track_id)
                .ok_or_else(|| FreezeSpecError::TrackNotRegistered {
                    track_id: track_id.to_owned(),
                })?;
        let plan =
            build_unfreeze_restore_plan(snapshot, current_state, allow_invalidated_fallback)?;

        if let Some(removed_entry) = self.entries.remove(track_id) {
            self.key_to_track.remove(&removed_entry.cache_key);
        }
        self.snapshots.remove(track_id);
        self.states.remove(track_id);

        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
