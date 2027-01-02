use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_PARALLEL_JOBS_LIMIT: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_FRAME_TOLERANCE: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SrcRelinkError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    IdenticalSampleRate {
        rate_hz: u32,
    },
    EmptyAssetId,
    DuplicateAssetId {
        asset_id: String,
    },
    EmptyAssetPath {
        asset_id: String,
    },
    InvalidChannelCount {
        asset_id: String,
        channels: u16,
    },
    ZeroFrameCount {
        asset_id: String,
    },
    MissingAssetReference {
        clip_id: String,
        asset_id: String,
    },
    DuplicateClipId {
        clip_id: String,
    },
    InvalidClipRange {
        clip_id: String,
        source_in: u64,
        source_out: u64,
        asset_frames: u64,
    },
    InvalidFadeRange {
        clip_id: String,
        fade_in: u64,
        fade_out: u64,
        clip_len: u64,
    },
    InvalidBatchConfig {
        reason: String,
    },
    AssetNotFoundInPlan {
        asset_id: String,
    },
    InvalidTaskTransition {
        asset_id: String,
        from: TaskStatus,
        to: TaskStatus,
    },
    OutputVerificationFailed {
        asset_id: String,
        reason: String,
    },
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },
    MissingOfflineSourceAssets {
        count: usize,
    },
    ReadOnlySourceBlocked {
        asset_id: String,
    },
    RelinkCommitRejected {
        reason: String,
    },
    RollbackFailed {
        reason: String,
    },
    OutputPathCollision {
        path: String,
    },
}

impl fmt::Display for SrcRelinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出支持范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::IdenticalSampleRate { rate_hz } => {
                write!(
                    f,
                    "源采样率与目标采样率相同（均为 {rate_hz} Hz），无需执行转换"
                )
            }
            Self::EmptyAssetId => write!(f, "素材标识不能为空"),
            Self::DuplicateAssetId { asset_id } => {
                write!(f, "检测到重复的素材标识：{asset_id}")
            }
            Self::EmptyAssetPath { asset_id } => {
                write!(f, "素材 {asset_id} 的文件路径不能为空")
            }
            Self::InvalidChannelCount { asset_id, channels } => {
                write!(f, "素材 {asset_id} 的声道数无效：{channels}")
            }
            Self::ZeroFrameCount { asset_id } => {
                write!(f, "素材 {asset_id} 的采样帧数必须大于 0")
            }
            Self::MissingAssetReference { clip_id, asset_id } => {
                write!(f, "片段 {clip_id} 引用的素材 {asset_id} 不存在")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "检测到重复的片段标识：{clip_id}")
            }
            Self::InvalidClipRange {
                clip_id,
                source_in,
                source_out,
                asset_frames,
            } => write!(
                f,
                "片段 {clip_id} 的源区间 [{source_in}, {source_out}) 越界，素材总帧数为 {asset_frames}"
            ),
            Self::InvalidFadeRange {
                clip_id,
                fade_in,
                fade_out,
                clip_len,
            } => write!(
                f,
                "片段 {clip_id} 的淡入/淡出帧数（{fade_in}/{fade_out}）超过片段长度 {clip_len}"
            ),
            Self::InvalidBatchConfig { reason } => {
                write!(f, "批处理配置无效：{reason}")
            }
            Self::AssetNotFoundInPlan { asset_id } => {
                write!(f, "批处理计划中未找到素材：{asset_id}")
            }
            Self::InvalidTaskTransition { asset_id, from, to } => write!(
                f,
                "素材 {asset_id} 的任务状态不允许从 {} 变更为 {}",
                from.label_zh(),
                to.label_zh()
            ),
            Self::OutputVerificationFailed { asset_id, reason } => {
                write!(f, "素材 {asset_id} 的重采样输出校验失败：{reason}")
            }
            Self::InsufficientDiskSpace {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "目标磁盘可用空间不足：预计需要 {required_bytes} 字节，当前可用 {available_bytes} 字节"
            ),
            Self::MissingOfflineSourceAssets { count } => {
                write!(f, "存在 {count} 个离线缺失的源素材，已阻止启动转换")
            }
            Self::ReadOnlySourceBlocked { asset_id } => {
                write!(f, "素材 {asset_id} 为只读来源且当前策略禁止派生副本转换")
            }
            Self::RelinkCommitRejected { reason } => {
                write!(f, "重链接事务提交被拒绝：{reason}")
            }
            Self::RollbackFailed { reason } => {
                write!(f, "重链接事务回滚失败：{reason}")
            }
            Self::OutputPathCollision { path } => {
                write!(f, "目标输出路径发生冲突：{path}")
            }
        }
    }
}

impl std::error::Error for SrcRelinkError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(u32);

