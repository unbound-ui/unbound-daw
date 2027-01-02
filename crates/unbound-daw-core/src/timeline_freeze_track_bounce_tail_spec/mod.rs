use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_TAIL_MS: u32 = 30_000;
const HARD_MAX_TAIL_MS: u32 = 300_000;
const DEFAULT_SILENCE_THRESHOLD_DBFS: f64 = -72.0;
const MIN_SILENCE_THRESHOLD_DBFS: f64 = -144.0;
const MAX_SILENCE_THRESHOLD_DBFS: f64 = -24.0;
const DEFAULT_SILENCE_HOLD_MS: u32 = 250;
const MAX_SILENCE_HOLD_MS: u32 = 30_000;
const MAX_CHANNELS: u16 = 64;
const MAX_EFFECTS_PER_TRACK: usize = 64;
const MAX_RELATIVE_PATH_LEN: usize = 260;
const SHA256_HEX_LEN: usize = 64;
const FNV1A_64_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FreezeTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FreezeBounceAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InsertEffectId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct FreezePolicyConfig {
    pub max_tail_ms: u32,
    pub min_tail_ms: u32,
    pub default_silence_threshold_dbfs: f64,
    pub min_silence_hold_ms: u32,
    pub allowed_sample_rates: BTreeSet<u32>,
    pub allowed_bit_depths: BTreeSet<u16>,
    pub require_canonical_relative_path: bool,
    pub require_checksum_on_lock: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TailDetectionMode {
    FixedDurationMs(u32),
    AutoSilenceThreshold {
        threshold_dbfs: f64,
        hold_ms: u32,
        max_tail_ms: u32,
    },
    HybridMinFloor {
        floor_ms: u32,
        threshold_dbfs: f64,
        hold_ms: u32,
        max_tail_ms: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectTailHint {
    pub effect_id: InsertEffectId,
    pub plugin_name: String,
    pub is_bypassed: bool,
    pub reported_tail_ms: u32,
    pub is_infinite_tail: bool,
    pub has_sidechain_input: bool,
    pub latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackFreezeRequest {
    pub track_id: FreezeTrackId,
    pub track_name: String,
    pub is_frozen: bool,
    pub is_locked: bool,
    pub is_record_armed: bool,
    pub content_start_frames: u64,
    pub content_end_frames: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub tail_mode: TailDetectionMode,
    pub effects: Vec<EffectTailHint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailCalculationResult {
    pub effective_tail_ms: u32,
    pub effective_tail_frames: u64,
    pub content_duration_frames: u64,
    pub total_bounce_frames: u64,
    pub longest_effect_tail_ms: u32,
    pub total_latency_samples: u64,
    pub has_infinite_tail_effect: bool,
    pub has_sidechain_dependency: bool,
    pub capped_by_max_tail: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiskReferenceState {
    Unlocked,
    ReadLocked,
    WriteStaged,
    PinnedArchive,
    Orphaned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeDiskReference {
    pub asset_id: FreezeBounceAssetId,
    pub track_id: FreezeTrackId,
    pub relative_path: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub frame_count: u64,
    pub file_size_bytes: u64,
    pub checksum_hex: String,
    pub ref_count: u32,
    pub lock_state: DiskReferenceState,
    pub lock_holder_token: Option<String>,
    pub expected_tail_frames: u64,
    pub content_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnfreezeAction {
    KeepCacheFile,
    ReleaseAndDeleteIfZeroRef,
    ArchiveBeforeRelease,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskLockTransitionPlan {
    pub asset_id: FreezeBounceAssetId,
    pub previous_state: DiskReferenceState,
    pub next_state: DiskReferenceState,
    pub new_ref_count: u32,
    pub should_delete_disk_file: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeAuditReport {
    pub total_tracks_checked: usize,
    pub total_assets_checked: usize,
    pub locked_asset_count: usize,
    pub orphaned_asset_count: usize,
    pub total_disk_bytes: u64,
    pub tracks_by_id: BTreeMap<FreezeTrackId, TailCalculationResult>,
    pub assets_by_track: BTreeMap<FreezeTrackId, BTreeSet<FreezeBounceAssetId>>,
    pub active_lock_tokens: BTreeSet<String>,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeTailSpecError {
    InvalidPolicyRange(String),
    EmptyAllowedFormatSet(String),
    TrackAlreadyFrozen(FreezeTrackId),
    TrackLocked(FreezeTrackId),
    TrackRecordArmed(FreezeTrackId),
    EmptyTrackName(FreezeTrackId),
    InvalidContentRange {
        start: u64,
        end: u64,
    },
    UnsupportedSampleRate(u32),
    UnsupportedBitDepth(u16),
    InvalidChannelCount(u16),
    InvalidTailDuration(u32),
    InvalidSilenceThreshold,
    InvalidSilenceHold(u32),
    TooManyEffects(usize),
    DuplicateEffectId(InsertEffectId),
    EmptyEffectName(InsertEffectId),
    DuplicateTrackId(FreezeTrackId),
    DuplicateAssetId(FreezeBounceAssetId),
    EmptyAssetPath(FreezeBounceAssetId),
    InvalidAssetPath(String),
    InvalidChecksum(String),
    MissingChecksumOnLock(FreezeBounceAssetId),
    FrameOverflow,
    ByteSizeOverflow,
    InsufficientFileSize {
        expected_min: u64,
        actual: u64,
    },
    FrameCountMismatch {
        content_plus_tail: u64,
        actual: u64,
    },
    EmptyLockToken,
    LockAlreadyHeld {
        asset_id: FreezeBounceAssetId,
        holder: String,
    },
    LockTokenMismatch {
        asset_id: FreezeBounceAssetId,
    },
    InvalidStateTransition {
        from: DiskReferenceState,
        to: DiskReferenceState,
    },
    RefCountUnderflow(FreezeBounceAssetId),
    RefCountOverflow(FreezeBounceAssetId),
    InvalidEnvelopeHop,
    NonFiniteEnvelopeValue,
    EmptyEnvelopeData,
}

impl FreezeTailSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicyRange(detail) => format!("冻结策略参数区间无效：{detail}"),
            Self::EmptyAllowedFormatSet(kind) => format!("允许的格式集合不能为空：{kind}"),
            Self::TrackAlreadyFrozen(id) => format!("轨道 {} 已处于冻结状态，无法重复冻结", id.0),
            Self::TrackLocked(id) => format!("轨道 {} 已锁定，禁止执行冻结操作", id.0),
            Self::TrackRecordArmed(id) => {
                format!("轨道 {} 正处于录音预备状态，请先解除武装后再冻结", id.0)
            }
            Self::EmptyTrackName(id) => format!("轨道 {} 名称不能为空", id.0),
            Self::InvalidContentRange { start, end } => {
                format!("轨道有效内容帧区间无效：起始 {start} 必须小于结束 {end}")
            }
            Self::UnsupportedSampleRate(rate) => format!("不支持的冻结采样率：{rate} Hz"),
            Self::UnsupportedBitDepth(depth) => format!("不支持的冻结位深：{depth} bit"),
            Self::InvalidChannelCount(ch) => {
                format!("声道数无效：{ch}，允许范围为 1 至 {MAX_CHANNELS}")
            }
            Self::InvalidTailDuration(ms) => format!("尾音衰减时长无效：{ms} 毫秒"),
            Self::InvalidSilenceThreshold => {
                format!(
                    "静音检测阈值无效，必须为有限数值且位于 {MIN_SILENCE_THRESHOLD_DBFS} 至 {MAX_SILENCE_THRESHOLD_DBFS} dBFS"
                )
            }
            Self::InvalidSilenceHold(ms) => format!("静音保持窗口无效：{ms} 毫秒"),
            Self::TooManyEffects(count) => {
                format!("单轨效果器数量超限：{count}，最大允许 {MAX_EFFECTS_PER_TRACK}")
            }
            Self::DuplicateEffectId(id) => format!("存在重复的插入效果器编号：{}", id.0),
            Self::EmptyEffectName(id) => format!("插入效果器 {} 名称不能为空", id.0),
            Self::DuplicateTrackId(id) => format!("审计快照中存在重复轨道编号：{}", id.0),
            Self::DuplicateAssetId(id) => format!("审计快照中存在重复冻结资产编号：{}", id.0),
            Self::EmptyAssetPath(id) => format!("冻结资产 {} 的相对磁盘路径不能为空", id.0),
            Self::InvalidAssetPath(path) => format!("冻结资产磁盘路径不规范或存在越界风险：{path}"),
            Self::InvalidChecksum(value) => {
                format!("冻结资产校验和格式无效（需为 16 或 64 位十六进制）：{value}")
            }
            Self::MissingChecksumOnLock(id) => {
                format!("冻结资产 {} 在加锁前必须提供有效校验和", id.0)
            }
            Self::FrameOverflow => "音频帧数量计算发生整数溢出".to_string(),
            Self::ByteSizeOverflow => "音频文件字节大小计算发生整数溢出".to_string(),
            Self::InsufficientFileSize {
                expected_min,
                actual,
            } => {
                format!("冻结缓存文件体积不足：至少需要 {expected_min} 字节，实际 {actual} 字节")
            }
            Self::FrameCountMismatch {
                content_plus_tail,
                actual,
            } => {
                format!(
                    "冻结缓存帧数与内容加尾音之和不匹配：期望 {content_plus_tail} 帧，实际 {actual} 帧"
                )
            }
            Self::EmptyLockToken => "磁盘引用锁持有令牌不能为空".to_string(),
            Self::LockAlreadyHeld { asset_id, holder } => {
                format!(
                    "冻结资产 {} 已被令牌“{holder}”锁定，无法重复获取锁",
                    asset_id.0
                )
            }
            Self::LockTokenMismatch { asset_id } => {
                format!("冻结资产 {} 的释放令牌与当前锁持有者不匹配", asset_id.0)
            }
            Self::InvalidStateTransition { from, to } => {
                format!(
                    "不允许的磁盘引用状态转移：{} -> {}",
                    state_label_zh(*from),
                    state_label_zh(*to)
                )
            }
            Self::RefCountUnderflow(id) => {
                format!("冻结资产 {} 引用计数已归零，无法继续释放", id.0)
            }
            Self::RefCountOverflow(id) => format!("冻结资产 {} 引用计数发生整数溢出", id.0),
            Self::InvalidEnvelopeHop => "包络检测步长帧数必须大于零".to_string(),
            Self::NonFiniteEnvelopeValue => {
                "包络电平序列包含非有限数值（NaN 或无穷大）".to_string()
            }
            Self::EmptyEnvelopeData => "自动尾音检测包络序列不能为空".to_string(),
        }
    }
}

impl fmt::Display for FreezeTailSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for FreezeTailSpecError {}

pub fn state_label_zh(state: DiskReferenceState) -> &'static str {
    match state {
        DiskReferenceState::Unlocked => "未锁定",
        DiskReferenceState::ReadLocked => "只读锁定",
        DiskReferenceState::WriteStaged => "写入暂存",
        DiskReferenceState::PinnedArchive => "固定归档",
        DiskReferenceState::Orphaned => "孤立待清理",
    }
}

pub fn default_policy_config() -> FreezePolicyConfig {
    let mut allowed_sample_rates = BTreeSet::new();
    allowed_sample_rates.insert(44_100);
    allowed_sample_rates.insert(48_000);
    allowed_sample_rates.insert(88_200);
    allowed_sample_rates.insert(96_000);
    allowed_sample_rates.insert(176_400);
    allowed_sample_rates.insert(192_000);

    let mut allowed_bit_depths = BTreeSet::new();
    allowed_bit_depths.insert(16);
    allowed_bit_depths.insert(24);
    allowed_bit_depths.insert(32);

    FreezePolicyConfig {
        max_tail_ms: DEFAULT_MAX_TAIL_MS,
        min_tail_ms: 0,
        default_silence_threshold_dbfs: DEFAULT_SILENCE_THRESHOLD_DBFS,
        min_silence_hold_ms: DEFAULT_SILENCE_HOLD_MS,
        allowed_sample_rates,
        allowed_bit_depths,
        require_canonical_relative_path: true,
        require_checksum_on_lock: true,
    }
}

pub fn validate_policy_config(policy: &FreezePolicyConfig) -> Result<(), FreezeTailSpecError> {
    if policy.max_tail_ms == 0 || policy.max_tail_ms > HARD_MAX_TAIL_MS {
        return Err(FreezeTailSpecError::InvalidPolicyRange(format!(
            "最大尾音时长须在 1 至 {HARD_MAX_TAIL_MS} 毫秒之间"
        )));
    }
    if policy.min_tail_ms > policy.max_tail_ms {
        return Err(FreezeTailSpecError::InvalidPolicyRange(
            "最小尾音时长不能大于最大尾音时长".to_string(),
        ));
    }
    if !policy.default_silence_threshold_dbfs.is_finite()
        || policy.default_silence_threshold_dbfs < MIN_SILENCE_THRESHOLD_DBFS
        || policy.default_silence_threshold_dbfs > MAX_SILENCE_THRESHOLD_DBFS
    {
        return Err(FreezeTailSpecError::InvalidSilenceThreshold);
    }
    if policy.min_silence_hold_ms == 0 || policy.min_silence_hold_ms > MAX_SILENCE_HOLD_MS {
        return Err(FreezeTailSpecError::InvalidSilenceHold(
            policy.min_silence_hold_ms,
        ));
    }
    if policy.allowed_sample_rates.is_empty() {
        return Err(FreezeTailSpecError::EmptyAllowedFormatSet(
            "采样率".to_string(),
        ));
    }
    if policy.allowed_bit_depths.is_empty() {
        return Err(FreezeTailSpecError::EmptyAllowedFormatSet(
            "位深".to_string(),
        ));
    }
    Ok(())
}

pub fn ms_to_frames_ceil(
    duration_ms: u32,
    sample_rate_hz: u32,
) -> Result<u64, FreezeTailSpecError> {
    if sample_rate_hz == 0 {
        return Err(FreezeTailSpecError::UnsupportedSampleRate(0));
    }
    let numerator = u128::from(duration_ms)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or(FreezeTailSpecError::FrameOverflow)?;
    let frames = numerator
        .checked_add(999)
        .ok_or(FreezeTailSpecError::FrameOverflow)?
        / 1000;
    u64::try_from(frames).map_err(|_| FreezeTailSpecError::FrameOverflow)
}

pub fn frames_to_ms_floor(frames: u64, sample_rate_hz: u32) -> Result<u32, FreezeTailSpecError> {
    if sample_rate_hz == 0 {
        return Err(FreezeTailSpecError::UnsupportedSampleRate(0));
    }
    let numerator = u128::from(frames)
        .checked_mul(1000)
        .ok_or(FreezeTailSpecError::FrameOverflow)?;
    let ms = numerator / u128::from(sample_rate_hz);
    u32::try_from(ms).map_err(|_| FreezeTailSpecError::FrameOverflow)
}

pub fn expected_pcm_bytes(
    frame_count: u64,
    channels: u16,
    bit_depth: u16,
) -> Result<u64, FreezeTailSpecError> {
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(FreezeTailSpecError::InvalidChannelCount(channels));
    }
    if bit_depth == 0 || bit_depth % 8 != 0 {
        return Err(FreezeTailSpecError::UnsupportedBitDepth(bit_depth));
    }
    let bytes_per_sample = u64::from(bit_depth / 8);
    let bytes_per_frame = u64::from(channels)
        .checked_mul(bytes_per_sample)
        .ok_or(FreezeTailSpecError::ByteSizeOverflow)?;
    frame_count
        .checked_mul(bytes_per_frame)
        .ok_or(FreezeTailSpecError::ByteSizeOverflow)
}

pub fn validate_relative_asset_path(path: &str) -> Result<(), FreezeTailSpecError> {
    if path.is_empty() {
        return Err(FreezeTailSpecError::InvalidAssetPath(
            "路径为空".to_string(),
        ));
    }
    if path.len() > MAX_RELATIVE_PATH_LEN {
        return Err(FreezeTailSpecError::InvalidAssetPath(path.to_string()));
    }
    if path.starts_with('/') || path.starts_with('\\') {
        return Err(FreezeTailSpecError::InvalidAssetPath(path.to_string()));
    }
    if path.contains('\\') || path.contains('\0') {
        return Err(FreezeTailSpecError::InvalidAssetPath(path.to_string()));
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return Err(FreezeTailSpecError::InvalidAssetPath(path.to_string()));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(FreezeTailSpecError::InvalidAssetPath(path.to_string()));
        }
    }
    Ok(())
}

pub fn validate_checksum_hex(checksum: &str) -> Result<(), FreezeTailSpecError> {
    let valid_len = checksum.len() == SHA256_HEX_LEN || checksum.len() == FNV1A_64_LEN;
    if !valid_len || !checksum.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(FreezeTailSpecError::InvalidChecksum(checksum.to_string()));
    }
    Ok(())
}

fn validate_silence_params(
    threshold_dbfs: f64,
    hold_ms: u32,
    max_tail_ms: u32,
    policy: &FreezePolicyConfig,
) -> Result<(), FreezeTailSpecError> {
    if !threshold_dbfs.is_finite()
        || threshold_dbfs < MIN_SILENCE_THRESHOLD_DBFS
        || threshold_dbfs > MAX_SILENCE_THRESHOLD_DBFS
    {
        return Err(FreezeTailSpecError::InvalidSilenceThreshold);
    }
    if hold_ms == 0 || hold_ms > MAX_SILENCE_HOLD_MS {
        return Err(FreezeTailSpecError::InvalidSilenceHold(hold_ms));
    }
    if max_tail_ms == 0 || max_tail_ms > policy.max_tail_ms {
        return Err(FreezeTailSpecError::InvalidTailDuration(max_tail_ms));
    }
    Ok(())
}

pub fn validate_freeze_request(
    req: &TrackFreezeRequest,
    policy: &FreezePolicyConfig,
) -> Result<(), FreezeTailSpecError> {
    validate_policy_config(policy)?;
    if req.is_frozen {
        return Err(FreezeTailSpecError::TrackAlreadyFrozen(req.track_id));
    }
    if req.is_locked {
        return Err(FreezeTailSpecError::TrackLocked(req.track_id));
    }
    if req.is_record_armed {
        return Err(FreezeTailSpecError::TrackRecordArmed(req.track_id));
    }
    if req.track_name.trim().is_empty() {
        return Err(FreezeTailSpecError::EmptyTrackName(req.track_id));
    }
    if req.content_end_frames <= req.content_start_frames {
        return Err(FreezeTailSpecError::InvalidContentRange {
            start: req.content_start_frames,
            end: req.content_end_frames,
        });
    }
    if !policy.allowed_sample_rates.contains(&req.sample_rate_hz) {
        return Err(FreezeTailSpecError::UnsupportedSampleRate(
            req.sample_rate_hz,
        ));
    }
    if !policy.allowed_bit_depths.contains(&req.bit_depth) {
        return Err(FreezeTailSpecError::UnsupportedBitDepth(req.bit_depth));
    }
    if req.channels == 0 || req.channels > MAX_CHANNELS {
        return Err(FreezeTailSpecError::InvalidChannelCount(req.channels));
    }
    match req.tail_mode {
        TailDetectionMode::FixedDurationMs(ms) => {
            if ms > policy.max_tail_ms {
                return Err(FreezeTailSpecError::InvalidTailDuration(ms));
            }
        }
        TailDetectionMode::AutoSilenceThreshold {
            threshold_dbfs,
            hold_ms,
            max_tail_ms,
        } => {
            validate_silence_params(threshold_dbfs, hold_ms, max_tail_ms, policy)?;
        }
        TailDetectionMode::HybridMinFloor {
            floor_ms,
            threshold_dbfs,
            hold_ms,
            max_tail_ms,
        } => {
            validate_silence_params(threshold_dbfs, hold_ms, max_tail_ms, policy)?;
            if floor_ms > max_tail_ms {
                return Err(FreezeTailSpecError::InvalidTailDuration(floor_ms));
            }
        }
    }
    if req.effects.len() > MAX_EFFECTS_PER_TRACK {
        return Err(FreezeTailSpecError::TooManyEffects(req.effects.len()));
    }
    let mut seen_effects = BTreeSet::new();
    for effect in &req.effects {
        if !seen_effects.insert(effect.effect_id) {
            return Err(FreezeTailSpecError::DuplicateEffectId(effect.effect_id));
        }
        if effect.plugin_name.trim().is_empty() {
            return Err(FreezeTailSpecError::EmptyEffectName(effect.effect_id));
        }
    }
    Ok(())
}

pub fn compute_freeze_tail_plan(
    req: &TrackFreezeRequest,
    policy: &FreezePolicyConfig,
) -> Result<TailCalculationResult, FreezeTailSpecError> {
    validate_freeze_request(req, policy)?;
    let content_duration_frames = req
        .content_end_frames
        .checked_sub(req.content_start_frames)
        .ok_or(FreezeTailSpecError::FrameOverflow)?;

    let mut longest_effect_tail_ms = 0u32;
    let mut total_latency_samples = 0u64;
    let mut has_infinite_tail_effect = false;
    let mut has_sidechain_dependency = false;

    for effect in &req.effects {
        if effect.is_bypassed {
            continue;
        }
        if effect.reported_tail_ms > longest_effect_tail_ms {
            longest_effect_tail_ms = effect.reported_tail_ms;
        }
        total_latency_samples = total_latency_samples
            .checked_add(u64::from(effect.latency_samples))
            .ok_or(FreezeTailSpecError::FrameOverflow)?;
        if effect.is_infinite_tail {
            has_infinite_tail_effect = true;
        }
        if effect.has_sidechain_input {
            has_sidechain_dependency = true;
        }
    }

    let (raw_tail_ms, mode_cap_ms) = match req.tail_mode {
        TailDetectionMode::FixedDurationMs(ms) => (ms, policy.max_tail_ms),
        TailDetectionMode::AutoSilenceThreshold { max_tail_ms, .. } => {
            let base = if has_infinite_tail_effect {
                max_tail_ms
            } else {
                longest_effect_tail_ms
            };
            (base, max_tail_ms)
        }
        TailDetectionMode::HybridMinFloor {
            floor_ms,
            max_tail_ms,
            ..
        } => {
            let base = if has_infinite_tail_effect {
                max_tail_ms
            } else {
                longest_effect_tail_ms.max(floor_ms)
            };
            (base, max_tail_ms)
        }
    };

    let cap_ms = mode_cap_ms.min(policy.max_tail_ms);
    let floored_ms = raw_tail_ms.max(policy.min_tail_ms);
    let capped_by_max_tail = floored_ms > cap_ms
        || (has_infinite_tail_effect
            && !matches!(req.tail_mode, TailDetectionMode::FixedDurationMs(_)));
    let effective_tail_ms = floored_ms.min(cap_ms);
    let effective_tail_frames = ms_to_frames_ceil(effective_tail_ms, req.sample_rate_hz)?;
    let total_bounce_frames = content_duration_frames
        .checked_add(effective_tail_frames)
        .ok_or(FreezeTailSpecError::FrameOverflow)?;

    Ok(TailCalculationResult {
        effective_tail_ms,
        effective_tail_frames,
        content_duration_frames,
        total_bounce_frames,
        longest_effect_tail_ms,
        total_latency_samples,
        has_infinite_tail_effect,
        has_sidechain_dependency,
        capped_by_max_tail,
    })
}

pub fn estimate_auto_silence_tail_frames(
    peak_envelope_dbfs: &[f64],
    hop_frames: u64,
    sample_rate_hz: u32,
    threshold_dbfs: f64,
    hold_ms: u32,
    max_tail_ms: u32,
) -> Result<u64, FreezeTailSpecError> {
    if peak_envelope_dbfs.is_empty() {
        return Err(FreezeTailSpecError::EmptyEnvelopeData);
    }
    if hop_frames == 0 {
        return Err(FreezeTailSpecError::InvalidEnvelopeHop);
    }
    if sample_rate_hz == 0 {
        return Err(FreezeTailSpecError::UnsupportedSampleRate(0));
    }
    if !threshold_dbfs.is_finite()
        || threshold_dbfs < MIN_SILENCE_THRESHOLD_DBFS
        || threshold_dbfs > MAX_SILENCE_THRESHOLD_DBFS
    {
        return Err(FreezeTailSpecError::InvalidSilenceThreshold);
    }
    if hold_ms == 0 || hold_ms > MAX_SILENCE_HOLD_MS {
        return Err(FreezeTailSpecError::InvalidSilenceHold(hold_ms));
    }
    if max_tail_ms == 0 || max_tail_ms > HARD_MAX_TAIL_MS {
        return Err(FreezeTailSpecError::InvalidTailDuration(max_tail_ms));
    }

    let hold_frames = ms_to_frames_ceil(hold_ms, sample_rate_hz)?;
    let max_frames = ms_to_frames_ceil(max_tail_ms, sample_rate_hz)?;
    let mut consecutive_silent_frames = 0u64;
    let mut elapsed_frames = 0u64;

    for &level_dbfs in peak_envelope_dbfs {
        if !level_dbfs.is_finite() {
            return Err(FreezeTailSpecError::NonFiniteEnvelopeValue);
        }
        elapsed_frames = elapsed_frames
            .checked_add(hop_frames)
            .ok_or(FreezeTailSpecError::FrameOverflow)?;

        if level_dbfs <= threshold_dbfs {
            consecutive_silent_frames = consecutive_silent_frames
                .checked_add(hop_frames)
                .ok_or(FreezeTailSpecError::FrameOverflow)?;
            if consecutive_silent_frames >= hold_frames {
                let tail_frames = elapsed_frames
                    .saturating_sub(consecutive_silent_frames.saturating_sub(hold_frames));
                return Ok(tail_frames.min(max_frames));
            }
        } else {
            consecutive_silent_frames = 0;
        }

        if elapsed_frames >= max_frames {
            return Ok(max_frames);
        }
    }

    Ok(elapsed_frames.min(max_frames))
}

pub fn validate_disk_reference(
    asset: &FreezeDiskReference,
    policy: &FreezePolicyConfig,
) -> Result<(), FreezeTailSpecError> {
    validate_policy_config(policy)?;
    if asset.relative_path.is_empty() {
        return Err(FreezeTailSpecError::EmptyAssetPath(asset.asset_id));
    }
    if policy.require_canonical_relative_path {
        validate_relative_asset_path(&asset.relative_path)?;
    }
    if !policy.allowed_sample_rates.contains(&asset.sample_rate_hz) {
        return Err(FreezeTailSpecError::UnsupportedSampleRate(
            asset.sample_rate_hz,
        ));
    }
    if !policy.allowed_bit_depths.contains(&asset.bit_depth) {
        return Err(FreezeTailSpecError::UnsupportedBitDepth(asset.bit_depth));
    }
    if asset.channels == 0 || asset.channels > MAX_CHANNELS {
        return Err(FreezeTailSpecError::InvalidChannelCount(asset.channels));
    }
    if policy.require_checksum_on_lock
        && matches!(
            asset.lock_state,
            DiskReferenceState::ReadLocked | DiskReferenceState::PinnedArchive
        )
    {
        if asset.checksum_hex.is_empty() {
            return Err(FreezeTailSpecError::MissingChecksumOnLock(asset.asset_id));
        }
        validate_checksum_hex(&asset.checksum_hex)?;
    } else if !asset.checksum_hex.is_empty() {
        validate_checksum_hex(&asset.checksum_hex)?;
    }

    let expected_total = asset
        .content_frames
        .checked_add(asset.expected_tail_frames)
        .ok_or(FreezeTailSpecError::FrameOverflow)?;
    if asset.frame_count != expected_total {
        return Err(FreezeTailSpecError::FrameCountMismatch {
            content_plus_tail: expected_total,
            actual: asset.frame_count,
        });
    }
    let min_bytes = expected_pcm_bytes(asset.frame_count, asset.channels, asset.bit_depth)?;
    if asset.file_size_bytes < min_bytes {
        return Err(FreezeTailSpecError::InsufficientFileSize {
            expected_min: min_bytes,
            actual: asset.file_size_bytes,
        });
    }
    Ok(())
}

pub fn plan_lock_acquire(
    asset: &FreezeDiskReference,
    holder_token: &str,
    policy: &FreezePolicyConfig,
) -> Result<DiskLockTransitionPlan, FreezeTailSpecError> {
    if holder_token.trim().is_empty() {
        return Err(FreezeTailSpecError::EmptyLockToken);
    }
    validate_disk_reference(asset, policy)?;
    if policy.require_checksum_on_lock && asset.checksum_hex.is_empty() {
        return Err(FreezeTailSpecError::MissingChecksumOnLock(asset.asset_id));
    }
    match asset.lock_state {
        DiskReferenceState::Unlocked | DiskReferenceState::WriteStaged => {
            let new_ref_count = asset
                .ref_count
                .checked_add(1)
                .ok_or(FreezeTailSpecError::RefCountOverflow(asset.asset_id))?;
            Ok(DiskLockTransitionPlan {
                asset_id: asset.asset_id,
                previous_state: asset.lock_state,
                next_state: DiskReferenceState::ReadLocked,
                new_ref_count,
                should_delete_disk_file: false,
                summary_zh: format!(
                    "资产 {} 已由令牌“{holder_token}”完成只读锁定（引用计数 {new_ref_count}）",
                    asset.asset_id.0
                ),
            })
        }
        DiskReferenceState::ReadLocked | DiskReferenceState::PinnedArchive => {
            if let Some(existing) = &asset.lock_holder_token {
                if existing != holder_token {
                    return Err(FreezeTailSpecError::LockAlreadyHeld {
                        asset_id: asset.asset_id,
                        holder: existing.clone(),
                    });
                }
            }
            let new_ref_count = asset
                .ref_count
                .checked_add(1)
                .ok_or(FreezeTailSpecError::RefCountOverflow(asset.asset_id))?;
            Ok(DiskLockTransitionPlan {
                asset_id: asset.asset_id,
                previous_state: asset.lock_state,
                next_state: asset.lock_state,
                new_ref_count,
                should_delete_disk_file: false,
                summary_zh: format!(
                    "资产 {} 已被同一令牌“{holder_token}”重入引用（引用计数 {new_ref_count}）",
                    asset.asset_id.0
                ),
            })
        }
        DiskReferenceState::Orphaned => Err(FreezeTailSpecError::InvalidStateTransition {
            from: DiskReferenceState::Orphaned,
            to: DiskReferenceState::ReadLocked,
        }),
    }
}

pub fn plan_unfreeze_release(
    asset: &FreezeDiskReference,
    holder_token: &str,
    action: UnfreezeAction,
) -> Result<DiskLockTransitionPlan, FreezeTailSpecError> {
    if holder_token.trim().is_empty() {
        return Err(FreezeTailSpecError::EmptyLockToken);
    }
    if asset.ref_count == 0 {
        return Err(FreezeTailSpecError::RefCountUnderflow(asset.asset_id));
    }
    match asset.lock_state {
        DiskReferenceState::ReadLocked | DiskReferenceState::PinnedArchive => {
            if let Some(existing) = &asset.lock_holder_token {
                if existing != holder_token {
                    return Err(FreezeTailSpecError::LockTokenMismatch {
                        asset_id: asset.asset_id,
                    });
                }
            }
        }
        DiskReferenceState::WriteStaged | DiskReferenceState::Orphaned => {
            return Err(FreezeTailSpecError::InvalidStateTransition {
                from: asset.lock_state,
                to: DiskReferenceState::Unlocked,
            });
        }
        DiskReferenceState::Unlocked => {}
    }

    let new_ref_count = asset.ref_count - 1;
    let (next_state, should_delete_disk_file, summary_zh) = match action {
        UnfreezeAction::ArchiveBeforeRelease => (
            DiskReferenceState::PinnedArchive,
            false,
            format!(
                "资产 {} 已转为固定归档保留（引用计数 {new_ref_count}）",
                asset.asset_id.0
            ),
        ),
        UnfreezeAction::KeepCacheFile => {
            let next = if new_ref_count == 0 {
                DiskReferenceState::Unlocked
            } else {
                DiskReferenceState::ReadLocked
            };
            (
                next,
                false,
                format!(
                    "资产 {} 已释放引用并保留缓存文件（引用计数 {new_ref_count}）",
                    asset.asset_id.0
                ),
            )
        }
        UnfreezeAction::ReleaseAndDeleteIfZeroRef => {
            if new_ref_count == 0 && asset.lock_state != DiskReferenceState::PinnedArchive {
                (
                    DiskReferenceState::Orphaned,
                    true,
                    format!(
                        "资产 {} 引用计数归零，允许安全清理磁盘缓存",
                        asset.asset_id.0
                    ),
                )
            } else {
                let next = if asset.lock_state == DiskReferenceState::PinnedArchive {
                    DiskReferenceState::PinnedArchive
                } else {
                    DiskReferenceState::ReadLocked
                };
                (
                    next,
                    false,
                    format!(
                        "资产 {} 仍被引用或已归档，禁止删除磁盘缓存（引用计数 {new_ref_count}）",
                        asset.asset_id.0
                    ),
                )
            }
        }
    };

    Ok(DiskLockTransitionPlan {
        asset_id: asset.asset_id,
        previous_state: asset.lock_state,
        next_state,
        new_ref_count,
        should_delete_disk_file,
        summary_zh,
    })
}

pub fn can_delete_disk_asset(asset: &FreezeDiskReference) -> bool {
    asset.ref_count == 0
        && matches!(
            asset.lock_state,
            DiskReferenceState::Unlocked | DiskReferenceState::Orphaned
        )
        && asset.lock_holder_token.is_none()
}

pub fn audit_freeze_snapshot(
    requests: &[TrackFreezeRequest],
    assets: &[FreezeDiskReference],
    policy: &FreezePolicyConfig,
) -> Result<FreezeAuditReport, FreezeTailSpecError> {
    validate_policy_config(policy)?;
    let mut tracks_by_id = BTreeMap::new();
    let mut assets_by_track: BTreeMap<FreezeTrackId, BTreeSet<FreezeBounceAssetId>> =
        BTreeMap::new();
    let mut seen_assets = BTreeSet::new();
    let mut active_lock_tokens = BTreeSet::new();
    let mut warnings_zh = Vec::new();

    for req in requests {
        if tracks_by_id.contains_key(&req.track_id) {
            return Err(FreezeTailSpecError::DuplicateTrackId(req.track_id));
        }
        let result = compute_freeze_tail_plan(req, policy)?;
        if result.has_infinite_tail_effect {
            warnings_zh.push(format!(
                "轨道 {} 含无限尾音效果器，已按 {} 毫秒上限截断",
                req.track_id.0, result.effective_tail_ms
            ));
        }
        if result.has_sidechain_dependency {
            warnings_zh.push(format!(
                "轨道 {} 含侧链输入依赖，冻结后可能不再随源轨实时响应",
                req.track_id.0
            ));
        }
        tracks_by_id.insert(req.track_id, result);
    }

    let mut locked_asset_count = 0usize;
    let mut orphaned_asset_count = 0usize;
    let mut total_disk_bytes = 0u64;

    for asset in assets {
        if !seen_assets.insert(asset.asset_id) {
            return Err(FreezeTailSpecError::DuplicateAssetId(asset.asset_id));
        }
        validate_disk_reference(asset, policy)?;
        total_disk_bytes = total_disk_bytes
            .checked_add(asset.file_size_bytes)
            .ok_or(FreezeTailSpecError::ByteSizeOverflow)?;

        match asset.lock_state {
            DiskReferenceState::ReadLocked | DiskReferenceState::PinnedArchive => {
                locked_asset_count += 1;
            }
            DiskReferenceState::Orphaned => {
                orphaned_asset_count += 1;
            }
            DiskReferenceState::Unlocked | DiskReferenceState::WriteStaged => {}
        }
        if let Some(token) = &asset.lock_holder_token {
            active_lock_tokens.insert(token.clone());
        }
        assets_by_track
            .entry(asset.track_id)
            .or_default()
            .insert(asset.asset_id);
    }

    Ok(FreezeAuditReport {
        total_tracks_checked: tracks_by_id.len(),
        total_assets_checked: seen_assets.len(),
        locked_asset_count,
        orphaned_asset_count,
        total_disk_bytes,
        tracks_by_id,
        assets_by_track,
        active_lock_tokens,
        warnings_zh,
    })
}

#[cfg(test)]
mod tests;
