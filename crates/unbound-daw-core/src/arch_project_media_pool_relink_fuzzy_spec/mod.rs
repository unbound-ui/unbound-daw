use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BPS_SCALE: u16 = 10_000;
const STANDARD_HEAD_FINGERPRINT_BYTES: u32 = 65_536;
const MIN_VALID_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_VALID_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_SUPPORTED_CHANNELS: u16 = 64;
const MAX_SUPPORTED_BLOCK_FRAMES: u32 = 16_384;
const DEFAULT_MAX_QUEUE_CANDIDATES: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkSpecError {
    InvalidParameter(&'static str, String),
    InvalidWeightSum(u32, u32),
    InvalidThresholdOrdering(u16, u16),
    InvalidPlaceholderContract(String),
    DuplicateEntry(&'static str, String),
    NotFound(&'static str, String),
    CandidateNotReadable(String),
    AmbiguityItemAlreadyResolved(String),
    CandidateNotInAmbiguityList(String, String),
    RenderBufferTooSmall(usize, usize),
    RenderLimitExceeded(&'static str, u32, u32),
    InvalidRenderDimensions(u16, u32),
    InvalidHotSwapState(String, String),
    SaveSafetyInvariantViolated(String),
}

impl fmt::Display for RelinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(k, r) => write!(f, "参数 {} 无效：{}", k, r),
            Self::InvalidWeightSum(a, r) => write!(f, "权重总和 {} 基点不等于 {} 基点", a, r),
            Self::InvalidThresholdOrdering(a, r) => {
                write!(f, "自动重链接门槛 {} 基点低于人工确认门槛 {} 基点", a, r)
            }
            Self::InvalidPlaceholderContract(r) => write!(f, "离线静音占位契约无效：{}", r),
            Self::DuplicateEntry(k, id) => write!(f, "{}标识重复：{}", k, id),
            Self::NotFound(k, id) => write!(f, "未找到{}：{}", k, id),
            Self::CandidateNotReadable(id) => write!(f, "候选文件 {} 不可读取", id),
            Self::AmbiguityItemAlreadyResolved(id) => write!(f, "素材 {} 歧义条目已裁决", id),
            Self::CandidateNotInAmbiguityList(a, c) => {
                write!(f, "候选 {} 不在素材 {} 列表中", c, a)
            }
            Self::RenderBufferTooSmall(req, act) => {
                write!(f, "缓冲区不足：需 {} 采样点，实 {}", req, act)
            }
            Self::RenderLimitExceeded(d, req, lim) => write!(f, "渲染{} {} 超上限 {}", d, req, lim),
            Self::InvalidRenderDimensions(c, fr) => {
                write!(f, "渲染维度非法：声道 {}，帧数 {}", c, fr)
            }
            Self::InvalidHotSwapState(id, d) => write!(f, "素材 {} 热切换状态非法：{}", id, d),
            Self::SaveSafetyInvariantViolated(d) => write!(f, "保存防崩溃契约校验失败：{}", d),
        }
    }
}

impl Error for RelinkSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainerFormat {
    Wav,
    Flac,
    Aiff,
    Caf,
    OggVorbis,
    Opus,
    Mp3,
}

impl AudioContainerFormat {
    pub fn is_lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Flac | Self::Aiff | Self::Caf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetPriorityTier {
    CriticalMasterStem,
    PrimaryTrack,
    AuxiliaryBus,
    UnusedPoolEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentHash256 {
    bytes: [u8; 32],
}

impl ContentHash256 {
    pub fn new(bytes: [u8; 32]) -> Self {
        Self { bytes }
    }

    pub fn is_all_zero(&self) -> bool {
        self.bytes == [0u8; 32]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head64KbFingerprint {
    pub window_bytes: u32,
    pub digest: ContentHash256,
    pub rolling_buckets: [u16; 16],
    pub pcm_lead_rms_dbfs_x10: i16,
}

impl Head64KbFingerprint {
    pub fn standard_window_bytes() -> u32 {
        STANDARD_HEAD_FINGERPRINT_BYTES
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        if self.window_bytes == 0 || self.window_bytes > STANDARD_HEAD_FINGERPRINT_BYTES {
            return Err(RelinkSpecError::InvalidParameter(
                "window_bytes",
                format!("窗口字节数 {} 超出有效范围", self.window_bytes),
            ));
        }
        Ok(())
    }

    pub fn exact_digest_matches(&self, other: &Self) -> bool {
        !self.digest.is_all_zero()
            && self.window_bytes == other.window_bytes
            && self.digest == other.digest
    }

    pub fn similarity_bps(&self, other: &Self) -> u16 {
        if self.exact_digest_matches(other) {
            return BPS_SCALE;
        }
        let mut matched: u32 = 0;
        for i in 0..16 {
            let d = self.rolling_buckets[i].abs_diff(other.rolling_buckets[i]);
            matched += match d {
                0 => 1000,
                1..=16 => 800,
                17..=64 => 500,
                65..=256 => 200,
                _ => 0,
            };
        }
        let bucket_bps = (matched * u32::from(BPS_SCALE)) / 16_000;
        let energy_bps: u32 = match self
            .pcm_lead_rms_dbfs_x10
            .abs_diff(other.pcm_lead_rms_dbfs_x10)
        {
            0..=5 => u32::from(BPS_SCALE),
            6..=20 => 8_500,
            21..=60 => 6_000,
            61..=120 => 3_000,
            _ => 0,
        };
        let hi = u32::max(self.window_bytes, other.window_bytes);
        let win_bps = if hi == 0 {
            0
        } else {
            (u32::min(self.window_bytes, other.window_bytes) * u32::from(BPS_SCALE)) / hi
        };
        u32::min(
            (bucket_bps * 70 + energy_bps * 20 + win_bps * 10) / 100,
            9_200,
        ) as u16
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingMediaAsset {
    pub asset_id: String,
    pub original_relative_path: String,
    pub file_name: String,
    pub format: AudioContainerFormat,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub full_content_hash: Option<ContentHash256>,
    pub head_64kb: Head64KbFingerprint,
    pub referenced_clip_ids: BTreeSet<String>,
    pub priority_tier: AssetPriorityTier,
}

impl MissingMediaAsset {
    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        validate_media_common(
            &self.asset_id,
            &self.original_relative_path,
            &self.file_name,
            self.sample_rate_hz,
            self.channels,
            &self.head_64kb,
        )?;
        if self.frame_count == 0 {
            return Err(RelinkSpecError::InvalidParameter(
                "frame_count",
                format!("素材 {} 总帧数须大于零", self.asset_id),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMediaFile {
    pub candidate_id: String,
    pub resolved_path: String,
    pub file_name: String,
    pub format: AudioContainerFormat,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub full_content_hash: Option<ContentHash256>,
    pub head_64kb: Head64KbFingerprint,
    pub is_readable: bool,
}

impl CandidateMediaFile {
    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        validate_media_common(
            &self.candidate_id,
            &self.resolved_path,
            &self.file_name,
            self.sample_rate_hz,
            self.channels,
            &self.head_64kb,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelinkScoringWeights {
    pub filename_similarity_bps: u16,
    pub exact_frame_length_bps: u16,
    pub sample_rate_bps: u16,
    pub channel_count_bps: u16,
    pub head_64kb_fingerprint_bps: u16,
}

impl RelinkScoringWeights {
    pub fn recommended_default() -> Self {
        Self {
            filename_similarity_bps: 2_000,
            exact_frame_length_bps: 2_500,
            sample_rate_bps: 1_500,
            channel_count_bps: 1_000,
            head_64kb_fingerprint_bps: 3_000,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        let total = u32::from(self.filename_similarity_bps)
            + u32::from(self.exact_frame_length_bps)
            + u32::from(self.sample_rate_bps)
            + u32::from(self.channel_count_bps)
            + u32::from(self.head_64kb_fingerprint_bps);
        if total != u32::from(BPS_SCALE) {
            return Err(RelinkSpecError::InvalidWeightSum(
                total,
                u32::from(BPS_SCALE),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelinkThresholds {
    pub auto_relink_min_confidence_bps: u16,
    pub auto_relink_min_margin_bps: u16,
    pub ambiguity_queue_min_confidence_bps: u16,
    pub max_frame_tolerance_samples: u64,
    pub require_channel_compatibility_for_auto: bool,
    pub allow_sample_rate_resample_for_auto: bool,
    pub max_candidates_per_ambiguity_item: usize,
}

impl RelinkThresholds {
    pub fn recommended_default() -> Self {
        Self {
            auto_relink_min_confidence_bps: 8_800,
            auto_relink_min_margin_bps: 600,
            ambiguity_queue_min_confidence_bps: 5_500,
            max_frame_tolerance_samples: 64,
            require_channel_compatibility_for_auto: true,
            allow_sample_rate_resample_for_auto: false,
            max_candidates_per_ambiguity_item: DEFAULT_MAX_QUEUE_CANDIDATES,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        if self.auto_relink_min_confidence_bps > BPS_SCALE
            || self.auto_relink_min_margin_bps > BPS_SCALE
            || self.ambiguity_queue_min_confidence_bps > BPS_SCALE
        {
            return Err(RelinkSpecError::InvalidParameter(
                "thresholds",
                String::from("置信度阈值不得超过 10000 基点"),
            ));
        }
        if self.auto_relink_min_confidence_bps < self.ambiguity_queue_min_confidence_bps {
            return Err(RelinkSpecError::InvalidThresholdOrdering(
                self.auto_relink_min_confidence_bps,
                self.ambiguity_queue_min_confidence_bps,
            ));
        }
        if self.max_candidates_per_ambiguity_item == 0 {
            return Err(RelinkSpecError::InvalidParameter(
                "max_candidates_per_ambiguity_item",
                String::from("人工确认队列候选上限须至少为 1"),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflinePlaceholderMode {
    ZeroFillSilence,
    BypassClipWithTimelineGuard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflinePlaceholderContract {
    pub mode: OfflinePlaceholderMode,
    pub max_channels: u16,
    pub max_block_frames: u32,
    pub preserve_original_clip_bounds: bool,
    pub preserve_original_metadata_on_save: bool,
    pub allow_realtime_hot_swap_relink: bool,
    pub crossfade_on_relink_frames: u32,
}

impl OfflinePlaceholderContract {
    pub fn recommended_default() -> Self {
        Self {
            mode: OfflinePlaceholderMode::ZeroFillSilence,
            max_channels: 32,
            max_block_frames: 4_096,
            preserve_original_clip_bounds: true,
            preserve_original_metadata_on_save: true,
            allow_realtime_hot_swap_relink: true,
            crossfade_on_relink_frames: 128,
        }
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        if self.max_channels == 0 || self.max_channels > MAX_SUPPORTED_CHANNELS {
            return Err(RelinkSpecError::InvalidPlaceholderContract(String::from(
                "最大声道数超限",
            )));
        }
        if self.max_block_frames == 0 || self.max_block_frames > MAX_SUPPORTED_BLOCK_FRAMES {
            return Err(RelinkSpecError::InvalidPlaceholderContract(String::from(
                "最大渲染块帧数超限",
            )));
        }
        if !self.preserve_original_clip_bounds {
            return Err(RelinkSpecError::InvalidPlaceholderContract(String::from(
                "必须启用原始片段时间轴边界保护",
            )));
        }
        if !self.preserve_original_metadata_on_save {
            return Err(RelinkSpecError::InvalidPlaceholderContract(String::from(
                "必须启用保存时原始素材元数据保护",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelinkPolicyConfig {
    pub weights: RelinkScoringWeights,
    pub thresholds: RelinkThresholds,
    pub placeholder_contract: OfflinePlaceholderContract,
}

impl RelinkPolicyConfig {
    pub fn recommended_default() -> Self {
        Self {
            weights: RelinkScoringWeights::recommended_default(),
            thresholds: RelinkThresholds::recommended_default(),
            placeholder_contract: OfflinePlaceholderContract::recommended_default(),
        }
    }

    pub fn validate(&self) -> Result<(), RelinkSpecError> {
        self.weights.validate()?;
        self.thresholds.validate()?;
        self.placeholder_contract.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimensionScoreBreakdown {
    pub filename_similarity_bps: u16,
    pub exact_frame_length_bps: u16,
    pub sample_rate_bps: u16,
    pub channel_count_bps: u16,
    pub head_64kb_fingerprint_bps: u16,
    pub path_context_bonus_bps: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchTier {
    ExactContentHash,
    HighConfidenceFuzzy,
    AmbiguousFuzzy,
    BelowThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoRelinkBlockReason {
    UnreadableCandidateFile,
    ZeroLengthCandidateAudio,
    ChannelLayoutIncompatible,
    SampleRateRequiresResample,
    LossyReplacementForLosslessStem,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateEvaluation {
    pub candidate_id: String,
    pub resolved_path: String,
    pub match_tier: MatchTier,
    pub is_exact_content_hash: bool,
    pub total_confidence_bps: u16,
    pub breakdown: DimensionScoreBreakdown,
    pub hard_blocks: Vec<AutoRelinkBlockReason>,
    pub requires_runtime_resampling: bool,
    pub requires_channel_remapping: bool,
}

impl CandidateEvaluation {
    pub fn has_hard_blocks(&self) -> bool {
        !self.hard_blocks.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmbiguityReason {
    MultipleExactHashCopies,
    TopCandidatesTooClose,
    ConfidenceInReviewBand,
    HardCompatibilityWarning,
}

impl fmt::Display for AmbiguityReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MultipleExactHashCopies => write!(f, "多副本精确哈希歧义"),
            Self::TopCandidatesTooClose => write!(f, "前两名候选置信度分差过小"),
            Self::ConfidenceInReviewBand => write!(f, "置信度处于人工复核区间"),
            Self::HardCompatibilityWarning => write!(f, "触发声道或采样率兼容阻断"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueItemStatus {
    PendingReview,
    ApprovedCandidate { candidate_id: String },
    KeptOfflinePlaceholder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmbiguityQueueItem {
    pub asset_id: String,
    pub priority_tier: AssetPriorityTier,
    pub reason: AmbiguityReason,
    pub ranked_candidates: Vec<CandidateEvaluation>,
    pub status: QueueItemStatus,
    pub reviewer_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AmbiguityConfirmationQueue {
    items: BTreeMap<String, AmbiguityQueueItem>,
}

impl AmbiguityConfirmationQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, item: AmbiguityQueueItem) {
        self.items.insert(item.asset_id.clone(), item);
    }

    pub fn get(&self, asset_id: &str) -> Option<&AmbiguityQueueItem> {
        self.items.get(asset_id)
    }

    pub fn pending_items_sorted(&self) -> Vec<&AmbiguityQueueItem> {
        let mut pending: Vec<&AmbiguityQueueItem> = self
            .items
            .values()
            .filter(|i| matches!(i.status, QueueItemStatus::PendingReview))
            .collect();
        pending.sort_by(|a, b| {
            a.priority_tier
                .cmp(&b.priority_tier)
                .then_with(|| a.asset_id.cmp(&b.asset_id))
        });
        pending
    }

    pub fn pending_count(&self) -> usize {
        self.items
            .values()
            .filter(|i| matches!(i.status, QueueItemStatus::PendingReview))
            .count()
    }

    pub fn resolved_count(&self) -> usize {
        self.items.len().saturating_sub(self.pending_count())
    }

    pub fn approve_candidate(
        &mut self,
        asset_id: &str,
        candidate_id: &str,
        reviewer_note: Option<String>,
    ) -> Result<&AmbiguityQueueItem, RelinkSpecError> {
        let Some(item) = self.items.get_mut(asset_id) else {
            return Err(RelinkSpecError::NotFound(
                "歧义队列条目",
                asset_id.to_string(),
            ));
        };
        if !matches!(item.status, QueueItemStatus::PendingReview) {
            return Err(RelinkSpecError::AmbiguityItemAlreadyResolved(
                asset_id.to_string(),
            ));
        }
        if !item
            .ranked_candidates
            .iter()
            .any(|c| c.candidate_id == candidate_id)
        {
            return Err(RelinkSpecError::CandidateNotInAmbiguityList(
                asset_id.to_string(),
                candidate_id.to_string(),
            ));
        }
        item.status = QueueItemStatus::ApprovedCandidate {
            candidate_id: candidate_id.to_string(),
        };
        item.reviewer_note = reviewer_note;
        Ok(item)
    }

    pub fn keep_offline(
        &mut self,
        asset_id: &str,
        reviewer_note: Option<String>,
    ) -> Result<&AmbiguityQueueItem, RelinkSpecError> {
        let Some(item) = self.items.get_mut(asset_id) else {
            return Err(RelinkSpecError::NotFound(
                "歧义队列条目",
                asset_id.to_string(),
            ));
        };
        if !matches!(item.status, QueueItemStatus::PendingReview) {
            return Err(RelinkSpecError::AmbiguityItemAlreadyResolved(
                asset_id.to_string(),
            ));
        }
        item.status = QueueItemStatus::KeptOfflinePlaceholder;
        item.reviewer_note = reviewer_note;
        Ok(item)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceholderState {
    ActiveOffline,
    PendingHotSwap {
        target_candidate_id: String,
        remaining_crossfade_frames: u32,
    },
    ReplacedByRelink {
        relinked_candidate_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderRenderResult {
    pub frames_written: u32,
    pub channels_written: u16,
    pub samples_zeroed: usize,
    pub peak_abs_sample: f32,
    pub hot_swap_completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflinePlaceholderInstance {
    pub asset_id: String,
    pub preserved_original_path: String,
    pub preserved_sample_rate_hz: u32,
    pub preserved_channels: u16,
    pub preserved_frame_count: u64,
    pub preserved_content_hash: Option<ContentHash256>,
    pub bound_clip_ids: BTreeSet<String>,
    pub state: PlaceholderState,
    pub render_call_count: u64,
    pub total_silent_frames_emitted: u64,
}

impl OfflinePlaceholderInstance {
    pub fn from_missing_asset(asset: &MissingMediaAsset) -> Self {
        Self {
            asset_id: asset.asset_id.clone(),
            preserved_original_path: asset.original_relative_path.clone(),
            preserved_sample_rate_hz: asset.sample_rate_hz,
            preserved_channels: asset.channels,
            preserved_frame_count: asset.frame_count,
            preserved_content_hash: asset.full_content_hash,
            bound_clip_ids: asset.referenced_clip_ids.clone(),
            state: PlaceholderState::ActiveOffline,
            render_call_count: 0,
            total_silent_frames_emitted: 0,
        }
    }

    pub fn render_offline_block(
        &mut self,
        contract: &OfflinePlaceholderContract,
        output_interleaved: &mut [f32],
        requested_channels: u16,
        requested_frames: u32,
    ) -> Result<PlaceholderRenderResult, RelinkSpecError> {
        if requested_channels == 0 || requested_frames == 0 {
            return Err(RelinkSpecError::InvalidRenderDimensions(
                requested_channels,
                requested_frames,
            ));
        }
        if requested_channels > contract.max_channels {
            return Err(RelinkSpecError::RenderLimitExceeded(
                "声道数",
                u32::from(requested_channels),
                u32::from(contract.max_channels),
            ));
        }
        if requested_frames > contract.max_block_frames {
            return Err(RelinkSpecError::RenderLimitExceeded(
                "缓冲块帧数",
                requested_frames,
                contract.max_block_frames,
            ));
        }
        let required = (requested_channels as usize).saturating_mul(requested_frames as usize);
        if output_interleaved.len() < required {
            return Err(RelinkSpecError::RenderBufferTooSmall(
                required,
                output_interleaved.len(),
            ));
        }
        output_interleaved[..required].fill(0.0_f32);
        self.render_call_count = self.render_call_count.saturating_add(1);
        self.total_silent_frames_emitted = self
            .total_silent_frames_emitted
            .saturating_add(u64::from(requested_frames));

        let mut hot_swap_completed = false;
        if let PlaceholderState::PendingHotSwap {
            target_candidate_id,
            remaining_crossfade_frames,
        } = &self.state
        {
            self.state = if *remaining_crossfade_frames <= requested_frames {
                hot_swap_completed = true;
                PlaceholderState::ReplacedByRelink {
                    relinked_candidate_id: target_candidate_id.clone(),
                }
            } else {
                PlaceholderState::PendingHotSwap {
                    target_candidate_id: target_candidate_id.clone(),
                    remaining_crossfade_frames: remaining_crossfade_frames - requested_frames,
                }
            };
        }

        Ok(PlaceholderRenderResult {
            frames_written: requested_frames,
            channels_written: requested_channels,
            samples_zeroed: required,
            peak_abs_sample: 0.0_f32,
            hot_swap_completed,
        })
    }

    pub fn begin_hot_swap(
        &mut self,
        contract: &OfflinePlaceholderContract,
        candidate_id: String,
    ) -> Result<(), RelinkSpecError> {
        if !matches!(self.state, PlaceholderState::ActiveOffline) {
            return Err(RelinkSpecError::InvalidHotSwapState(
                self.asset_id.clone(),
                String::from("仅活跃离线占位允许启动热切换"),
            ));
        }
        self.state =
            if contract.allow_realtime_hot_swap_relink && contract.crossfade_on_relink_frames > 0 {
                PlaceholderState::PendingHotSwap {
                    target_candidate_id: candidate_id,
                    remaining_crossfade_frames: contract.crossfade_on_relink_frames,
                }
            } else {
                PlaceholderState::ReplacedByRelink {
                    relinked_candidate_id: candidate_id,
                }
            };
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetResolutionOutcome {
    AutoRelinked {
        candidate_id: String,
        resolved_path: String,
        match_tier: MatchTier,
        confidence_bps: u16,
        requires_runtime_resampling: bool,
        requires_channel_remapping: bool,
    },
    ManuallyRelinked {
        candidate_id: String,
        resolved_path: String,
        confidence_bps: u16,
        reviewer_note: Option<String>,
    },
    QueuedForManualReview {
        reason: AmbiguityReason,
        top_confidence_bps: u16,
        candidate_count: usize,
        placeholder_active: bool,
    },
    OfflinePlaceholderFallback {
        reason: String,
        best_rejected_confidence_bps: u16,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkAuditRecord {
    pub asset_id: String,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkSessionReport {
    pub total_missing_assets: usize,
    pub exact_hash_relinked_count: usize,
    pub fuzzy_auto_relinked_count: usize,
    pub manual_review_queued_count: usize,
    pub offline_placeholder_fallback_count: usize,
    pub active_placeholder_count: usize,
    pub total_clips_protected: usize,
    pub outcomes: BTreeMap<String, AssetResolutionOutcome>,
}

#[derive(Debug, Clone)]
pub struct MediaPoolRelinkEngine {
    config: RelinkPolicyConfig,
    missing_assets: BTreeMap<String, MissingMediaAsset>,
    candidates: BTreeMap<String, CandidateMediaFile>,
    ambiguity_queue: AmbiguityConfirmationQueue,
    placeholders: BTreeMap<String, OfflinePlaceholderInstance>,
    outcomes: BTreeMap<String, AssetResolutionOutcome>,
    audit_log: Vec<RelinkAuditRecord>,
}

impl MediaPoolRelinkEngine {
    pub fn new(config: RelinkPolicyConfig) -> Result<Self, RelinkSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            missing_assets: BTreeMap::new(),
            candidates: BTreeMap::new(),
            ambiguity_queue: AmbiguityConfirmationQueue::new(),
            placeholders: BTreeMap::new(),
            outcomes: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn register_missing_asset(
        &mut self,
        asset: MissingMediaAsset,
    ) -> Result<(), RelinkSpecError> {
        asset.validate()?;
        if self.missing_assets.contains_key(&asset.asset_id) {
            return Err(RelinkSpecError::DuplicateEntry(
                "缺失音频素材",
                asset.asset_id,
            ));
        }
        self.missing_assets.insert(asset.asset_id.clone(), asset);
        Ok(())
    }

    pub fn register_candidate_file(
        &mut self,
        candidate: CandidateMediaFile,
    ) -> Result<(), RelinkSpecError> {
        candidate.validate()?;
        if self.candidates.contains_key(&candidate.candidate_id) {
            return Err(RelinkSpecError::DuplicateEntry(
                "媒体池候选文件",
                candidate.candidate_id,
            ));
        }
        self.candidates
            .insert(candidate.candidate_id.clone(), candidate);
        Ok(())
    }

    pub fn ambiguity_queue(&self) -> &AmbiguityConfirmationQueue {
        &self.ambiguity_queue
    }

    pub fn placeholder(&self, asset_id: &str) -> Option<&OfflinePlaceholderInstance> {
        self.placeholders.get(asset_id)
    }

    pub fn outcomes(&self) -> &BTreeMap<String, AssetResolutionOutcome> {
        &self.outcomes
    }

    pub fn audit_log(&self) -> &[RelinkAuditRecord] {
        &self.audit_log
    }

    pub fn evaluate_candidate_for_asset(
        &self,
        asset: &MissingMediaAsset,
        candidate: &CandidateMediaFile,
    ) -> CandidateEvaluation {
        evaluate_single_candidate(asset, candidate, &self.config)
    }

    pub fn execute_relink_pass(&mut self) -> Result<RelinkSessionReport, RelinkSpecError> {
        self.ambiguity_queue = AmbiguityConfirmationQueue::new();
        self.placeholders.clear();
        self.outcomes.clear();
        let (mut exact_cnt, mut fuzzy_cnt, mut queue_cnt, mut offline_cnt) = (0, 0, 0, 0);
        let asset_ids: Vec<String> = self.missing_assets.keys().cloned().collect();

        for asset_id in asset_ids {
            let Some(asset) = self.missing_assets.get(&asset_id).cloned() else {
                continue;
            };
            let mut evals: Vec<CandidateEvaluation> = self
                .candidates
                .values()
                .map(|c| evaluate_single_candidate(&asset, c, &self.config))
                .collect();
            sort_evaluations_deterministic(&mut evals);

            let exact: Vec<CandidateEvaluation> = evals
                .iter()
                .filter(|ev| ev.is_exact_content_hash && !ev.has_hard_blocks())
                .cloned()
                .collect();

            if exact.len() == 1 {
                self.record_auto_relink(
                    &asset.asset_id,
                    &exact[0],
                    MatchTier::ExactContentHash,
                    "精确哈希自动重链接",
                );
                exact_cnt += 1;
                continue;
            }
            if exact.len() > 1 {
                let top = exact
                    .into_iter()
                    .take(self.config.thresholds.max_candidates_per_ambiguity_item)
                    .collect();
                self.enqueue_ambiguity(
                    &asset,
                    AmbiguityReason::MultipleExactHashCopies,
                    top,
                    BPS_SCALE,
                );
                queue_cnt += 1;
                continue;
            }

            let Some(best) = evals.first().cloned() else {
                self.install_offline(&asset, String::from("媒体池中未发现可用候选文件"), 0);
                offline_cnt += 1;
                continue;
            };

            let auto_min = self.config.thresholds.auto_relink_min_confidence_bps;
            let review_min = self.config.thresholds.ambiguity_queue_min_confidence_bps;
            let min_margin = self.config.thresholds.auto_relink_min_margin_bps;

            if best.total_confidence_bps < review_min {
                self.install_offline(
                    &asset,
                    format!(
                        "最高候选置信度 {} 基点低于复核门槛 {}",
                        best.total_confidence_bps, review_min
                    ),
                    best.total_confidence_bps,
                );
                offline_cnt += 1;
                continue;
            }

            let margin = evals.get(1).map_or(BPS_SCALE, |r| {
                best.total_confidence_bps
                    .saturating_sub(r.total_confidence_bps)
            });

            if best.total_confidence_bps >= auto_min
                && margin >= min_margin
                && !best.has_hard_blocks()
            {
                self.record_auto_relink(
                    &asset.asset_id,
                    &best,
                    MatchTier::HighConfidenceFuzzy,
                    "模糊自动重链接",
                );
                fuzzy_cnt += 1;
                continue;
            }

            let reason = if best.total_confidence_bps >= auto_min && best.has_hard_blocks() {
                AmbiguityReason::HardCompatibilityWarning
            } else if best.total_confidence_bps >= auto_min && margin < min_margin {
                AmbiguityReason::TopCandidatesTooClose
            } else {
                AmbiguityReason::ConfidenceInReviewBand
            };
            let cands = evals
                .into_iter()
                .filter(|ev| ev.total_confidence_bps >= review_min)
                .take(self.config.thresholds.max_candidates_per_ambiguity_item)
                .collect();
            self.enqueue_ambiguity(&asset, reason, cands, best.total_confidence_bps);
            queue_cnt += 1;
        }

        self.verify_project_save_safety_invariants()?;
        Ok(RelinkSessionReport {
            total_missing_assets: self.missing_assets.len(),
            exact_hash_relinked_count: exact_cnt,
            fuzzy_auto_relinked_count: fuzzy_cnt,
            manual_review_queued_count: queue_cnt,
            offline_placeholder_fallback_count: offline_cnt,
            active_placeholder_count: self.active_placeholder_count(),
            total_clips_protected: self
                .placeholders
                .values()
                .map(|p| p.bound_clip_ids.len())
                .sum(),
            outcomes: self.outcomes.clone(),
        })
    }

    pub fn resolve_ambiguity_with_candidate(
        &mut self,
        asset_id: &str,
        candidate_id: &str,
        reviewer_note: Option<String>,
    ) -> Result<(), RelinkSpecError> {
        let Some(candidate) = self.candidates.get(candidate_id).cloned() else {
            return Err(RelinkSpecError::NotFound(
                "媒体池候选文件",
                candidate_id.to_string(),
            ));
        };
        if !candidate.is_readable {
            return Err(RelinkSpecError::CandidateNotReadable(
                candidate_id.to_string(),
            ));
        }
        let confidence_bps = self
            .ambiguity_queue
            .approve_candidate(asset_id, candidate_id, reviewer_note.clone())?
            .ranked_candidates
            .iter()
            .find(|c| c.candidate_id == candidate_id)
            .map_or(0u16, |c| c.total_confidence_bps);
        if let Some(ph) = self.placeholders.get_mut(asset_id) {
            ph.begin_hot_swap(
                &self.config.placeholder_contract,
                candidate.candidate_id.clone(),
            )?;
        }
        self.outcomes.insert(
            asset_id.to_string(),
            AssetResolutionOutcome::ManuallyRelinked {
                candidate_id: candidate.candidate_id.clone(),
                resolved_path: candidate.resolved_path.clone(),
                confidence_bps,
                reviewer_note,
            },
        );
        self.push_audit(
            asset_id,
            "人工确认重链接",
            format!(
                "批准候选 {}（{} 基点）",
                candidate.candidate_id, confidence_bps
            ),
        );
        Ok(())
    }

    pub fn resolve_ambiguity_keep_offline(
        &mut self,
        asset_id: &str,
        reviewer_note: Option<String>,
    ) -> Result<(), RelinkSpecError> {
        let best_score = self
            .ambiguity_queue
            .keep_offline(asset_id, reviewer_note.clone())?
            .ranked_candidates
            .first()
            .map_or(0u16, |ev| ev.total_confidence_bps);
        if !self.placeholders.contains_key(asset_id) {
            return Err(RelinkSpecError::NotFound(
                "离线静音占位实例",
                asset_id.to_string(),
            ));
        }
        let reason = match reviewer_note {
            Some(ref n) if !n.trim().is_empty() => format!("人工确认保持离线占位：{}", n),
            _ => String::from("人工确认保持离线静音占位"),
        };
        self.outcomes.insert(
            asset_id.to_string(),
            AssetResolutionOutcome::OfflinePlaceholderFallback {
                reason: reason.clone(),
                best_rejected_confidence_bps: best_score,
            },
        );
        self.push_audit(asset_id, "人工确认保持离线占位", reason);
        Ok(())
    }

    pub fn render_placeholder_block(
        &mut self,
        asset_id: &str,
        output_interleaved: &mut [f32],
        requested_channels: u16,
        requested_frames: u32,
    ) -> Result<PlaceholderRenderResult, RelinkSpecError> {
        let contract = self.config.placeholder_contract;
        let Some(ph) = self.placeholders.get_mut(asset_id) else {
            return Err(RelinkSpecError::NotFound(
                "离线静音占位实例",
                asset_id.to_string(),
            ));
        };
        ph.render_offline_block(
            &contract,
            output_interleaved,
            requested_channels,
            requested_frames,
        )
    }

    pub fn active_placeholder_count(&self) -> usize {
        self.placeholders
            .values()
            .filter(|ph| {
                matches!(
                    ph.state,
                    PlaceholderState::ActiveOffline | PlaceholderState::PendingHotSwap { .. }
                )
            })
            .count()
    }

    pub fn verify_project_save_safety_invariants(&self) -> Result<(), RelinkSpecError> {
        for (asset_id, asset) in &self.missing_assets {
            let Some(outcome) = self.outcomes.get(asset_id) else {
                return Err(RelinkSpecError::SaveSafetyInvariantViolated(format!(
                    "素材 {} 缺少裁决结果",
                    asset_id
                )));
            };
            match outcome {
                AssetResolutionOutcome::AutoRelinked { candidate_id, .. }
                | AssetResolutionOutcome::ManuallyRelinked { candidate_id, .. } => {
                    if !self.candidates.contains_key(candidate_id) {
                        return Err(RelinkSpecError::SaveSafetyInvariantViolated(format!(
                            "重链接目标 {} 不存在",
                            candidate_id
                        )));
                    }
                }
                AssetResolutionOutcome::QueuedForManualReview { .. }
                | AssetResolutionOutcome::OfflinePlaceholderFallback { .. } => {
                    let Some(ph) = self.placeholders.get(asset_id) else {
                        return Err(RelinkSpecError::SaveSafetyInvariantViolated(format!(
                            "素材 {} 缺少离线占位",
                            asset_id
                        )));
                    };
                    if ph.preserved_original_path != asset.original_relative_path
                        || ph.preserved_sample_rate_hz != asset.sample_rate_hz
                        || ph.preserved_channels != asset.channels
                        || ph.preserved_frame_count != asset.frame_count
                        || ph.bound_clip_ids != asset.referenced_clip_ids
                    {
                        return Err(RelinkSpecError::SaveSafetyInvariantViolated(format!(
                            "素材 {} 离线占位元数据不一致",
                            asset_id
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    fn record_auto_relink(
        &mut self,
        asset_id: &str,
        w: &CandidateEvaluation,
        tier: MatchTier,
        action: &str,
    ) {
        self.outcomes.insert(
            asset_id.to_string(),
            AssetResolutionOutcome::AutoRelinked {
                candidate_id: w.candidate_id.clone(),
                resolved_path: w.resolved_path.clone(),
                match_tier: tier,
                confidence_bps: w.total_confidence_bps,
                requires_runtime_resampling: w.requires_runtime_resampling,
                requires_channel_remapping: w.requires_channel_remapping,
            },
        );
        self.push_audit(
            asset_id,
            action,
            format!(
                "重链接至 {}（{} 基点）",
                w.candidate_id, w.total_confidence_bps
            ),
        );
    }

    fn enqueue_ambiguity(
        &mut self,
        asset: &MissingMediaAsset,
        reason: AmbiguityReason,
        ranked_candidates: Vec<CandidateEvaluation>,
        top_confidence_bps: u16,
    ) {
        let candidate_count = ranked_candidates.len();
        self.ambiguity_queue.enqueue(AmbiguityQueueItem {
            asset_id: asset.asset_id.clone(),
            priority_tier: asset.priority_tier,
            reason,
            ranked_candidates,
            status: QueueItemStatus::PendingReview,
            reviewer_note: None,
        });
        self.placeholders.insert(
            asset.asset_id.clone(),
            OfflinePlaceholderInstance::from_missing_asset(asset),
        );
        self.outcomes.insert(
            asset.asset_id.clone(),
            AssetResolutionOutcome::QueuedForManualReview {
                reason,
                top_confidence_bps,
                candidate_count,
                placeholder_active: true,
            },
        );
        self.push_audit(
            &asset.asset_id,
            "进入人工确认队列",
            format!("{}（{} 基点）", reason, top_confidence_bps),
        );
    }

    fn install_offline(&mut self, asset: &MissingMediaAsset, reason: String, best_bps: u16) {
        self.placeholders.insert(
            asset.asset_id.clone(),
            OfflinePlaceholderInstance::from_missing_asset(asset),
        );
        self.outcomes.insert(
            asset.asset_id.clone(),
            AssetResolutionOutcome::OfflinePlaceholderFallback {
                reason: reason.clone(),
                best_rejected_confidence_bps: best_bps,
            },
        );
        self.push_audit(&asset.asset_id, "离线静音占位替换", reason);
    }

    fn push_audit(&mut self, asset_id: &str, action: &str, detail: String) {
        self.audit_log.push(RelinkAuditRecord {
            asset_id: asset_id.to_string(),
            action: action.to_string(),
            detail,
        });
    }
}

pub fn evaluate_single_candidate(
    asset: &MissingMediaAsset,
    candidate: &CandidateMediaFile,
    config: &RelinkPolicyConfig,
) -> CandidateEvaluation {
    let mut hard_blocks = Vec::new();
    if !candidate.is_readable {
        hard_blocks.push(AutoRelinkBlockReason::UnreadableCandidateFile);
    }
    if candidate.frame_count == 0 {
        hard_blocks.push(AutoRelinkBlockReason::ZeroLengthCandidateAudio);
    }
    let requires_channel_remapping = asset.channels != candidate.channels;
    if config.thresholds.require_channel_compatibility_for_auto
        && !is_channel_layout_compatible(asset.channels, candidate.channels)
    {
        hard_blocks.push(AutoRelinkBlockReason::ChannelLayoutIncompatible);
    }
    let requires_runtime_resampling = asset.sample_rate_hz != candidate.sample_rate_hz;
    if requires_runtime_resampling && !config.thresholds.allow_sample_rate_resample_for_auto {
        hard_blocks.push(AutoRelinkBlockReason::SampleRateRequiresResample);
    }
    if asset.priority_tier == AssetPriorityTier::CriticalMasterStem
        && asset.format.is_lossless()
        && !candidate.format.is_lossless()
    {
        hard_blocks.push(AutoRelinkBlockReason::LossyReplacementForLosslessStem);
    }

    let is_exact_content_hash = matches!(
        (&asset.full_content_hash, &candidate.full_content_hash),
        (Some(a), Some(b)) if !a.is_all_zero() && a == b
    );
    let breakdown = DimensionScoreBreakdown {
        filename_similarity_bps: score_filename_similarity_bps(
            &asset.file_name,
            &candidate.file_name,
        ),
        exact_frame_length_bps: score_frame_length_bps(
            asset.frame_count,
            asset.sample_rate_hz,
            candidate.frame_count,
            candidate.sample_rate_hz,
            config.thresholds.max_frame_tolerance_samples,
        ),
        sample_rate_bps: score_sample_rate_bps(asset.sample_rate_hz, candidate.sample_rate_hz),
        channel_count_bps: score_channel_count_bps(asset.channels, candidate.channels),
        head_64kb_fingerprint_bps: asset.head_64kb.similarity_bps(&candidate.head_64kb),
        path_context_bonus_bps: score_path_context_similarity_bps(
            &asset.original_relative_path,
            &candidate.resolved_path,
        ),
    };
    let w = &config.weights;
    let total_confidence_bps = if is_exact_content_hash {
        BPS_SCALE
    } else {
        let sum: u64 = u64::from(breakdown.filename_similarity_bps)
            * u64::from(w.filename_similarity_bps)
            + u64::from(breakdown.exact_frame_length_bps) * u64::from(w.exact_frame_length_bps)
            + u64::from(breakdown.sample_rate_bps) * u64::from(w.sample_rate_bps)
            + u64::from(breakdown.channel_count_bps) * u64::from(w.channel_count_bps)
            + u64::from(breakdown.head_64kb_fingerprint_bps)
                * u64::from(w.head_64kb_fingerprint_bps);
        let base = (sum / u64::from(BPS_SCALE)) as u16;
        u16::min(
            base.saturating_add(u16::min(breakdown.path_context_bonus_bps / 25, 250)),
            9_950,
        )
    };
    let match_tier = if is_exact_content_hash {
        MatchTier::ExactContentHash
    } else if total_confidence_bps >= config.thresholds.auto_relink_min_confidence_bps
        && hard_blocks.is_empty()
    {
        MatchTier::HighConfidenceFuzzy
    } else if total_confidence_bps >= config.thresholds.ambiguity_queue_min_confidence_bps {
        MatchTier::AmbiguousFuzzy
    } else {
        MatchTier::BelowThreshold
    };

    CandidateEvaluation {
        candidate_id: candidate.candidate_id.clone(),
        resolved_path: candidate.resolved_path.clone(),
        match_tier,
        is_exact_content_hash,
        total_confidence_bps,
        breakdown,
        hard_blocks,
        requires_runtime_resampling,
        requires_channel_remapping,
    }
}

pub fn score_filename_similarity_bps(missing_name: &str, candidate_name: &str) -> u16 {
    let a = missing_name.trim().to_ascii_lowercase();
    let b = candidate_name.trim().to_ascii_lowercase();
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    if a == b {
        return BPS_SCALE;
    }
    let (a_stem, a_ext) = split_stem_and_ext(&a);
    let (b_stem, b_ext) = split_stem_and_ext(&b);
    let stem = ((u32::from(normalized_levenshtein_bps(a_stem, b_stem)) * 75
        + u32::from(jaccard_token_similarity_bps(a_stem, b_stem)) * 25)
        / 100) as u16;
    let ext_bonus: u16 = if !a_ext.is_empty() && a_ext == b_ext {
        400
    } else {
        0
    };
    u16::min(
        (((u32::from(stem) * 9_600) / u32::from(BPS_SCALE)) as u16).saturating_add(ext_bonus),
        9_900,
    )
}

pub fn score_frame_length_bps(
    missing_frames: u64,
    missing_sr_hz: u32,
    candidate_frames: u64,
    candidate_sr_hz: u32,
    max_tolerance_samples: u64,
) -> u16 {
    if missing_frames == 0 || candidate_frames == 0 {
        return 0;
    }
    if missing_sr_hz == candidate_sr_hz {
        let diff = missing_frames.abs_diff(candidate_frames);
        if diff == 0 {
            return BPS_SCALE;
        }
        if max_tolerance_samples > 0 && diff <= max_tolerance_samples {
            return (BPS_SCALE - ((diff * 1_000) / max_tolerance_samples) as u16).max(9_000);
        }
        return map_duration_diff_ppm_to_bps(
            (u128::from(diff) * 1_000_000u128)
                / u128::from(u64::max(missing_frames, candidate_frames)),
        );
    }
    if missing_sr_hz == 0 || candidate_sr_hz == 0 {
        return 0;
    }
    let dur_a = (u128::from(missing_frames) * 1_000_000u128) / u128::from(missing_sr_hz);
    let dur_b = (u128::from(candidate_frames) * 1_000_000u128) / u128::from(candidate_sr_hz);
    let max_us = u128::max(dur_a, dur_b);
    if max_us == 0 {
        0
    } else {
        u16::min(
            map_duration_diff_ppm_to_bps((dur_a.abs_diff(dur_b) * 1_000_000u128) / max_us),
            9_200,
        )
    }
}

pub fn score_sample_rate_bps(a: u32, b: u32) -> u16 {
    if a == 0 || b == 0 {
        0
    } else if a == b {
        BPS_SCALE
    } else if ((a % 44_100 == 0) && (b % 44_100 == 0)) || ((a % 48_000 == 0) && (b % 48_000 == 0)) {
        7_000
    } else if is_standard_daw_rate(a) && is_standard_daw_rate(b) {
        4_500
    } else {
        1_000
    }
}

pub fn score_channel_count_bps(a: u16, b: u16) -> u16 {
    if a == 0 || b == 0 {
        0
    } else if a == b {
        BPS_SCALE
    } else if (a == 1 && b == 2) || (a == 2 && b == 1) {
        5_000
    } else {
        0
    }
}

pub fn is_channel_layout_compatible(a: u16, b: u16) -> bool {
    a > 0 && a == b
}

pub fn score_path_context_similarity_bps(orig: &str, cand: &str) -> u16 {
    let a = extract_directory_tokens(orig);
    let b = extract_directory_tokens(cand);
    let u = a.union(&b).count();
    if a.is_empty() || b.is_empty() || u == 0 {
        0
    } else {
        ((a.intersection(&b).count() * usize::from(BPS_SCALE)) / u) as u16
    }
}

fn validate_media_common(
    id: &str,
    path: &str,
    name: &str,
    sr: u32,
    ch: u16,
    fp: &Head64KbFingerprint,
) -> Result<(), RelinkSpecError> {
    if id.trim().is_empty() || path.trim().is_empty() || name.trim().is_empty() {
        return Err(RelinkSpecError::InvalidParameter(
            "metadata",
            String::from("标识、路径与文件名不能为空"),
        ));
    }
    if !(MIN_VALID_SAMPLE_RATE_HZ..=MAX_VALID_SAMPLE_RATE_HZ).contains(&sr) {
        return Err(RelinkSpecError::InvalidParameter(
            "sample_rate_hz",
            format!("采样率 {} 赫兹非法", sr),
        ));
    }
    if ch == 0 || ch > MAX_SUPPORTED_CHANNELS {
        return Err(RelinkSpecError::InvalidParameter(
            "channels",
            format!("声道数 {} 非法", ch),
        ));
    }
    fp.validate()
}

fn is_standard_daw_rate(sr: u32) -> bool {
    matches!(
        sr,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
    )
}

fn map_duration_diff_ppm_to_bps(ppm: u128) -> u16 {
    if ppm == 0 {
        BPS_SCALE
    } else if ppm <= 500 {
        9_200
    } else if ppm <= 5_000 {
        (8_500u128.saturating_sub(((ppm - 500) * 2_200) / 4_500)) as u16
    } else if ppm <= 50_000 {
        (6_000u128.saturating_sub(((ppm - 5_000) * 4_000) / 45_000)) as u16
    } else {
        0
    }
}

fn split_stem_and_ext(lower: &str) -> (&str, &str) {
    match lower.rfind('.') {
        Some(i) if i > 0 && i + 1 < lower.len() => (&lower[..i], &lower[i + 1..]),
        _ => (lower, ""),
    }
}

fn normalized_levenshtein_bps(a: &str, b: &str) -> u16 {
    let (ac, bc): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (m, n) = (ac.len(), bc.len());
    if m == 0 && n == 0 {
        return BPS_SCALE;
    }
    if m == 0 || n == 0 {
        return 0;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr: Vec<usize> = vec![0; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = usize::from(ac[i - 1] != bc[j - 1]);
            curr[j] = usize::min(usize::min(prev[j] + 1, curr[j - 1] + 1), prev[j - 1] + cost);
        }
        prev.copy_from_slice(&curr);
    }
    let max_len = usize::max(m, n);
    ((max_len.saturating_sub(prev[n]) * usize::from(BPS_SCALE)) / max_len) as u16
}

fn jaccard_token_similarity_bps(a: &str, b: &str) -> u16 {
    let tok = |s: &str| -> BTreeSet<String> {
        s.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(|t| t.to_ascii_lowercase())
            .collect()
    };
    let (sa, sb) = (tok(a), tok(b));
    let u = sa.union(&sb).count();
    if u == 0 {
        BPS_SCALE
    } else {
        ((sa.intersection(&sb).count() * usize::from(BPS_SCALE)) / u) as u16
    }
}

fn extract_directory_tokens(path: &str) -> BTreeSet<String> {
    let norm = path.replace('\\', "/");
    let parts: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() <= 1 {
        return BTreeSet::new();
    }
    parts[..parts.len() - 1]
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect()
}

fn sort_evaluations_deterministic(evaluations: &mut [CandidateEvaluation]) {
    evaluations.sort_by(|a, b| {
        b.is_exact_content_hash
            .cmp(&a.is_exact_content_hash)
            .then_with(|| a.has_hard_blocks().cmp(&b.has_hard_blocks()))
            .then_with(|| b.total_confidence_bps.cmp(&a.total_confidence_bps))
            .then_with(|| {
                b.breakdown
                    .head_64kb_fingerprint_bps
                    .cmp(&a.breakdown.head_64kb_fingerprint_bps)
            })
            .then_with(|| {
                b.breakdown
                    .exact_frame_length_bps
                    .cmp(&a.breakdown.exact_frame_length_bps)
            })
            .then_with(|| {
                b.breakdown
                    .path_context_bonus_bps
                    .cmp(&a.breakdown.path_context_bonus_bps)
            })
            .then_with(|| a.candidate_id.cmp(&b.candidate_id))
    });
}

#[cfg(test)]
mod tests;