impl SampleRateHz {
    pub fn new(rate_hz: u32) -> Result<Self, SrcRelinkError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
            return Err(SrcRelinkError::InvalidSampleRate { rate_hz });
        }
        Ok(Self(rate_hz))
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn is_standard_daw_rate(self) -> bool {
        matches!(
            self.0,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
        )
    }

    pub fn is_44k1_family(self) -> bool {
        self.0.is_multiple_of(44_100)
    }

    pub fn is_48k_family(self) -> bool {
        self.0.is_multiple_of(48_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatioFamily {
    Identity,
    IntegerUpsample,
    IntegerDownsample,
    SameClockFamily,
    CrossClockFamily,
}

impl RatioFamily {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Identity => "同采样率恒等",
            Self::IntegerUpsample => "整数倍升采样",
            Self::IntegerDownsample => "整数倍降采样",
            Self::SameClockFamily => "同族分数比转换",
            Self::CrossClockFamily => "跨时钟族转换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRoundingPolicy {
    RoundNearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResampleRatio {
    numerator: u64,
    denominator: u64,
    family: RatioFamily,
}

impl ResampleRatio {
    pub fn between(source: SampleRateHz, target: SampleRateHz) -> Self {
        let s = u64::from(source.value());
        let t = u64::from(target.value());
        let divisor = gcd_u64(t, s);
        let numerator = t / divisor;
        let denominator = s / divisor;
        let family = if source == target {
            RatioFamily::Identity
        } else if denominator == 1 {
            RatioFamily::IntegerUpsample
        } else if numerator == 1 {
            RatioFamily::IntegerDownsample
        } else if (source.is_44k1_family() && target.is_44k1_family())
            || (source.is_48k_family() && target.is_48k_family())
        {
            RatioFamily::SameClockFamily
        } else {
            RatioFamily::CrossClockFamily
        };
        Self {
            numerator,
            denominator,
            family,
        }
    }

    pub fn numerator(self) -> u64 {
        self.numerator
    }

    pub fn denominator(self) -> u64 {
        self.denominator
    }

    pub fn family(self) -> RatioFamily {
        self.family
    }

    pub fn as_f64(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    pub fn convert_frames(self, frames: u64, rounding: FrameRoundingPolicy) -> u64 {
        let num = u128::from(frames).saturating_mul(u128::from(self.numerator));
        let den = u128::from(self.denominator);
        let converted = match rounding {
            FrameRoundingPolicy::Floor => num / den,
            FrameRoundingPolicy::Ceil => num.div_ceil(den),
            FrameRoundingPolicy::RoundNearest => (num + (den / 2)) / den,
        };
        converted.min(u128::from(u64::MAX)) as u64
    }

    pub fn cost_multiplier(self) -> u32 {
        match self.family {
            RatioFamily::Identity => 0,
            RatioFamily::IntegerUpsample => 12,
            RatioFamily::IntegerDownsample => 14,
            RatioFamily::SameClockFamily => 18,
            RatioFamily::CrossClockFamily => 26,
        }
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Pcm16,
    Pcm24,
    Float32,
    Float64,
}

impl BitDepth {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pcm16 => "16 位整型 PCM",
            Self::Pcm24 => "24 位整型 PCM",
            Self::Float32 => "32 位浮点 PCM",
            Self::Float64 => "64 位浮点 PCM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DitherMode {
    None,
    Rectangular,
    TriangularTpdf,
    NoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleQuality {
    DraftLinear,
    BalancedSinc64,
    MasteringSinc256,
    UltraLinearPhase512,
}

impl ResampleQuality {
    pub fn sinc_taps(self) -> u32 {
        match self {
            Self::DraftLinear => 2,
            Self::BalancedSinc64 => 64,
            Self::MasteringSinc256 => 256,
            Self::UltraLinearPhase512 => 512,
        }
    }

    pub fn latency_samples(self) -> u32 {
        match self {
            Self::DraftLinear => 0,
            Self::BalancedSinc64 => 32,
            Self::MasteringSinc256 => 128,
            Self::UltraLinearPhase512 => 256,
        }
    }

    pub fn cpu_weight(self) -> u32 {
        match self {
            Self::DraftLinear => 1,
            Self::BalancedSinc64 => 4,
            Self::MasteringSinc256 => 10,
            Self::UltraLinearPhase512 => 20,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DraftLinear => "草稿线性插值",
            Self::BalancedSinc64 => "均衡 64 抽头 Sinc",
            Self::MasteringSinc256 => "母带 256 抽头 Sinc",
            Self::UltraLinearPhase512 => "极致线性相位 512 抽头 Sinc",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionMode {
    KeepPitchAndDurationResample,
    InterpretSampleRateNoResample,
    SkipAlreadyMatching,
    ExternalManaged,
}

impl ConversionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeepPitchAndDurationResample => "保持音高与时长（离线重采样）",
            Self::InterpretSampleRateNoResample => "仅重解释采样率（变速变调）",
            Self::SkipAlreadyMatching => "已匹配目标采样率（跳过）",
            Self::ExternalManaged => "外部托管（仅记录）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulingOrder {
    ActiveTimelineFirst,
    LargestFirst,
    SmallestFirst,
    AlphabeticalId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitPolicy {
    AllOrNothing,
    CommitVerifiedKeepFailedOnOldRate,
    AllowPartialWithWarning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioAssetRecord {
    pub asset_id: String,
    pub path: String,
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepth,
    pub channels: u16,
    pub frame_count: u64,
    pub content_checksum: u64,
    pub is_offline_missing: bool,
    pub is_read_only: bool,
    pub is_external_managed: bool,
    pub tags: BTreeSet<String>,
}

impl AudioAssetRecord {
    pub fn validate(&self) -> Result<(), SrcRelinkError> {
        if self.asset_id.trim().is_empty() {
            return Err(SrcRelinkError::EmptyAssetId);
        }
        if self.path.trim().is_empty() {
            return Err(SrcRelinkError::EmptyAssetPath {
                asset_id: self.asset_id.clone(),
            });
        }
        if self.channels == 0 {
            return Err(SrcRelinkError::InvalidChannelCount {
                asset_id: self.asset_id.clone(),
                channels: self.channels,
            });
        }
        if self.frame_count == 0 {
            return Err(SrcRelinkError::ZeroFrameCount {
                asset_id: self.asset_id.clone(),
            });
        }
        Ok(())
    }

    pub fn pcm_payload_bytes(&self) -> u64 {
        self.frame_count
            .saturating_mul(u64::from(self.channels))
            .saturating_mul(self.bit_depth.bytes_per_sample())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClipRef {
    pub clip_id: String,
    pub track_id: String,
    pub asset_id: String,
    pub timeline_start_frame: u64,
    pub source_in_frame: u64,
    pub source_out_frame: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub warp_enabled: bool,
}

impl TimelineClipRef {
    pub fn clip_len_frames(&self) -> u64 {
        self.source_out_frame.saturating_sub(self.source_in_frame)
    }

    pub fn validate_against(&self, asset: &AudioAssetRecord) -> Result<(), SrcRelinkError> {
        if self.source_in_frame >= self.source_out_frame
            || self.source_out_frame > asset.frame_count
        {
            return Err(SrcRelinkError::InvalidClipRange {
                clip_id: self.clip_id.clone(),
                source_in: self.source_in_frame,
                source_out: self.source_out_frame,
                asset_frames: asset.frame_count,
            });
        }
        let len = self.clip_len_frames();
        if self.fade_in_frames.saturating_add(self.fade_out_frames) > len {
            return Err(SrcRelinkError::InvalidFadeRange {
                clip_id: self.clip_id.clone(),
                fade_in: self.fade_in_frames,
                fade_out: self.fade_out_frames,
                clip_len: len,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSnapshot {
    pub project_id: String,
    pub project_dir: String,
    pub sample_rate: SampleRateHz,
    pub revision: u64,
    pub assets: BTreeMap<String, AudioAssetRecord>,
    pub clips: BTreeMap<String, TimelineClipRef>,
}

impl ProjectSnapshot {
    pub fn new(
        project_id: impl Into<String>,
        project_dir: impl Into<String>,
        sample_rate: SampleRateHz,
    ) -> Self {
        Self {
            project_id: project_id.into(),
            project_dir: project_dir.into(),
            sample_rate,
            revision: 1,
            assets: BTreeMap::new(),
            clips: BTreeMap::new(),
        }
    }

    pub fn register_asset(&mut self, asset: AudioAssetRecord) -> Result<(), SrcRelinkError> {
        asset.validate()?;
        if self.assets.contains_key(&asset.asset_id) {
            return Err(SrcRelinkError::DuplicateAssetId {
                asset_id: asset.asset_id,
            });
        }
        self.assets.insert(asset.asset_id.clone(), asset);
        Ok(())
    }

    pub fn register_clip(&mut self, clip: TimelineClipRef) -> Result<(), SrcRelinkError> {
        if self.clips.contains_key(&clip.clip_id) {
            return Err(SrcRelinkError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        let asset = self.assets.get(&clip.asset_id).ok_or_else(|| {
            SrcRelinkError::MissingAssetReference {
                clip_id: clip.clip_id.clone(),
                asset_id: clip.asset_id.clone(),
            }
        })?;
        clip.validate_against(asset)?;
        self.clips.insert(clip.clip_id.clone(), clip);
        Ok(())
    }

    pub fn clip_refs_by_asset(&self) -> BTreeMap<String, Vec<String>> {
        let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (clip_id, clip) in &self.clips {
            map.entry(clip.asset_id.clone())
                .or_default()
                .push(clip_id.clone());
        }
        map
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_str(hash, &self.project_id);
        hash = fnv_update_str(hash, &self.project_dir);
        hash = fnv_update_u64(hash, u64::from(self.sample_rate.value()));
        hash = fnv_update_u64(hash, self.revision);
        for (id, asset) in &self.assets {
            hash = fnv_update_str(hash, id);
            hash = fnv_update_str(hash, &asset.path);
            hash = fnv_update_u64(hash, u64::from(asset.sample_rate.value()));
            hash = fnv_update_u64(hash, u64::from(asset.channels));
            hash = fnv_update_u64(hash, asset.frame_count);
            hash = fnv_update_u64(hash, asset.content_checksum);
            hash = fnv_update_u64(hash, asset.bit_depth.bytes_per_sample());
        }
        for (id, clip) in &self.clips {
            hash = fnv_update_str(hash, id);
            hash = fnv_update_str(hash, &clip.asset_id);
            hash = fnv_update_u64(hash, clip.timeline_start_frame);
            hash = fnv_update_u64(hash, clip.source_in_frame);
            hash = fnv_update_u64(hash, clip.source_out_frame);
            hash = fnv_update_u64(hash, clip.fade_in_frames);
            hash = fnv_update_u64(hash, clip.fade_out_frames);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchConversionPolicy {
    pub quality: ResampleQuality,
    pub target_bit_depth: Option<BitDepth>,
    pub dither_mode: DitherMode,
    pub rounding: FrameRoundingPolicy,
    pub default_mode: ConversionMode,
    pub scheduling_order: SchedulingOrder,
    pub commit_policy: CommitPolicy,
    pub only_active_timeline_assets: bool,
    pub preserve_original_files: bool,
    pub allow_derive_copy_for_read_only: bool,
    pub block_on_missing_offline_assets: bool,
    pub max_parallel_jobs: usize,
    pub memory_budget_bytes: u64,
    pub available_disk_bytes: u64,
    pub disk_safety_margin_bytes: u64,
    pub frame_tolerance: u64,
    pub output_subdir_prefix: String,
}

impl Default for BatchConversionPolicy {
    fn default() -> Self {
        Self {
            quality: ResampleQuality::MasteringSinc256,
            target_bit_depth: None,
            dither_mode: DitherMode::TriangularTpdf,
            rounding: FrameRoundingPolicy::RoundNearest,
            default_mode: ConversionMode::KeepPitchAndDurationResample,
            scheduling_order: SchedulingOrder::ActiveTimelineFirst,
            commit_policy: CommitPolicy::AllOrNothing,
            only_active_timeline_assets: false,
            preserve_original_files: true,
            allow_derive_copy_for_read_only: true,
            block_on_missing_offline_assets: true,
            max_parallel_jobs: 4,
            memory_budget_bytes: 512 * 1024 * 1024,
            available_disk_bytes: 10 * 1024 * 1024 * 1024,
            disk_safety_margin_bytes: 64 * 1024 * 1024,
            frame_tolerance: DEFAULT_FRAME_TOLERANCE,
            output_subdir_prefix: String::from("Audio Files/Converted"),
        }
    }
}

impl BatchConversionPolicy {
    pub fn validate(&self) -> Result<(), SrcRelinkError> {
        if self.max_parallel_jobs == 0 || self.max_parallel_jobs > MAX_PARALLEL_JOBS_LIMIT {
            return Err(SrcRelinkError::InvalidBatchConfig {
                reason: format!("并发任务数必须介于 1..={MAX_PARALLEL_JOBS_LIMIT} 之间"),
            });
        }
        if self.memory_budget_bytes == 0 {
            return Err(SrcRelinkError::InvalidBatchConfig {
                reason: String::from("内存预算必须大于 0 字节"),
            });
        }
        if self.output_subdir_prefix.trim().is_empty() {
            return Err(SrcRelinkError::InvalidBatchConfig {
                reason: String::from("输出子目录前缀不能为空"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Queued,
    Running,
    Verifying,
    Completed,
    Failed,
    Skipped,
    Cancelled,
    RolledBack,
}

impl TaskStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Skipped | Self::Cancelled | Self::RolledBack
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "待处理",
            Self::Queued => "已入队",
            Self::Running => "转换中",
            Self::Verifying => "校验中",
            Self::Completed => "已完成",
            Self::Failed => "失败",
            Self::Skipped => "已跳过",
            Self::Cancelled => "已取消",
            Self::RolledBack => "已回滚",
        }
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (
                Self::Pending,
                Self::Queued | Self::Skipped | Self::Cancelled
            ) | (Self::Queued, Self::Running | Self::Cancelled)
                | (
                    Self::Running,
                    Self::Verifying | Self::Failed | Self::Cancelled
                )
                | (Self::Verifying, Self::Completed | Self::Failed)
                | (Self::Completed, Self::RolledBack)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetConversionTask {
    pub asset_id: String,
    pub source_path: String,
    pub target_path: String,
    pub source_rate: SampleRateHz,
    pub target_rate: SampleRateHz,
    pub ratio: ResampleRatio,
    pub mode: ConversionMode,
    pub source_bit_depth: BitDepth,
    pub target_bit_depth: BitDepth,
    pub dither_applied: DitherMode,
    pub channels: u16,
    pub source_frames: u64,
    pub expected_target_frames: u64,
    pub estimated_output_bytes: u64,
    pub estimated_memory_bytes: u64,
    pub cpu_cost_score: u64,
    pub referenced_clip_ids: Vec<String>,
    pub priority_rank: usize,
    pub status: TaskStatus,
    pub actual_target_frames: Option<u64>,
    pub output_checksum: Option<u64>,
    pub error_message_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreFlightCheckReport {
    pub total_assets: usize,
    pub tasks_to_convert: usize,
    pub skipped_matching: usize,
    pub skipped_unreferenced: usize,
    pub external_managed_count: usize,
    pub missing_offline_ids: Vec<String>,
    pub read_only_ids: Vec<String>,
    pub estimated_output_bytes: u64,
    pub required_disk_with_margin_bytes: u64,
    pub available_disk_bytes: u64,
    pub effective_parallel_jobs: usize,
    pub disk_space_sufficient: bool,
    pub warnings_zh: Vec<String>,
    pub blockers_zh: Vec<String>,
}

impl PreFlightCheckReport {
    pub fn is_ready(&self) -> bool {
        self.blockers_zh.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchConversionPlan {
    pub source_project_rate: SampleRateHz,
    pub target_project_rate: SampleRateHz,
    pub project_ratio: ResampleRatio,
    pub pre_flight: PreFlightCheckReport,
    pub ordered_asset_ids: Vec<String>,
    pub tasks: BTreeMap<String, AssetConversionTask>,
    pub plan_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputVerificationInput {
    pub actual_sample_rate: SampleRateHz,
    pub actual_frame_count: u64,
    pub actual_channels: u16,
    pub output_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkAssetEntry {
    pub asset_id: String,
    pub old_path: String,
    pub new_path: String,
    pub old_rate: SampleRateHz,
    pub new_rate: SampleRateHz,
    pub old_bit_depth: BitDepth,
    pub new_bit_depth: BitDepth,
    pub old_frame_count: u64,
    pub new_frame_count: u64,
    pub old_checksum: u64,
    pub new_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkClipEntry {
    pub clip_id: String,
    pub asset_id: String,
    pub old_timeline_start: u64,
    pub new_timeline_start: u64,
    pub old_source_in: u64,
    pub new_source_in: u64,
    pub old_source_out: u64,
    pub new_source_out: u64,
    pub old_fade_in: u64,
    pub new_fade_in: u64,
    pub old_fade_out: u64,
    pub new_fade_out: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkTransaction {
    pub transaction_id: String,
    pub pre_commit_checksum: u64,
    pub post_commit_checksum: u64,
    pub pre_commit_rate: SampleRateHz,
    pub post_commit_rate: SampleRateHz,
    pub pre_commit_revision: u64,
    pub committed: bool,
    pub rolled_back: bool,
    pub asset_entries: Vec<RelinkAssetEntry>,
    pub clip_entries: Vec<RelinkClipEntry>,
    pub backup_snapshot: ProjectSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchProgressSnapshot {
    pub total_tasks: usize,
    pub pending_count: usize,
    pub queued_count: usize,
    pub running_count: usize,
    pub verifying_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
    pub skipped_count: usize,
    pub cancelled_count: usize,
    pub rolled_back_count: usize,
    pub estimated_total_bytes: u64,
    pub completed_bytes: u64,
    pub completion_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationAuditReport {
    pub project_id: String,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub ratio_label_zh: &'static str,
    pub converted_assets: usize,
    pub skipped_assets: usize,
    pub failed_assets: usize,
    pub relinked_clips: usize,
    pub committed: bool,
    pub rolled_back: bool,
    pub health_score_bps: u32,
    pub pre_checksum: u64,
    pub post_checksum: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct SampleRateMigrationCoordinator {
    policy: BatchConversionPolicy,
    plan: BatchConversionPlan,
    transaction: Option<RelinkTransaction>,
}

impl SampleRateMigrationCoordinator {
    pub fn build(
        snapshot: &ProjectSnapshot,
        target_rate: SampleRateHz,
        policy: BatchConversionPolicy,
    ) -> Result<Self, SrcRelinkError> {
        policy.validate()?;
        if snapshot.sample_rate == target_rate {
            return Err(SrcRelinkError::IdenticalSampleRate {
                rate_hz: target_rate.value(),
            });
        }

        let clip_refs = snapshot.clip_refs_by_asset();
        let project_ratio = ResampleRatio::between(snapshot.sample_rate, target_rate);
        let mut missing_offline_ids = Vec::new();
        let mut read_only_ids = Vec::new();
        let mut warnings_zh = Vec::new();
        let mut blockers_zh = Vec::new();
        let mut tasks = BTreeMap::new();
        let mut used_output_paths = BTreeSet::new();

        let mut tasks_to_convert = 0usize;
        let mut skipped_matching = 0usize;
        let mut skipped_unreferenced = 0usize;
        let mut external_managed_count = 0usize;
        let mut estimated_output_bytes = 0u64;
        let mut max_task_memory_bytes = 1u64;

        for (asset_id, asset) in &snapshot.assets {
            asset.validate()?;
            let refs = clip_refs.get(asset_id).cloned().unwrap_or_default();
            let ratio = ResampleRatio::between(asset.sample_rate, target_rate);

            if asset.is_offline_missing {
                missing_offline_ids.push(asset_id.clone());
                if policy.block_on_missing_offline_assets {
                    blockers_zh.push(format!("离线素材缺失：{asset_id}"));
                } else {
                    warnings_zh.push(format!("离线素材缺失（已标记跳过）：{asset_id}"));
                }
            }

            if asset.is_read_only {
                read_only_ids.push(asset_id.clone());
                if !policy.allow_derive_copy_for_read_only {
                    return Err(SrcRelinkError::ReadOnlySourceBlocked {
                        asset_id: asset_id.clone(),
                    });
                }
                warnings_zh.push(format!("只读素材将生成独立重采样副本：{asset_id}"));
            }

            let target_bit_depth = policy.target_bit_depth.unwrap_or(asset.bit_depth);
            let dither_applied = if !target_bit_depth.is_float()
                && (asset.bit_depth.is_float()
                    || target_bit_depth.bytes_per_sample() < asset.bit_depth.bytes_per_sample())
            {
                policy.dither_mode
            } else {
                DitherMode::None
            };

            let (
                mode,
                initial_status,
                target_path,
                expected_frames,
                out_bytes,
                mem_bytes,
                cpu_cost,
            ) = if asset.is_offline_missing {
                (
                    policy.default_mode,
                    TaskStatus::Skipped,
                    asset.path.clone(),
                    asset.frame_count,
                    0,
                    0,
                    0,
                )
            } else if asset.is_external_managed {
                external_managed_count += 1;
                (
                    ConversionMode::ExternalManaged,
                    TaskStatus::Skipped,
                    asset.path.clone(),
                    asset.frame_count,
                    0,
                    0,
                    0,
                )
            } else if policy.only_active_timeline_assets && refs.is_empty() {
                skipped_unreferenced += 1;
                (
                    policy.default_mode,
                    TaskStatus::Skipped,
                    asset.path.clone(),
                    asset.frame_count,
                    0,
                    0,
                    0,
                )
            } else if asset.sample_rate == target_rate && target_bit_depth == asset.bit_depth {
                skipped_matching += 1;
                (
                    ConversionMode::SkipAlreadyMatching,
                    TaskStatus::Skipped,
                    asset.path.clone(),
                    asset.frame_count,
                    0,
                    0,
                    0,
                )
            } else {
                let expected = match policy.default_mode {
                    ConversionMode::KeepPitchAndDurationResample => {
                        ratio.convert_frames(asset.frame_count, policy.rounding)
                    }
                    ConversionMode::InterpretSampleRateNoResample
                    | ConversionMode::SkipAlreadyMatching
                    | ConversionMode::ExternalManaged => asset.frame_count,
                };
                let bytes = expected
                    .saturating_mul(u64::from(asset.channels))
                    .saturating_mul(target_bit_depth.bytes_per_sample());
                let mem = (asset.pcm_payload_bytes().max(bytes) / 4).max(64 * 1024);
                let cost = (asset.frame_count / 1024)
                    .max(1)
                    .saturating_mul(u64::from(ratio.cost_multiplier().max(1)))
                    .saturating_mul(u64::from(policy.quality.cpu_weight()));
                let path = build_converted_output_path(
                    &snapshot.project_dir,
                    &policy.output_subdir_prefix,
                    &asset.path,
                    target_rate,
                );
                if !used_output_paths.insert(path.clone()) {
                    return Err(SrcRelinkError::OutputPathCollision { path });
                }
                tasks_to_convert += 1;
                estimated_output_bytes = estimated_output_bytes.saturating_add(bytes);
                max_task_memory_bytes = max_task_memory_bytes.max(mem);
                (
                    policy.default_mode,
                    TaskStatus::Pending,
                    path,
                    expected,
                    bytes,
                    mem,
                    cost,
                )
            };

            tasks.insert(
                asset_id.clone(),
                AssetConversionTask {
                    asset_id: asset_id.clone(),
                    source_path: asset.path.clone(),
                    target_path,
                    source_rate: asset.sample_rate,
                    target_rate,
                    ratio,
                    mode,
                    source_bit_depth: asset.bit_depth,
                    target_bit_depth,
                    dither_applied,
                    channels: asset.channels,
                    source_frames: asset.frame_count,
                    expected_target_frames: expected_frames,
                    estimated_output_bytes: out_bytes,
                    estimated_memory_bytes: mem_bytes,
                    cpu_cost_score: cpu_cost,
                    referenced_clip_ids: refs,
                    priority_rank: 0,
                    status: initial_status,
                    actual_target_frames: None,
                    output_checksum: None,
                    error_message_zh: None,
                },
            );
        }

        let required_disk_with_margin_bytes =
            estimated_output_bytes.saturating_add(policy.disk_safety_margin_bytes);
        let disk_space_sufficient = policy.available_disk_bytes >= required_disk_with_margin_bytes;
        if !disk_space_sufficient {
            blockers_zh.push(format!(
                "磁盘空间不足：需要 {required_disk_with_margin_bytes} 字节，可用 {} 字节",
                policy.available_disk_bytes
            ));
        }

        let mem_capped_jobs = (policy.memory_budget_bytes / max_task_memory_bytes).max(1) as usize;
        let effective_parallel_jobs = policy
            .max_parallel_jobs
            .min(mem_capped_jobs)
            .min(tasks_to_convert.max(1));

        let mut ordered_asset_ids: Vec<String> = tasks.keys().cloned().collect();
        ordered_asset_ids.sort_by(|a, b| {
            let ta = &tasks[a];
            let tb = &tasks[b];
            match policy.scheduling_order {
                SchedulingOrder::ActiveTimelineFirst => {
                    let a_active = !ta.referenced_clip_ids.is_empty();
                    let b_active = !tb.referenced_clip_ids.is_empty();
                    b_active
                        .cmp(&a_active)
                        .then_with(|| {
                            tb.referenced_clip_ids
                                .len()
                                .cmp(&ta.referenced_clip_ids.len())
                        })
                        .then_with(|| a.cmp(b))
                }
                SchedulingOrder::LargestFirst => tb
                    .estimated_output_bytes
                    .cmp(&ta.estimated_output_bytes)
                    .then_with(|| a.cmp(b)),
                SchedulingOrder::SmallestFirst => ta
                    .estimated_output_bytes
                    .cmp(&tb.estimated_output_bytes)
                    .then_with(|| a.cmp(b)),
                SchedulingOrder::AlphabeticalId => a.cmp(b),
            }
        });

        for (idx, asset_id) in ordered_asset_ids.iter().enumerate() {
            if let Some(task) = tasks.get_mut(asset_id) {
                task.priority_rank = idx;
            }
        }

        let mut plan_checksum = FNV_OFFSET_BASIS;
        plan_checksum = fnv_update_u64(plan_checksum, u64::from(snapshot.sample_rate.value()));
        plan_checksum = fnv_update_u64(plan_checksum, u64::from(target_rate.value()));
        for id in &ordered_asset_ids {
            let task = &tasks[id];
            plan_checksum = fnv_update_str(plan_checksum, id);
            plan_checksum = fnv_update_str(plan_checksum, &task.target_path);
            plan_checksum = fnv_update_u64(plan_checksum, task.expected_target_frames);
            plan_checksum = fnv_update_u64(plan_checksum, task.estimated_output_bytes);
        }

        let pre_flight = PreFlightCheckReport {
            total_assets: snapshot.assets.len(),
            tasks_to_convert,
            skipped_matching,
            skipped_unreferenced,
            external_managed_count,
            missing_offline_ids,
            read_only_ids,
            estimated_output_bytes,
            required_disk_with_margin_bytes,
            available_disk_bytes: policy.available_disk_bytes,
            effective_parallel_jobs,
            disk_space_sufficient,
            warnings_zh,
            blockers_zh,
        };

        let plan = BatchConversionPlan {
            source_project_rate: snapshot.sample_rate,
            target_project_rate: target_rate,
            project_ratio,
            pre_flight,
            ordered_asset_ids,
            tasks,
            plan_checksum,
        };

        Ok(Self {
            policy,
            plan,
            transaction: None,
        })
    }

    pub fn plan(&self) -> &BatchConversionPlan {
        &self.plan
    }

    pub fn policy(&self) -> &BatchConversionPolicy {
        &self.policy
    }

    pub fn transaction(&self) -> Option<&RelinkTransaction> {
        self.transaction.as_ref()
    }

    pub fn ensure_pre_flight_ready(&self) -> Result<(), SrcRelinkError> {
        if !self.plan.pre_flight.disk_space_sufficient {
            return Err(SrcRelinkError::InsufficientDiskSpace {
                required_bytes: self.plan.pre_flight.required_disk_with_margin_bytes,
                available_bytes: self.plan.pre_flight.available_disk_bytes,
            });
        }
        if self.policy.block_on_missing_offline_assets
            && !self.plan.pre_flight.missing_offline_ids.is_empty()
        {
            return Err(SrcRelinkError::MissingOfflineSourceAssets {
                count: self.plan.pre_flight.missing_offline_ids.len(),
            });
        }
        Ok(())
    }

    pub fn transition_task(
        &mut self,
        asset_id: &str,
        to: TaskStatus,
    ) -> Result<(), SrcRelinkError> {
        let task = self.plan.tasks.get_mut(asset_id).ok_or_else(|| {
            SrcRelinkError::AssetNotFoundInPlan {
                asset_id: asset_id.to_string(),
            }
        })?;
        let from = task.status;
        if !from.can_transition_to(to) {
            return Err(SrcRelinkError::InvalidTaskTransition {
                asset_id: asset_id.to_string(),
                from,
                to,
            });
        }
        task.status = to;
        Ok(())
    }

    pub fn complete_and_verify_task(
        &mut self,
        asset_id: &str,
        output: OutputVerificationInput,
    ) -> Result<(), SrcRelinkError> {
        let tolerance = self.policy.frame_tolerance;
        let expected_rate;
        let expected_frames;
        let expected_channels;
        {
            let task = self.plan.tasks.get(asset_id).ok_or_else(|| {
                SrcRelinkError::AssetNotFoundInPlan {
                    asset_id: asset_id.to_string(),
                }
            })?;
            expected_rate = task.target_rate;
            expected_frames = task.expected_target_frames;
            expected_channels = task.channels;
        }

        self.transition_task(asset_id, TaskStatus::Verifying)?;

        if output.actual_sample_rate != expected_rate {
            return self.record_task_failure(
                asset_id,
                format!(
                    "输出采样率不符：期望 {} Hz，实际 {} Hz",
                    expected_rate.value(),
                    output.actual_sample_rate.value()
                ),
            );
        }
        if output.actual_channels != expected_channels {
            return self.record_task_failure(
                asset_id,
                format!(
                    "输出声道数不符：期望 {expected_channels}，实际 {}",
                    output.actual_channels
                ),
            );
        }
        let frame_diff = output.actual_frame_count.abs_diff(expected_frames);
        if frame_diff > tolerance {
            return self.record_task_failure(
                asset_id,
                format!(
                    "输出帧数偏差超限：期望 {expected_frames}，实际 {}，允许偏差 {tolerance}",
                    output.actual_frame_count
                ),
            );
        }
        if output.output_checksum == 0 {
            return self.record_task_failure(asset_id, String::from("输出校验和不能为 0"));
        }

        let task = self.plan.tasks.get_mut(asset_id).ok_or_else(|| {
            SrcRelinkError::AssetNotFoundInPlan {
                asset_id: asset_id.to_string(),
            }
        })?;
        task.actual_target_frames = Some(output.actual_frame_count);
        task.output_checksum = Some(output.output_checksum);
        task.error_message_zh = None;
        task.status = TaskStatus::Completed;
        Ok(())
    }

    pub fn record_task_failure(
        &mut self,
        asset_id: &str,
        reason_zh: String,
    ) -> Result<(), SrcRelinkError> {
        let task = self.plan.tasks.get_mut(asset_id).ok_or_else(|| {
            SrcRelinkError::AssetNotFoundInPlan {
                asset_id: asset_id.to_string(),
            }
        })?;
        if !task.status.can_transition_to(TaskStatus::Failed) {
            return Err(SrcRelinkError::InvalidTaskTransition {
                asset_id: asset_id.to_string(),
                from: task.status,
                to: TaskStatus::Failed,
            });
        }
        task.status = TaskStatus::Failed;
        task.error_message_zh = Some(reason_zh.clone());
        Err(SrcRelinkError::OutputVerificationFailed {
            asset_id: asset_id.to_string(),
            reason: reason_zh,
        })
    }

    pub fn execute_all_pending_simulated(&mut self) -> Result<usize, SrcRelinkError> {
        self.ensure_pre_flight_ready()?;
        let ordered = self.plan.ordered_asset_ids.clone();
        let mut executed = 0usize;
        for asset_id in ordered {
            let status = self.plan.tasks[&asset_id].status;
            if status != TaskStatus::Pending {
                continue;
            }
            self.transition_task(&asset_id, TaskStatus::Queued)?;
            self.transition_task(&asset_id, TaskStatus::Running)?;
            let task = &self.plan.tasks[&asset_id];
            let mut checksum = FNV_OFFSET_BASIS;
            checksum = fnv_update_str(checksum, &task.target_path);
            checksum = fnv_update_u64(checksum, u64::from(task.target_rate.value()));
            checksum = fnv_update_u64(checksum, task.expected_target_frames);
            checksum = fnv_update_u64(checksum, u64::from(task.channels));
            let verification = OutputVerificationInput {
                actual_sample_rate: task.target_rate,
                actual_frame_count: task.expected_target_frames,
                actual_channels: task.channels,
                output_checksum: checksum.max(1),
            };
            self.complete_and_verify_task(&asset_id, verification)?;
            executed += 1;
        }
        Ok(executed)
    }

    pub fn progress(&self) -> BatchProgressSnapshot {
        let mut pending_count = 0usize;
        let mut queued_count = 0usize;
        let mut running_count = 0usize;
        let mut verifying_count = 0usize;
        let mut completed_count = 0usize;
        let mut failed_count = 0usize;
        let mut skipped_count = 0usize;
        let mut cancelled_count = 0usize;
        let mut rolled_back_count = 0usize;
        let mut estimated_total_bytes = 0u64;
        let mut completed_bytes = 0u64;

        for task in self.plan.tasks.values() {
            estimated_total_bytes =
                estimated_total_bytes.saturating_add(task.estimated_output_bytes);
            match task.status {
                TaskStatus::Pending => pending_count += 1,
                TaskStatus::Queued => queued_count += 1,
                TaskStatus::Running => running_count += 1,
                TaskStatus::Verifying => verifying_count += 1,
                TaskStatus::Completed => {
                    completed_count += 1;
                    completed_bytes = completed_bytes.saturating_add(task.estimated_output_bytes);
                }
                TaskStatus::Failed => failed_count += 1,
                TaskStatus::Skipped => skipped_count += 1,
                TaskStatus::Cancelled => cancelled_count += 1,
                TaskStatus::RolledBack => rolled_back_count += 1,
            }
        }

        let terminal_work = completed_count + failed_count + cancelled_count + rolled_back_count;
        let active_work =
            terminal_work + pending_count + queued_count + running_count + verifying_count;
        let completion_bps = if active_work == 0 {
            10_000
        } else {
            ((terminal_work as u64 * 10_000) / active_work as u64) as u32
        };

        BatchProgressSnapshot {
            total_tasks: self.plan.tasks.len(),
            pending_count,
            queued_count,
            running_count,
            verifying_count,
            completed_count,
            failed_count,
            skipped_count,
            cancelled_count,
            rolled_back_count,
            estimated_total_bytes,
            completed_bytes,
            completion_bps,
        }
    }

    pub fn commit_relink(
        &mut self,
        snapshot: &mut ProjectSnapshot,
        transaction_id: impl Into<String>,
    ) -> Result<RelinkTransaction, SrcRelinkError> {
        let mut unresolved_count = 0usize;
        let mut failed_count = 0usize;
        for task in self.plan.tasks.values() {
            match task.status {
                TaskStatus::Pending
                | TaskStatus::Queued
                | TaskStatus::Running
                | TaskStatus::Verifying => unresolved_count += 1,
                TaskStatus::Failed | TaskStatus::Cancelled => failed_count += 1,
                TaskStatus::Completed | TaskStatus::Skipped | TaskStatus::RolledBack => {}
            }
        }

        if unresolved_count > 0 {
            return Err(SrcRelinkError::RelinkCommitRejected {
                reason: format!("尚有 {unresolved_count} 个转换任务未进入终态"),
            });
        }
        if failed_count > 0 && self.policy.commit_policy == CommitPolicy::AllOrNothing {
            return Err(SrcRelinkError::RelinkCommitRejected {
                reason: format!("严格全量事务策略下存在 {failed_count} 个失败或取消的任务"),
            });
        }

        let backup_snapshot = snapshot.clone();
        let pre_commit_checksum = snapshot.compute_checksum();
        let pre_commit_rate = snapshot.sample_rate;
        let pre_commit_revision = snapshot.revision;
        let mut asset_entries = Vec::new();
        let mut relinked_ratios = BTreeMap::new();

        for (asset_id, task) in &self.plan.tasks {
            if task.status != TaskStatus::Completed {
                continue;
            }
            let Some(asset) = snapshot.assets.get_mut(asset_id) else {
                continue;
            };
            let new_frames = task
                .actual_target_frames
                .unwrap_or(task.expected_target_frames);
            let new_checksum = task.output_checksum.unwrap_or(asset.content_checksum);
            asset_entries.push(RelinkAssetEntry {
                asset_id: asset_id.clone(),
                old_path: asset.path.clone(),
                new_path: task.target_path.clone(),
                old_rate: asset.sample_rate,
                new_rate: task.target_rate,
                old_bit_depth: asset.bit_depth,
                new_bit_depth: task.target_bit_depth,
                old_frame_count: asset.frame_count,
                new_frame_count: new_frames,
                old_checksum: asset.content_checksum,
                new_checksum,
            });
            asset.path = task.target_path.clone();
            asset.sample_rate = task.target_rate;
            asset.bit_depth = task.target_bit_depth;
            asset.frame_count = new_frames;
            asset.content_checksum = new_checksum;
            asset.is_read_only = false;
            relinked_ratios.insert(asset_id.clone(), (task.ratio, new_frames));
        }

        let mut clip_entries = Vec::new();
        let project_ratio = self.plan.project_ratio;
        for (clip_id, clip) in &mut snapshot.clips {
            let old_timeline_start = clip.timeline_start_frame;
            let new_timeline_start =
                project_ratio.convert_frames(old_timeline_start, self.policy.rounding);
            let (old_in, old_out, old_fi, old_fo) = (
                clip.source_in_frame,
                clip.source_out_frame,
                clip.fade_in_frames,
                clip.fade_out_frames,
            );
            let (new_in, new_out, new_fi, new_fo) =
                if let Some((ratio, max_frames)) = relinked_ratios.get(&clip.asset_id) {
                    let mapped_in = ratio
                        .convert_frames(old_in, self.policy.rounding)
                        .min(max_frames.saturating_sub(1));
                    let mapped_out = ratio
                        .convert_frames(old_out, self.policy.rounding)
                        .max(mapped_in.saturating_add(1))
                        .min(*max_frames);
                    let len = mapped_out.saturating_sub(mapped_in);
                    let mapped_fi = ratio.convert_frames(old_fi, self.policy.rounding).min(len);
                    let mapped_fo = ratio
                        .convert_frames(old_fo, self.policy.rounding)
                        .min(len.saturating_sub(mapped_fi));
                    (mapped_in, mapped_out, mapped_fi, mapped_fo)
                } else {
                    (old_in, old_out, old_fi, old_fo)
                };

            clip.timeline_start_frame = new_timeline_start;
            clip.source_in_frame = new_in;
            clip.source_out_frame = new_out;
            clip.fade_in_frames = new_fi;
            clip.fade_out_frames = new_fo;

            clip_entries.push(RelinkClipEntry {
                clip_id: clip_id.clone(),
                asset_id: clip.asset_id.clone(),
                old_timeline_start,
                new_timeline_start,
                old_source_in: old_in,
                new_source_in: new_in,
                old_source_out: old_out,
                new_source_out: new_out,
                old_fade_in: old_fi,
                new_fade_in: new_fi,
                old_fade_out: old_fo,
                new_fade_out: new_fo,
            });
        }

        if failed_count == 0 || self.policy.commit_policy == CommitPolicy::AllowPartialWithWarning {
            snapshot.sample_rate = self.plan.target_project_rate;
        }
        snapshot.revision = snapshot.revision.saturating_add(1);
        let post_commit_checksum = snapshot.compute_checksum();

        let tx = RelinkTransaction {
            transaction_id: transaction_id.into(),
            pre_commit_checksum,
            post_commit_checksum,
            pre_commit_rate,
            post_commit_rate: snapshot.sample_rate,
            pre_commit_revision,
            committed: true,
            rolled_back: false,
            asset_entries,
            clip_entries,
            backup_snapshot,
        };
        self.transaction = Some(tx.clone());
        Ok(tx)
    }

    pub fn rollback_relink(
        &mut self,
        snapshot: &mut ProjectSnapshot,
    ) -> Result<(), SrcRelinkError> {
        let Some(tx) = self.transaction.as_mut() else {
            return Err(SrcRelinkError::RollbackFailed {
                reason: String::from("不存在可回滚的重链接事务"),
            });
        };
        if tx.rolled_back {
            return Err(SrcRelinkError::RollbackFailed {
                reason: String::from("该事务已经执行过回滚"),
            });
        }

        *snapshot = tx.backup_snapshot.clone();
        let restored_checksum = snapshot.compute_checksum();
        if restored_checksum != tx.pre_commit_checksum {
            return Err(SrcRelinkError::RollbackFailed {
                reason: String::from("回滚后的工程校验和与提交前快照不一致"),
            });
        }
        tx.committed = false;
        tx.rolled_back = true;

        for entry in &tx.asset_entries {
            if let Some(task) = self.plan.tasks.get_mut(&entry.asset_id)
                && task.status.can_transition_to(TaskStatus::RolledBack)
            {
                task.status = TaskStatus::RolledBack;
            }
        }
        Ok(())
    }

    pub fn build_audit_report(&self, snapshot: &ProjectSnapshot) -> MigrationAuditReport {
        let progress = self.progress();
        let (committed, rolled_back, relinked_clips, pre_checksum, post_checksum) =
            if let Some(tx) = &self.transaction {
                (
                    tx.committed,
                    tx.rolled_back,
                    tx.clip_entries.len(),
                    tx.pre_commit_checksum,
                    tx.post_commit_checksum,
                )
            } else {
                let cs = snapshot.compute_checksum();
                (false, false, 0, cs, cs)
            };

        let denominator = progress.completed_count + progress.failed_count;
        let health_score_bps = if denominator == 0 {
            10_000
        } else {
            ((progress.completed_count as u64 * 10_000) / denominator as u64) as u32
        };

        let state_label = if rolled_back {
            "已回滚"
        } else if committed {
            "已提交重链接"
        } else {
            "待执行/未提交"
        };

        let summary_zh = format!(
            "工程 {} 采样率迁移（{} Hz -> {} Hz，{}）：状态={}，转换成功={}，跳过={}，失败={}，重链接片段={}，健康分={} bps",
            snapshot.project_id,
            self.plan.source_project_rate.value(),
            self.plan.target_project_rate.value(),
            self.plan.project_ratio.family().label_zh(),
            state_label,
            progress.completed_count,
            progress.skipped_count,
            progress.failed_count,
            relinked_clips,
            health_score_bps
        );

        MigrationAuditReport {
            project_id: snapshot.project_id.clone(),
            source_rate_hz: self.plan.source_project_rate.value(),
            target_rate_hz: self.plan.target_project_rate.value(),
            ratio_label_zh: self.plan.project_ratio.family().label_zh(),
            converted_assets: progress.completed_count,
            skipped_assets: progress.skipped_count,
            failed_assets: progress.failed_count,
            relinked_clips,
            committed,
            rolled_back,
            health_score_bps,
            pre_checksum,
            post_checksum,
            summary_zh,
        }
    }
}

pub fn build_converted_output_path(
    project_dir: &str,
    subdir_prefix: &str,
    source_path: &str,
    target_rate: SampleRateHz,
) -> String {
    let normalized_source = source_path.replace('\\', "/");
    let filename = normalized_source
        .rsplit('/')
        .next()
        .unwrap_or(&normalized_source);
    let (stem, ext) = match filename.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() => (s, e),
        _ => (filename, "wav"),
    };
    let dir_clean = project_dir.replace('\\', "/");
    let dir_trimmed = dir_clean.trim_end_matches('/');
    let prefix_clean = subdir_prefix.replace('\\', "/");
    let prefix_trimmed = prefix_clean.trim_matches('/');
    format!(
        "{dir_trimmed}/{prefix_trimmed}_{}Hz/{stem}_{}Hz.{ext}",
        target_rate.value(),
        target_rate.value()
    )
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_str(mut hash: u64, text: &str) -> u64 {
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0xff;
    hash.wrapping_mul(FNV_PRIME)
}

#[cfg(test)]
mod tests;
