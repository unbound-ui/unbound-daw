use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_REGIONS: usize = 512;
const MAX_SOURCES: usize = 256;
const MAX_TEMPLATE_CHARS: usize = 256;
const MAX_FILENAME_CHARS: usize = 180;
const MAX_UNDO_DEPTH: usize = 64;
const MAX_CUSTOM_TAGS: usize = 32;
const MAX_COLLISION_ATTEMPTS: u32 = 9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RenderSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RenderJobId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RenderBatchId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderMatrixError {
    RegionLimitExceeded {
        limit: usize,
    },
    SourceLimitExceeded {
        limit: usize,
    },
    RegionNotFound {
        region_id: RegionId,
    },
    SourceNotFound {
        source_id: RenderSourceId,
    },
    RegionLocked {
        region_id: RegionId,
    },
    InvalidRegionRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempo {
        tempo_bpm_x100: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    EmptyName {
        target: String,
    },
    CustomTagLimitExceeded {
        limit: usize,
    },
    TemplateEmpty,
    TemplateTooLong {
        actual: usize,
        limit: usize,
    },
    TemplateUnclosedToken {
        offset: usize,
    },
    TemplateUnknownToken {
        token: String,
    },
    TemplateInvalidWidth {
        token: String,
        raw_width: String,
    },
    TemplatePathTraversal {
        raw: String,
    },
    TemplateAbsolutePath {
        raw: String,
    },
    OutputRootEmpty,
    NoSelectedCells,
    NoRunnableJobs,
    PathCollisionRejected {
        normalized_path: String,
        count: usize,
    },
    CollisionLimitExceeded {
        base_path: String,
    },
    InvalidBatchTransition {
        from: String,
        action: String,
    },
    JobNotFound {
        job_id: RenderJobId,
    },
    InvalidJobTransition {
        job_id: RenderJobId,
        from: String,
        action: String,
    },
    NothingToUndo,
    NothingToRedo,
    ArithmeticOverflow {
        operation: String,
    },
    PresetNotFound {
        preset_id: String,
    },
    DuplicatePresetId {
        preset_id: String,
    },
    InvalidFilenameLength {
        actual: usize,
    },
}

impl fmt::Display for RenderMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RegionLimitExceeded { limit } => {
                write!(f, "区域数量超出上限（最多 {} 个）", limit)
            }
            Self::SourceLimitExceeded { limit } => {
                write!(f, "渲染源数量超出上限（最多 {} 个）", limit)
            }
            Self::RegionNotFound { region_id } => {
                write!(f, "未找到指定区域编号：{}", region_id.0)
            }
            Self::SourceNotFound { source_id } => {
                write!(f, "未找到指定渲染源编号：{}", source_id.0)
            }
            Self::RegionLocked { region_id } => {
                write!(f, "区域 {} 已锁定，无法修改勾选状态", region_id.0)
            }
            Self::InvalidRegionRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "区域时间范围无效：起始 {} 必须小于结束 {}",
                    start_tick, end_tick
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号参数无效：{}/{}", numerator, denominator)
            }
            Self::InvalidTempo { tempo_bpm_x100 } => {
                write!(f, "速度参数无效：{}（百分之一 BPM）", tempo_bpm_x100)
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符 Tick 数无效：{}", ppq)
            }
            Self::EmptyName { target } => {
                write!(f, "{}名称不能为空", target)
            }
            Self::CustomTagLimitExceeded { limit } => {
                write!(f, "自定义标签数量超出上限（最多 {} 个）", limit)
            }
            Self::TemplateEmpty => {
                write!(f, "通配符命名模板不能为空")
            }
            Self::TemplateTooLong { actual, limit } => {
                write!(f, "通配符模板长度超出上限：当前 {}，上限 {}", actual, limit)
            }
            Self::TemplateUnclosedToken { offset } => {
                write!(f, "通配符模板存在未闭合标记，位置偏移：{}", offset)
            }
            Self::TemplateUnknownToken { token } => {
                write!(f, "通配符模板包含未知变量：{}", token)
            }
            Self::TemplateInvalidWidth { token, raw_width } => {
                write!(f, "通配符变量 {} 的补零宽度无效：{}", token, raw_width)
            }
            Self::TemplatePathTraversal { raw } => {
                write!(f, "通配符模板禁止包含上级路径跳转：{}", raw)
            }
            Self::TemplateAbsolutePath { raw } => {
                write!(f, "通配符模板禁止使用绝对路径：{}", raw)
            }
            Self::OutputRootEmpty => {
                write!(f, "导出根目录不能为空")
            }
            Self::NoSelectedCells => {
                write!(f, "当前渲染矩阵未勾选任何区域与输出源组合")
            }
            Self::NoRunnableJobs => {
                write!(f, "过滤无效或跳过项后没有可执行的渲染任务")
            }
            Self::PathCollisionRejected {
                normalized_path,
                count,
            } => {
                write!(
                    f,
                    "检测到输出路径冲突（{} 项重名）：{}",
                    count, normalized_path
                )
            }
            Self::CollisionLimitExceeded { base_path } => {
                write!(f, "路径重名自动递增超出最大尝试次数：{}", base_path)
            }
            Self::InvalidBatchTransition { from, action } => {
                write!(f, "批次状态无效迁移：当前 {}，操作 {}", from, action)
            }
            Self::JobNotFound { job_id } => {
                write!(f, "未找到指定渲染任务编号：{}", job_id.0)
            }
            Self::InvalidJobTransition {
                job_id,
                from,
                action,
            } => {
                write!(
                    f,
                    "任务 {} 状态无效迁移：当前 {}，操作 {}",
                    job_id.0, from, action
                )
            }
            Self::NothingToUndo => {
                write!(f, "矩阵勾选撤销栈已空，无可撤销操作")
            }
            Self::NothingToRedo => {
                write!(f, "矩阵勾选重做栈已空，无可重做操作")
            }
            Self::ArithmeticOverflow { operation } => {
                write!(f, "数值计算发生溢出：{}", operation)
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到指定导出预设：{}", preset_id)
            }
            Self::DuplicatePresetId { preset_id } => {
                write!(f, "导出预设编号重复：{}", preset_id)
            }
            Self::InvalidFilenameLength { actual } => {
                write!(f, "最大文件名长度无效：{}（需不少于 8 个字符）", actual)
            }
        }
    }
}

impl Error for RenderMatrixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum RenderSourceKind {
    #[default]
    MasterMix,
    TrackStem,
    BusStem,
    FolderStem,
    VcaGroup,
    SidechainPrint,
}

impl RenderSourceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasterMix => "母带总混",
            Self::TrackStem => "轨道分轨",
            Self::BusStem => "总线分轨",
            Self::FolderStem => "文件夹分轨",
            Self::VcaGroup => "编组打印",
            Self::SidechainPrint => "侧链打印",
        }
    }

    pub fn token_slug(self) -> &'static str {
        match self {
            Self::MasterMix => "master",
            Self::TrackStem => "track",
            Self::BusStem => "bus",
            Self::FolderStem => "folder",
            Self::VcaGroup => "vca",
            Self::SidechainPrint => "sidechain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AudioContainerFormat {
    #[default]
    Wav,
    Flac,
    Aiff,
    Ogg,
    Mp3,
}

impl AudioContainerFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Ogg => "ogg",
            Self::Mp3 => "mp3",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Wav => "WAV 无损",
            Self::Flac => "FLAC 压缩无损",
            Self::Aiff => "AIFF 无损",
            Self::Ogg => "OGG 有损压缩",
            Self::Mp3 => "MP3 有损压缩",
        }
    }

    pub fn is_lossless(self) -> bool {
        matches!(self, Self::Wav | Self::Flac | Self::Aiff)
    }

    pub fn compression_ratio_percent(self) -> u64 {
        match self {
            Self::Wav | Self::Aiff => 100,
            Self::Flac => 55,
            Self::Ogg => 12,
            Self::Mp3 => 15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SampleRateHz {
    Hz44100,
    #[default]
    Hz48000,
    Hz88200,
    Hz96000,
    Hz192000,
}

impl SampleRateHz {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz44100 => 44100,
            Self::Hz48000 => 48000,
            Self::Hz88200 => 88200,
            Self::Hz96000 => 96000,
            Self::Hz192000 => 192000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hz44100 => "44.1 kHz",
            Self::Hz48000 => "48 kHz",
            Self::Hz88200 => "88.2 kHz",
            Self::Hz96000 => "96 kHz",
            Self::Hz192000 => "192 kHz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BitDepthKind {
    Int16,
    #[default]
    Int24,
    Float32,
    Float64,
}

impl BitDepthKind {
    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn token_slug(self) -> &'static str {
        match self {
            Self::Int16 => "16bit",
            Self::Int24 => "24bit",
            Self::Float32 => "32f",
            Self::Float64 => "64f",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Int16 => "16 位整数",
            Self::Int24 => "24 位整数",
            Self::Float32 => "32 位浮点",
            Self::Float64 => "64 位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ChannelLayoutKind {
    Mono,
    #[default]
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayoutKind {
    pub fn channel_count(self) -> u64 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn token_slug(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Lcr => "lcr",
            Self::Quad => "quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "三声道 LCR",
            Self::Quad => "四声道环绕",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TailPolicy {
    #[default]
    None,
    FixedMs(u32),
    AutoSilence {
        threshold_db_x10: i32,
        max_tail_ms: u32,
    },
}

impl TailPolicy {
    pub fn estimated_tail_ms(self) -> u32 {
        match self {
            Self::None => 0,
            Self::FixedMs(ms) => ms,
            Self::AutoSilence { max_tail_ms, .. } => max_tail_ms,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无尾音延长",
            Self::FixedMs(_) => "固定尾音时长",
            Self::AutoSilence { .. } => "自动静音截尾",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConflictResolutionPolicy {
    #[default]
    AutoIncrement,
    Reject,
    OverwriteExisting,
    SkipDuplicate,
}

impl ConflictResolutionPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoIncrement => "自动递增序号",
            Self::Reject => "拒绝并报错",
            Self::OverwriteExisting => "覆盖既有文件",
            Self::SkipDuplicate => "跳过重复项",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaseTransformPolicy {
    #[default]
    Preserve,
    Lowercase,
    Uppercase,
    TitleCase,
}

impl CaseTransformPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Preserve => "保留原大小写",
            Self::Lowercase => "全部小写",
            Self::Uppercase => "全部大写",
            Self::TitleCase => "词首大写",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathSeparatorPolicy {
    #[default]
    ForwardSlash,
    PlatformSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixSelectionMode {
    Include,
    Exclude,
    Toggle,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum WildcardTokenKind {
    RegionName,
    RegionIndex,
    RegionStartBar,
    RegionLengthSec,
    TrackName,
    TrackNumber,
    SourceKind,
    ProjectName,
    SampleRate,
    BitDepth,
    ChannelLayout,
    TempoBpm,
    TimeSig,
    DateIso,
    Year,
    Month,
    Day,
    FormatExt,
    ParentFolder,
    CustomTag(String),
}

impl WildcardTokenKind {
    pub fn canonical_name(&self) -> String {
        match self {
            Self::RegionName => "region".to_string(),
            Self::RegionIndex => "regionnumber".to_string(),
            Self::RegionStartBar => "startbar".to_string(),
            Self::RegionLengthSec => "lengthsec".to_string(),
            Self::TrackName => "track".to_string(),
            Self::TrackNumber => "tracknumber".to_string(),
            Self::SourceKind => "sourcekind".to_string(),
            Self::ProjectName => "project".to_string(),
            Self::SampleRate => "samplerate".to_string(),
            Self::BitDepth => "bitdepth".to_string(),
            Self::ChannelLayout => "channels".to_string(),
            Self::TempoBpm => "tempo".to_string(),
            Self::TimeSig => "timesig".to_string(),
            Self::DateIso => "date".to_string(),
            Self::Year => "year".to_string(),
            Self::Month => "month".to_string(),
            Self::Day => "day".to_string(),
            Self::FormatExt => "format".to_string(),
            Self::ParentFolder => "parent".to_string(),
            Self::CustomTag(name) => format!("tag:{}", name),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::RegionName => "区域名称",
            Self::RegionIndex => "区域序号",
            Self::RegionStartBar => "起始小节",
            Self::RegionLengthSec => "时长秒数",
            Self::TrackName => "输出源名称",
            Self::TrackNumber => "轨道编号",
            Self::SourceKind => "输出源类型",
            Self::ProjectName => "工程名称",
            Self::SampleRate => "采样率",
            Self::BitDepth => "位深度",
            Self::ChannelLayout => "声道布局",
            Self::TempoBpm => "速度 BPM",
            Self::TimeSig => "拍号",
            Self::DateIso => "日期 ISO",
            Self::Year => "年份",
            Self::Month => "月份",
            Self::Day => "日期号",
            Self::FormatExt => "文件格式",
            Self::ParentFolder => "父级文件夹",
            Self::CustomTag(_) => "自定义标签",
        }
    }

    pub fn from_token_name(raw: &str) -> Result<Self, RenderMatrixError> {
        let lower = raw.to_ascii_lowercase();
        match lower.as_str() {
            "region" => Ok(Self::RegionName),
            "regionnumber" | "regionindex" => Ok(Self::RegionIndex),
            "startbar" => Ok(Self::RegionStartBar),
            "lengthsec" => Ok(Self::RegionLengthSec),
            "track" | "source" => Ok(Self::TrackName),
            "tracknumber" | "sourcenumber" => Ok(Self::TrackNumber),
            "sourcekind" | "kind" => Ok(Self::SourceKind),
            "project" => Ok(Self::ProjectName),
            "samplerate" => Ok(Self::SampleRate),
            "bitdepth" => Ok(Self::BitDepth),
            "channels" | "layout" => Ok(Self::ChannelLayout),
            "tempo" | "bpm" => Ok(Self::TempoBpm),
            "timesig" => Ok(Self::TimeSig),
            "date" => Ok(Self::DateIso),
            "year" => Ok(Self::Year),
            "month" => Ok(Self::Month),
            "day" => Ok(Self::Day),
            "format" | "ext" => Ok(Self::FormatExt),
            "parent" | "folder" => Ok(Self::ParentFolder),
            _ if lower.starts_with("tag:") => {
                let tag_name = raw[4..].trim();
                if tag_name.is_empty() {
                    return Err(RenderMatrixError::TemplateUnknownToken {
                        token: raw.to_string(),
                    });
                }
                Ok(Self::CustomTag(tag_name.to_string()))
            }
            _ => Err(RenderMatrixError::TemplateUnknownToken {
                token: raw.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderJobStatus {
    #[default]
    Pending,
    Planned,
    Skipped,
    Completed,
    Failed,
    Cancelled,
}

impl RenderJobStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pending => "待规划",
            Self::Planned => "已就绪",
            Self::Skipped => "已跳过",
            Self::Completed => "已完成",
            Self::Failed => "失败",
            Self::Cancelled => "已取消",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Skipped | Self::Completed | Self::Failed | Self::Cancelled
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BatchPhase {
    #[default]
    Draft,
    Validated,
    Planned,
    Exporting,
    Completed,
    CompletedWithErrors,
    Cancelled,
}

impl BatchPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Validated => "已校验",
            Self::Planned => "已规划",
            Self::Exporting => "导出中",
            Self::Completed => "全部完成",
            Self::CompletedWithErrors => "部分失败",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegionRecord {
    pub id: RegionId,
    pub index: u32,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_bar: u32,
    pub tempo_bpm_x100: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub tags: BTreeSet<String>,
    pub locked: bool,
    pub enabled: bool,
}

impl TimelineRegionRecord {
    pub fn validate(&self) -> Result<(), RenderMatrixError> {
        if self.name.trim().is_empty() {
            return Err(RenderMatrixError::EmptyName {
                target: "区域".to_string(),
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(RenderMatrixError::InvalidRegionRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.tempo_bpm_x100 == 0 || self.tempo_bpm_x100 > 99900 {
            return Err(RenderMatrixError::InvalidTempo {
                tempo_bpm_x100: self.tempo_bpm_x100,
            });
        }
        if self.time_sig_num == 0 || self.time_sig_den == 0 || !self.time_sig_den.is_power_of_two()
        {
            return Err(RenderMatrixError::InvalidTimeSignature {
                numerator: self.time_sig_num,
                denominator: self.time_sig_den,
            });
        }
        if self.tags.len() > MAX_CUSTOM_TAGS {
            return Err(RenderMatrixError::CustomTagLimitExceeded {
                limit: MAX_CUSTOM_TAGS,
            });
        }
        Ok(())
    }

    pub fn length_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn tempo_bpm_text(&self) -> String {
        let whole = self.tempo_bpm_x100 / 100;
        let frac = self.tempo_bpm_x100 % 100;
        if frac == 0 {
            format!("{}", whole)
        } else {
            format!("{}.{:02}", whole, frac)
        }
    }

    pub fn time_sig_text(&self) -> String {
        format!("{}-{}", self.time_sig_num, self.time_sig_den)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderSourceRecord {
    pub id: RenderSourceId,
    pub track_number: u32,
    pub name: String,
    pub kind: RenderSourceKind,
    pub parent_folder: String,
    pub channel_layout: ChannelLayoutKind,
    pub muted: bool,
    pub archived: bool,
    pub tags: BTreeSet<String>,
}

impl RenderSourceRecord {
    pub fn validate(&self) -> Result<(), RenderMatrixError> {
        if self.name.trim().is_empty() {
            return Err(RenderMatrixError::EmptyName {
                target: "渲染源".to_string(),
            });
        }
        if self.tags.len() > MAX_CUSTOM_TAGS {
            return Err(RenderMatrixError::CustomTagLimitExceeded {
                limit: MAX_CUSTOM_TAGS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderFormatPreset {
    pub id: String,
    pub label_zh: String,
    pub container: AudioContainerFormat,
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepthKind,
    pub tail_policy: TailPolicy,
    pub normalize_lufs_x10: Option<i32>,
    pub true_peak_ceiling_x10: Option<i32>,
    pub dither_enabled: bool,
    pub embed_bwf_metadata: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderPresetCatalog {
    presets: BTreeMap<String, RenderFormatPreset>,
}

impl Default for RenderPresetCatalog {
    fn default() -> Self {
        Self::with_builtin_presets()
    }
}

impl RenderPresetCatalog {
    pub fn with_builtin_presets() -> Self {
        let mut presets = BTreeMap::new();
        let builtins = vec![
            RenderFormatPreset {
                id: "master-wav-24-48".to_string(),
                label_zh: "母带交付 WAV 24位/48kHz".to_string(),
                container: AudioContainerFormat::Wav,
                sample_rate: SampleRateHz::Hz48000,
                bit_depth: BitDepthKind::Int24,
                tail_policy: TailPolicy::FixedMs(1500),
                normalize_lufs_x10: Some(-140),
                true_peak_ceiling_x10: Some(-10),
                dither_enabled: true,
                embed_bwf_metadata: true,
            },
            RenderFormatPreset {
                id: "broadcast-wav-24-48".to_string(),
                label_zh: "广播标准 WAV 24位/48kHz".to_string(),
                container: AudioContainerFormat::Wav,
                sample_rate: SampleRateHz::Hz48000,
                bit_depth: BitDepthKind::Int24,
                tail_policy: TailPolicy::AutoSilence {
                    threshold_db_x10: -720,
                    max_tail_ms: 3000,
                },
                normalize_lufs_x10: Some(-230),
                true_peak_ceiling_x10: Some(-20),
                dither_enabled: false,
                embed_bwf_metadata: true,
            },
            RenderFormatPreset {
                id: "stem-archive-32f-96".to_string(),
                label_zh: "分轨存档 WAV 32浮点/96kHz".to_string(),
                container: AudioContainerFormat::Wav,
                sample_rate: SampleRateHz::Hz96000,
                bit_depth: BitDepthKind::Float32,
                tail_policy: TailPolicy::FixedMs(2000),
                normalize_lufs_x10: None,
                true_peak_ceiling_x10: None,
                dither_enabled: false,
                embed_bwf_metadata: true,
            },
            RenderFormatPreset {
                id: "preview-mp3-44".to_string(),
                label_zh: "快速试听 MP3 44.1kHz".to_string(),
                container: AudioContainerFormat::Mp3,
                sample_rate: SampleRateHz::Hz44100,
                bit_depth: BitDepthKind::Int16,
                tail_policy: TailPolicy::FixedMs(500),
                normalize_lufs_x10: Some(-140),
                true_peak_ceiling_x10: Some(-10),
                dither_enabled: true,
                embed_bwf_metadata: false,
            },
            RenderFormatPreset {
                id: "lossless-flac-24-48".to_string(),
                label_zh: "无损归档 FLAC 24位/48kHz".to_string(),
                container: AudioContainerFormat::Flac,
                sample_rate: SampleRateHz::Hz48000,
                bit_depth: BitDepthKind::Int24,
                tail_policy: TailPolicy::FixedMs(1000),
                normalize_lufs_x10: None,
                true_peak_ceiling_x10: None,
                dither_enabled: false,
                embed_bwf_metadata: false,
            },
        ];
        for preset in builtins {
            presets.insert(preset.id.clone(), preset);
        }
        Self { presets }
    }

    pub fn insert_preset(&mut self, preset: RenderFormatPreset) -> Result<(), RenderMatrixError> {
        if preset.id.trim().is_empty() {
            return Err(RenderMatrixError::EmptyName {
                target: "导出预设编号".to_string(),
            });
        }
        if self.presets.contains_key(&preset.id) {
            return Err(RenderMatrixError::DuplicatePresetId {
                preset_id: preset.id,
            });
        }
        self.presets.insert(preset.id.clone(), preset);
        Ok(())
    }

    pub fn get(&self, preset_id: &str) -> Result<&RenderFormatPreset, RenderMatrixError> {
        self.presets
            .get(preset_id)
            .ok_or_else(|| RenderMatrixError::PresetNotFound {
                preset_id: preset_id.to_string(),
            })
    }

    pub fn list(&self) -> Vec<&RenderFormatPreset> {
        self.presets.values().collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderExportContext {
    pub project_name: String,
    pub output_root: String,
    pub date_iso: String,
    pub year: String,
    pub month: String,
    pub day: String,
    pub ppq: u32,
    pub custom_tags: BTreeMap<String, String>,
}

impl RenderExportContext {
    pub fn validate(&self) -> Result<(), RenderMatrixError> {
        if self.project_name.trim().is_empty() {
            return Err(RenderMatrixError::EmptyName {
                target: "工程".to_string(),
            });
        }
        if self.output_root.trim().is_empty() {
            return Err(RenderMatrixError::OutputRootEmpty);
        }
        if self.ppq == 0 {
            return Err(RenderMatrixError::InvalidPpq { ppq: self.ppq });
        }
        if self.custom_tags.len() > MAX_CUSTOM_TAGS {
            return Err(RenderMatrixError::CustomTagLimitExceeded {
                limit: MAX_CUSTOM_TAGS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderMatrixCell {
    pub region_id: RegionId,
    pub source_id: RenderSourceId,
    pub enabled: bool,
    pub preset_override_id: Option<String>,
    pub custom_suffix: Option<String>,
    pub custom_tag_overrides: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixSelectionSummary {
    pub region_count: usize,
    pub source_count: usize,
    pub enabled_cell_count: usize,
    pub locked_region_count: usize,
    pub muted_source_count: usize,
    pub archived_source_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixSelectionSnapshot {
    pub revision: u64,
    pub cells: BTreeMap<(RegionId, RenderSourceId), RenderMatrixCell>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MatrixUndoStack {
    undo_entries: Vec<MatrixSelectionSnapshot>,
    redo_entries: Vec<MatrixSelectionSnapshot>,
}

impl MatrixUndoStack {
    pub fn push_before_change(&mut self, snapshot: MatrixSelectionSnapshot) {
        if self.undo_entries.len() >= MAX_UNDO_DEPTH {
            self.undo_entries.remove(0);
        }
        self.undo_entries.push(snapshot);
        self.redo_entries.clear();
    }

    pub fn undo(
        &mut self,
        current: MatrixSelectionSnapshot,
    ) -> Result<MatrixSelectionSnapshot, RenderMatrixError> {
        let prev = self
            .undo_entries
            .pop()
            .ok_or(RenderMatrixError::NothingToUndo)?;
        if self.redo_entries.len() >= MAX_UNDO_DEPTH {
            self.redo_entries.remove(0);
        }
        self.redo_entries.push(current);
        Ok(prev)
    }

    pub fn redo(
        &mut self,
        current: MatrixSelectionSnapshot,
    ) -> Result<MatrixSelectionSnapshot, RenderMatrixError> {
        let next = self
            .redo_entries
            .pop()
            .ok_or(RenderMatrixError::NothingToRedo)?;
        if self.undo_entries.len() >= MAX_UNDO_DEPTH {
            self.undo_entries.remove(0);
        }
        self.undo_entries.push(current);
        Ok(next)
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_entries.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_entries.len()
    }

    pub fn clear(&mut self) {
        self.undo_entries.clear();
        self.redo_entries.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderMatrixState {
    regions: BTreeMap<RegionId, TimelineRegionRecord>,
    sources: BTreeMap<RenderSourceId, RenderSourceRecord>,
    cells: BTreeMap<(RegionId, RenderSourceId), RenderMatrixCell>,
    revision: u64,
}

impl RenderMatrixState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn register_region(
        &mut self,
        region: TimelineRegionRecord,
    ) -> Result<(), RenderMatrixError> {
        region.validate()?;
        if !self.regions.contains_key(&region.id) && self.regions.len() >= MAX_REGIONS {
            return Err(RenderMatrixError::RegionLimitExceeded { limit: MAX_REGIONS });
        }
        self.regions.insert(region.id, region);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_region(
        &mut self,
        region_id: RegionId,
    ) -> Result<TimelineRegionRecord, RenderMatrixError> {
        let removed = self
            .regions
            .remove(&region_id)
            .ok_or(RenderMatrixError::RegionNotFound { region_id })?;
        self.cells.retain(|(rid, _), _| *rid != region_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn register_source(&mut self, source: RenderSourceRecord) -> Result<(), RenderMatrixError> {
        source.validate()?;
        if !self.sources.contains_key(&source.id) && self.sources.len() >= MAX_SOURCES {
            return Err(RenderMatrixError::SourceLimitExceeded { limit: MAX_SOURCES });
        }
        self.sources.insert(source.id, source);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        source_id: RenderSourceId,
    ) -> Result<RenderSourceRecord, RenderMatrixError> {
        let removed = self
            .sources
            .remove(&source_id)
            .ok_or(RenderMatrixError::SourceNotFound { source_id })?;
        self.cells.retain(|(_, sid), _| *sid != source_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn region(&self, region_id: RegionId) -> Option<&TimelineRegionRecord> {
        self.regions.get(&region_id)
    }

    pub fn source(&self, source_id: RenderSourceId) -> Option<&RenderSourceRecord> {
        self.sources.get(&source_id)
    }

    pub fn regions(&self) -> &BTreeMap<RegionId, TimelineRegionRecord> {
        &self.regions
    }

    pub fn sources(&self) -> &BTreeMap<RenderSourceId, RenderSourceRecord> {
        &self.sources
    }

    pub fn cells(&self) -> &BTreeMap<(RegionId, RenderSourceId), RenderMatrixCell> {
        &self.cells
    }

    pub fn snapshot_selection(&self) -> MatrixSelectionSnapshot {
        MatrixSelectionSnapshot {
            revision: self.revision,
            cells: self.cells.clone(),
        }
    }

    pub fn restore_selection(&mut self, snapshot: MatrixSelectionSnapshot) {
        self.cells = snapshot.cells;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn set_cell(
        &mut self,
        region_id: RegionId,
        source_id: RenderSourceId,
        enabled: bool,
    ) -> Result<(), RenderMatrixError> {
        let region = self
            .regions
            .get(&region_id)
            .ok_or(RenderMatrixError::RegionNotFound { region_id })?;
        if region.locked {
            return Err(RenderMatrixError::RegionLocked { region_id });
        }
        if !self.sources.contains_key(&source_id) {
            return Err(RenderMatrixError::SourceNotFound { source_id });
        }
        let key = (region_id, source_id);
        if let Some(cell) = self.cells.get_mut(&key) {
            cell.enabled = enabled;
        } else if enabled {
            self.cells.insert(
                key,
                RenderMatrixCell {
                    region_id,
                    source_id,
                    enabled: true,
                    preset_override_id: None,
                    custom_suffix: None,
                    custom_tag_overrides: BTreeMap::new(),
                },
            );
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_cell_preset_override(
        &mut self,
        region_id: RegionId,
        source_id: RenderSourceId,
        preset_override_id: Option<String>,
    ) -> Result<(), RenderMatrixError> {
        if !self.regions.contains_key(&region_id) {
            return Err(RenderMatrixError::RegionNotFound { region_id });
        }
        if !self.sources.contains_key(&source_id) {
            return Err(RenderMatrixError::SourceNotFound { source_id });
        }
        let key = (region_id, source_id);
        let cell = self.cells.entry(key).or_insert(RenderMatrixCell {
            region_id,
            source_id,
            enabled: false,
            preset_override_id: None,
            custom_suffix: None,
            custom_tag_overrides: BTreeMap::new(),
        });
        cell.preset_override_id = preset_override_id;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_cell_custom_suffix(
        &mut self,
        region_id: RegionId,
        source_id: RenderSourceId,
        custom_suffix: Option<String>,
    ) -> Result<(), RenderMatrixError> {
        if !self.regions.contains_key(&region_id) {
            return Err(RenderMatrixError::RegionNotFound { region_id });
        }
        if !self.sources.contains_key(&source_id) {
            return Err(RenderMatrixError::SourceNotFound { source_id });
        }
        let key = (region_id, source_id);
        let cell = self.cells.entry(key).or_insert(RenderMatrixCell {
            region_id,
            source_id,
            enabled: false,
            preset_override_id: None,
            custom_suffix: None,
            custom_tag_overrides: BTreeMap::new(),
        });
        cell.custom_suffix = custom_suffix;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn apply_cell_mode(
        &mut self,
        region_id: RegionId,
        source_id: RenderSourceId,
        mode: MatrixSelectionMode,
    ) -> Result<bool, RenderMatrixError> {
        let next = match mode {
            MatrixSelectionMode::Include => true,
            MatrixSelectionMode::Exclude => false,
            MatrixSelectionMode::Toggle => !self.is_cell_selected(region_id, source_id),
        };
        self.set_cell(region_id, source_id, next)?;
        Ok(next)
    }

    pub fn select_row_region(
        &mut self,
        region_id: RegionId,
        mode: MatrixSelectionMode,
    ) -> Result<usize, RenderMatrixError> {
        let region = self
            .regions
            .get(&region_id)
            .ok_or(RenderMatrixError::RegionNotFound { region_id })?;
        if region.locked {
            return Err(RenderMatrixError::RegionLocked { region_id });
        }
        let source_ids: Vec<RenderSourceId> = self.sources.keys().copied().collect();
        let mut changed = 0usize;
        for sid in source_ids {
            let before = self.is_cell_selected(region_id, sid);
            let after = self.apply_cell_mode(region_id, sid, mode)?;
            if before != after {
                changed += 1;
            }
        }
        Ok(changed)
    }

    pub fn select_column_source(
        &mut self,
        source_id: RenderSourceId,
        mode: MatrixSelectionMode,
    ) -> Result<usize, RenderMatrixError> {
        if !self.sources.contains_key(&source_id) {
            return Err(RenderMatrixError::SourceNotFound { source_id });
        }
        let region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| !r.locked)
            .map(|r| r.id)
            .collect();
        let mut changed = 0usize;
        for rid in region_ids {
            let before = self.is_cell_selected(rid, source_id);
            let after = self.apply_cell_mode(rid, source_id, mode)?;
            if before != after {
                changed += 1;
            }
        }
        Ok(changed)
    }

    pub fn select_all(&mut self) -> usize {
        let region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| !r.locked)
            .map(|r| r.id)
            .collect();
        let source_ids: Vec<RenderSourceId> = self.sources.keys().copied().collect();
        let mut changed = 0usize;
        for rid in region_ids {
            for &sid in &source_ids {
                if !self.is_cell_selected(rid, sid) {
                    if self.set_cell(rid, sid, true).is_ok() {
                        changed += 1;
                    }
                }
            }
        }
        changed
    }

    pub fn clear_all(&mut self) -> usize {
        let unlocked_keys: Vec<(RegionId, RenderSourceId)> = self
            .cells
            .iter()
            .filter(|((rid, _), cell)| {
                cell.enabled && self.regions.get(rid).is_some_and(|r| !r.locked)
            })
            .map(|(k, _)| *k)
            .collect();
        let mut changed = 0usize;
        for (rid, sid) in unlocked_keys {
            if let Some(cell) = self.cells.get_mut(&(rid, sid)) {
                cell.enabled = false;
                changed += 1;
            }
        }
        if changed > 0 {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    pub fn invert_selection(&mut self) -> usize {
        let region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| !r.locked)
            .map(|r| r.id)
            .collect();
        let source_ids: Vec<RenderSourceId> = self.sources.keys().copied().collect();
        let mut changed = 0usize;
        for rid in region_ids {
            for &sid in &source_ids {
                let target = !self.is_cell_selected(rid, sid);
                if self.set_cell(rid, sid, target).is_ok() {
                    changed += 1;
                }
            }
        }
        changed
    }

    pub fn select_by_source_kind(
        &mut self,
        kind: RenderSourceKind,
        mode: MatrixSelectionMode,
    ) -> usize {
        let source_ids: Vec<RenderSourceId> = self
            .sources
            .values()
            .filter(|s| s.kind == kind)
            .map(|s| s.id)
            .collect();
        let mut changed = 0usize;
        for sid in source_ids {
            if let Ok(c) = self.select_column_source(sid, mode) {
                changed += c;
            }
        }
        changed
    }

    pub fn select_by_region_tag(&mut self, tag: &str, mode: MatrixSelectionMode) -> usize {
        let region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| !r.locked && r.tags.contains(tag))
            .map(|r| r.id)
            .collect();
        let mut changed = 0usize;
        for rid in region_ids {
            if let Ok(c) = self.select_row_region(rid, mode) {
                changed += c;
            }
        }
        changed
    }

    pub fn select_by_source_tag(&mut self, tag: &str, mode: MatrixSelectionMode) -> usize {
        let source_ids: Vec<RenderSourceId> = self
            .sources
            .values()
            .filter(|s| s.tags.contains(tag))
            .map(|s| s.id)
            .collect();
        let mut changed = 0usize;
        for sid in source_ids {
            if let Ok(c) = self.select_column_source(sid, mode) {
                changed += c;
            }
        }
        changed
    }

    pub fn select_by_time_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        mode: MatrixSelectionMode,
    ) -> usize {
        if start_tick >= end_tick {
            return 0;
        }
        let region_ids: Vec<RegionId> = self
            .regions
            .values()
            .filter(|r| !r.locked && r.start_tick < end_tick && r.end_tick > start_tick)
            .map(|r| r.id)
            .collect();
        let mut changed = 0usize;
        for rid in region_ids {
            if let Ok(c) = self.select_row_region(rid, mode) {
                changed += c;
            }
        }
        changed
    }

    pub fn is_cell_selected(&self, region_id: RegionId, source_id: RenderSourceId) -> bool {
        self.cells
            .get(&(region_id, source_id))
            .is_some_and(|c| c.enabled)
    }

    pub fn selected_cell_count(&self) -> usize {
        self.cells.values().filter(|c| c.enabled).count()
    }

    pub fn row_selection_count(&self, region_id: RegionId) -> usize {
        self.cells
            .iter()
            .filter(|((rid, _), c)| *rid == region_id && c.enabled)
            .count()
    }

    pub fn column_selection_count(&self, source_id: RenderSourceId) -> usize {
        self.cells
            .iter()
            .filter(|((_, sid), c)| *sid == source_id && c.enabled)
            .count()
    }

    pub fn matrix_summary(&self) -> MatrixSelectionSummary {
        MatrixSelectionSummary {
            region_count: self.regions.len(),
            source_count: self.sources.len(),
            enabled_cell_count: self.selected_cell_count(),
            locked_region_count: self.regions.values().filter(|r| r.locked).count(),
            muted_source_count: self.sources.values().filter(|s| s.muted).count(),
            archived_source_count: self.sources.values().filter(|s| s.archived).count(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WildcardSegment {
    Literal(String),
    Token {
        kind: WildcardTokenKind,
        zero_pad_width: Option<u8>,
        fallback: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildcardTemplate {
    pub raw: String,
    pub segments: Vec<WildcardSegment>,
    pub case_policy: CaseTransformPolicy,
    pub space_replacement: Option<char>,
    pub max_filename_chars: usize,
    pub allow_subfolders: bool,
    pub separator_policy: PathSeparatorPolicy,
}

impl WildcardTemplate {
    pub fn parse(raw: &str) -> Result<Self, RenderMatrixError> {
        let segments = parse_wildcard_segments(raw)?;
        let template = Self {
            raw: raw.to_string(),
            segments,
            case_policy: CaseTransformPolicy::Preserve,
            space_replacement: None,
            max_filename_chars: MAX_FILENAME_CHARS,
            allow_subfolders: true,
            separator_policy: PathSeparatorPolicy::ForwardSlash,
        };
        template.validate()?;
        Ok(template)
    }

    pub fn with_options(
        mut self,
        case_policy: CaseTransformPolicy,
        space_replacement: Option<char>,
        max_filename_chars: usize,
        allow_subfolders: bool,
        separator_policy: PathSeparatorPolicy,
    ) -> Result<Self, RenderMatrixError> {
        if max_filename_chars < 8 {
            return Err(RenderMatrixError::InvalidFilenameLength {
                actual: max_filename_chars,
            });
        }
        self.case_policy = case_policy;
        self.space_replacement = space_replacement;
        self.max_filename_chars = max_filename_chars;
        self.allow_subfolders = allow_subfolders;
        self.separator_policy = separator_policy;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), RenderMatrixError> {
        if self.raw.trim().is_empty() {
            return Err(RenderMatrixError::TemplateEmpty);
        }
        let char_count = self.raw.chars().count();
        if char_count > MAX_TEMPLATE_CHARS {
            return Err(RenderMatrixError::TemplateTooLong {
                actual: char_count,
                limit: MAX_TEMPLATE_CHARS,
            });
        }
        if self.raw.starts_with('/') || self.raw.starts_with('\\') {
            return Err(RenderMatrixError::TemplateAbsolutePath {
                raw: self.raw.clone(),
            });
        }
        if has_windows_drive_prefix(&self.raw) {
            return Err(RenderMatrixError::TemplateAbsolutePath {
                raw: self.raw.clone(),
            });
        }
        for part in self.raw.split(['/', '\\']) {
            if part == ".." {
                return Err(RenderMatrixError::TemplatePathTraversal {
                    raw: self.raw.clone(),
                });
            }
        }
        if self.max_filename_chars < 8 {
            return Err(RenderMatrixError::InvalidFilenameLength {
                actual: self.max_filename_chars,
            });
        }
        Ok(())
    }

    pub fn referenced_tokens(&self) -> Vec<WildcardTokenKind> {
        let mut out = Vec::new();
        for seg in &self.segments {
            if let WildcardSegment::Token { kind, .. } = seg {
                out.push(kind.clone());
            }
        }
        out
    }
}

fn has_windows_drive_prefix(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn parse_wildcard_segments(raw: &str) -> Result<Vec<WildcardSegment>, RenderMatrixError> {
    if raw.trim().is_empty() {
        return Err(RenderMatrixError::TemplateEmpty);
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut segments = Vec::new();
    let mut literal_buf = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        if chars[i] != '$' {
            literal_buf.push(chars[i]);
            i += 1;
            continue;
        }
        if i + 1 < chars.len() && chars[i + 1] == '$' {
            literal_buf.push('$');
            i += 2;
            continue;
        }
        if !literal_buf.is_empty() {
            segments.push(WildcardSegment::Literal(std::mem::take(&mut literal_buf)));
        }
        let token_start = i;
        i += 1;
        if i >= chars.len() {
            return Err(RenderMatrixError::TemplateUnclosedToken {
                offset: token_start,
            });
        }
        if chars[i] == '{' {
            i += 1;
            let mut inner = String::new();
            let mut closed = false;
            while i < chars.len() {
                if chars[i] == '}' {
                    closed = true;
                    i += 1;
                    break;
                }
                inner.push(chars[i]);
                i += 1;
            }
            if !closed {
                return Err(RenderMatrixError::TemplateUnclosedToken {
                    offset: token_start,
                });
            }
            segments.push(parse_token_expression(&inner)?);
        } else {
            let mut expr = String::new();
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == ':') {
                if chars[i] == ':' && !expr.eq_ignore_ascii_case("tag") {
                    let mut rest = String::new();
                    let mut j = i + 1;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        rest.push(chars[j]);
                        j += 1;
                    }
                    if !rest.is_empty() {
                        expr.push(':');
                        expr.push_str(&rest);
                        i = j;
                        break;
                    }
                    break;
                }
                expr.push(chars[i]);
                i += 1;
            }
            if expr.is_empty() {
                return Err(RenderMatrixError::TemplateUnclosedToken {
                    offset: token_start,
                });
            }
            segments.push(parse_token_expression(&expr)?);
        }
    }

    if !literal_buf.is_empty() {
        segments.push(WildcardSegment::Literal(literal_buf));
    }
    Ok(segments)
}

fn parse_token_expression(expr: &str) -> Result<WildcardSegment, RenderMatrixError> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err(RenderMatrixError::TemplateUnknownToken {
            token: expr.to_string(),
        });
    }
    let (main_part, fallback) = match trimmed.split_once('|') {
        Some((left, right)) => (left.trim(), Some(right.trim().to_string())),
        None => (trimmed, None),
    };
    let (token_name, zero_pad_width) = if main_part.to_ascii_lowercase().starts_with("tag:") {
        (main_part, None)
    } else if let Some((name_part, width_part)) = main_part.split_once(':') {
        let width_trimmed = width_part.trim();
        let parsed = width_trimmed
            .parse::<u8>()
            .ok()
            .filter(|w| *w >= 1 && *w <= 12);
        match parsed {
            Some(w) => (name_part.trim(), Some(w)),
            None => {
                return Err(RenderMatrixError::TemplateInvalidWidth {
                    token: name_part.trim().to_string(),
                    raw_width: width_trimmed.to_string(),
                });
            }
        }
    } else {
        (main_part, None)
    };
    let kind = WildcardTokenKind::from_token_name(token_name)?;
    Ok(WildcardSegment::Token {
        kind,
        zero_pad_width,
        fallback,
    })
}

fn is_windows_reserved_device(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn sanitize_filename_segment(
    input: &str,
    space_replacement: Option<char>,
    case_policy: CaseTransformPolicy,
) -> (String, bool) {
    let mut sanitized = false;
    let mut out = String::new();
    for ch in input.chars() {
        let illegal =
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control();
        if illegal {
            out.push('_');
            sanitized = true;
        } else if ch == ' ' {
            if let Some(rep) = space_replacement {
                out.push(rep);
                sanitized = true;
            } else {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim().trim_end_matches('.').to_string();
    if trimmed.len() != out.len() {
        sanitized = true;
    }
    let mut final_text = if trimmed.is_empty() {
        sanitized = true;
        "untitled".to_string()
    } else if is_windows_reserved_device(&trimmed) {
        sanitized = true;
        format!("_{}", trimmed)
    } else {
        trimmed
    };
    final_text = apply_case_transform(&final_text, case_policy);
    (final_text, sanitized)
}

fn apply_case_transform(input: &str, policy: CaseTransformPolicy) -> String {
    match policy {
        CaseTransformPolicy::Preserve => input.to_string(),
        CaseTransformPolicy::Lowercase => input.to_lowercase(),
        CaseTransformPolicy::Uppercase => input.to_uppercase(),
        CaseTransformPolicy::TitleCase => {
            let mut out = String::new();
            let mut start_word = true;
            for ch in input.chars() {
                if ch == '_' || ch == '-' || ch == ' ' || ch == '.' {
                    out.push(ch);
                    start_word = true;
                } else if start_word {
                    for uc in ch.to_uppercase() {
                        out.push(uc);
                    }
                    start_word = false;
                } else {
                    for lc in ch.to_lowercase() {
                        out.push(lc);
                    }
                }
            }
            out
        }
    }
}

fn format_numeric_with_pad(value: u64, width: Option<u8>) -> String {
    match width {
        Some(w) => format!("{:0width$}", value, width = w as usize),
        None => format!("{}", value),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WildcardPreviewReport {
    pub relative_path: String,
    pub resolved_tokens: BTreeMap<String, String>,
    pub was_sanitized: bool,
    pub was_truncated: bool,
    pub subfolder_depth: usize,
}

pub fn resolve_token_value(
    kind: &WildcardTokenKind,
    zero_pad_width: Option<u8>,
    fallback: Option<&str>,
    region: &TimelineRegionRecord,
    source: &RenderSourceRecord,
    preset: &RenderFormatPreset,
    context: &RenderExportContext,
    cell: Option<&RenderMatrixCell>,
) -> String {
    let raw = match kind {
        WildcardTokenKind::RegionName => region.name.clone(),
        WildcardTokenKind::RegionIndex => {
            format_numeric_with_pad(region.index as u64, zero_pad_width)
        }
        WildcardTokenKind::RegionStartBar => {
            format_numeric_with_pad(region.start_bar as u64, zero_pad_width)
        }
        WildcardTokenKind::RegionLengthSec => {
            let ms = estimate_region_duration_ms(region, context.ppq);
            let secs = (ms + 500) / 1000;
            format_numeric_with_pad(secs, zero_pad_width)
        }
        WildcardTokenKind::TrackName => source.name.clone(),
        WildcardTokenKind::TrackNumber => {
            format_numeric_with_pad(source.track_number as u64, zero_pad_width)
        }
        WildcardTokenKind::SourceKind => source.kind.token_slug().to_string(),
        WildcardTokenKind::ProjectName => context.project_name.clone(),
        WildcardTokenKind::SampleRate => preset.sample_rate.as_u32().to_string(),
        WildcardTokenKind::BitDepth => preset.bit_depth.token_slug().to_string(),
        WildcardTokenKind::ChannelLayout => source.channel_layout.token_slug().to_string(),
        WildcardTokenKind::TempoBpm => region.tempo_bpm_text(),
        WildcardTokenKind::TimeSig => region.time_sig_text(),
        WildcardTokenKind::DateIso => context.date_iso.clone(),
        WildcardTokenKind::Year => context.year.clone(),
        WildcardTokenKind::Month => context.month.clone(),
        WildcardTokenKind::Day => context.day.clone(),
        WildcardTokenKind::FormatExt => preset.container.extension().to_string(),
        WildcardTokenKind::ParentFolder => source.parent_folder.clone(),
        WildcardTokenKind::CustomTag(tag_name) => {
            if let Some(ov) = cell.and_then(|c| c.custom_tag_overrides.get(tag_name)) {
                ov.clone()
            } else if let Some(ctx_val) = context.custom_tags.get(tag_name) {
                ctx_val.clone()
            } else {
                String::new()
            }
        }
    };
    if raw.trim().is_empty() {
        fallback.unwrap_or("").to_string()
    } else {
        raw
    }
}

pub fn preview_wildcard_expansion(
    template: &WildcardTemplate,
    region: &TimelineRegionRecord,
    source: &RenderSourceRecord,
    preset: &RenderFormatPreset,
    context: &RenderExportContext,
    cell: Option<&RenderMatrixCell>,
) -> WildcardPreviewReport {
    let mut assembled = String::new();
    let mut resolved_tokens = BTreeMap::new();
    let mut was_sanitized = false;

    for seg in &template.segments {
        match seg {
            WildcardSegment::Literal(lit) => assembled.push_str(lit),
            WildcardSegment::Token {
                kind,
                zero_pad_width,
                fallback,
            } => {
                let value = resolve_token_value(
                    kind,
                    *zero_pad_width,
                    fallback.as_deref(),
                    region,
                    source,
                    preset,
                    context,
                    cell,
                );
                resolved_tokens.insert(kind.canonical_name(), value.clone());
                assembled.push_str(&value);
            }
        }
    }

    if let Some(suffix) = cell.and_then(|c| c.custom_suffix.as_deref()) {
        if !suffix.trim().is_empty() {
            assembled.push('_');
            assembled.push_str(suffix.trim());
        }
    }

    let raw_parts: Vec<&str> = assembled.split(['/', '\\']).collect();
    let mut clean_parts = Vec::new();
    for part in raw_parts {
        if part.trim().is_empty() || part == "." || part == ".." {
            if !part.is_empty() {
                was_sanitized = true;
            }
            continue;
        }
        let (clean_part, seg_sanitized) =
            sanitize_filename_segment(part, template.space_replacement, template.case_policy);
        if seg_sanitized {
            was_sanitized = true;
        }
        clean_parts.push(clean_part);
    }

    if clean_parts.is_empty() {
        clean_parts.push("untitled".to_string());
        was_sanitized = true;
    }

    let mut was_truncated = false;
    let relative_stem = if !template.allow_subfolders && clean_parts.len() > 1 {
        was_sanitized = true;
        clean_parts.join("_")
    } else {
        clean_parts.join("/")
    };

    let mut final_parts: Vec<String> = relative_stem.split('/').map(|s| s.to_string()).collect();
    if let Some(last) = final_parts.last_mut() {
        let len_chars = last.chars().count();
        if len_chars > template.max_filename_chars {
            *last = last.chars().take(template.max_filename_chars).collect();
            was_truncated = true;
        }
    }

    let ext = preset.container.extension();
    let ext_suffix = format!(".{}", ext);
    let mut joined = final_parts.join("/");
    if !joined.to_ascii_lowercase().ends_with(&ext_suffix) {
        joined.push_str(&ext_suffix);
    }

    let sep = match template.separator_policy {
        PathSeparatorPolicy::ForwardSlash => "/",
        PathSeparatorPolicy::PlatformSafe => "/",
    };
    let normalized = joined.replace('/', sep);
    let subfolder_depth = final_parts.len().saturating_sub(1);

    WildcardPreviewReport {
        relative_path: normalized,
        resolved_tokens,
        was_sanitized,
        was_truncated,
        subfolder_depth,
    }
}

pub fn estimate_region_duration_ms(region: &TimelineRegionRecord, ppq: u32) -> u64 {
    if ppq == 0 || region.tempo_bpm_x100 == 0 {
        return 0;
    }
    let ticks = region.length_ticks() as u128;
    let numerator = ticks.saturating_mul(6_000_000u128);
    let denominator = (ppq as u128).saturating_mul(region.tempo_bpm_x100 as u128);
    if denominator == 0 {
        return 0;
    }
    (numerator / denominator) as u64
}

pub fn estimate_audio_bytes(
    duration_ms: u64,
    tail_ms: u32,
    preset: &RenderFormatPreset,
    channel_layout: ChannelLayoutKind,
) -> Result<u64, RenderMatrixError> {
    let total_ms = duration_ms.checked_add(tail_ms as u64).ok_or_else(|| {
        RenderMatrixError::ArithmeticOverflow {
            operation: "总时长累加".to_string(),
        }
    })?;
    let sample_rate = preset.sample_rate.as_u32() as u128;
    let frames = (total_ms as u128).checked_mul(sample_rate).ok_or_else(|| {
        RenderMatrixError::ArithmeticOverflow {
            operation: "采样帧数计算".to_string(),
        }
    })? / 1000u128;
    let bytes_per_frame = preset
        .bit_depth
        .bytes_per_sample()
        .checked_mul(channel_layout.channel_count())
        .ok_or_else(|| RenderMatrixError::ArithmeticOverflow {
            operation: "每帧字节数计算".to_string(),
        })? as u128;
    let raw_bytes = frames.checked_mul(bytes_per_frame).ok_or_else(|| {
        RenderMatrixError::ArithmeticOverflow {
            operation: "原始 PCM 字节数计算".to_string(),
        }
    })?;
    let ratio = preset.container.compression_ratio_percent() as u128;
    let estimated = (raw_bytes.saturating_mul(ratio) / 100u128).saturating_add(44u128);
    u64::try_from(estimated).map_err(|_| RenderMatrixError::ArithmeticOverflow {
        operation: "音频字节数转换".to_string(),
    })
}

fn append_collision_suffix(relative_path: &str, index: u32) -> String {
    match relative_path.rsplit_once('.') {
        Some((stem, ext)) => format!("{}_{:03}.{}", stem, index, ext),
        None => format!("{}_{:03}", relative_path, index),
    }
}

fn join_output_path(root: &str, relative: &str) -> String {
    let trimmed_root = root.trim_end_matches(['/', '\\']);
    let trimmed_rel = relative.trim_start_matches(['/', '\\']);
    format!("{}/{}", trimmed_root, trimmed_rel)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedMatrixCell {
    pub region_id: RegionId,
    pub source_id: RenderSourceId,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionGroup {
    pub normalized_path: String,
    pub job_ids: Vec<RenderJobId>,
    pub resolution: ConflictResolutionPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedRenderJob {
    pub job_id: RenderJobId,
    pub region_id: RegionId,
    pub source_id: RenderSourceId,
    pub preset_id: String,
    pub relative_path: String,
    pub full_output_path: String,
    pub container: AudioContainerFormat,
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepthKind,
    pub channel_layout: ChannelLayoutKind,
    pub estimated_duration_ms: u64,
    pub tail_ms: u32,
    pub estimated_bytes: u64,
    pub collision_index: u32,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderBatchPlan {
    pub batch_id: RenderBatchId,
    pub matrix_revision: u64,
    pub phase: BatchPhase,
    pub conflict_policy: ConflictResolutionPolicy,
    pub jobs: Vec<PlannedRenderJob>,
    pub skipped_cells: Vec<SkippedMatrixCell>,
    pub collisions: Vec<CollisionGroup>,
    pub total_estimated_duration_ms: u64,
    pub total_estimated_bytes: u64,
}

impl RenderBatchPlan {
    pub fn manifest_digest_hex(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        let mut feed = |bytes: &[u8]| {
            for &b in bytes {
                hash ^= b as u64;
                hash = hash.wrapping_mul(prime);
            }
        };
        feed(&self.batch_id.0.to_le_bytes());
        feed(&self.matrix_revision.to_le_bytes());
        for job in &self.jobs {
            feed(&job.job_id.0.to_le_bytes());
            feed(&job.region_id.0.to_le_bytes());
            feed(&job.source_id.0.to_le_bytes());
            feed(job.relative_path.as_bytes());
            feed(&job.estimated_duration_ms.to_le_bytes());
            feed(&job.estimated_bytes.to_le_bytes());
        }
        format!("{:016x}", hash)
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "批次 {}：共 {} 项可执行任务，跳过 {} 项，冲突 {} 组，预计总大小 {} 字节",
            self.batch_id.0,
            self.jobs.len(),
            self.skipped_cells.len(),
            self.collisions.len(),
            self.total_estimated_bytes
        )
    }
}

pub fn build_render_batch_plan(
    batch_id: RenderBatchId,
    matrix: &RenderMatrixState,
    template: &WildcardTemplate,
    catalog: &RenderPresetCatalog,
    default_preset_id: &str,
    context: &RenderExportContext,
    conflict_policy: ConflictResolutionPolicy,
    skip_muted_sources: bool,
) -> Result<RenderBatchPlan, RenderMatrixError> {
    context.validate()?;
    template.validate()?;
    let default_preset = catalog.get(default_preset_id)?;

    let enabled_cells: Vec<&RenderMatrixCell> =
        matrix.cells.values().filter(|c| c.enabled).collect();
    if enabled_cells.is_empty() {
        return Err(RenderMatrixError::NoSelectedCells);
    }

    let mut skipped_cells = Vec::new();
    let mut raw_jobs = Vec::new();
    let mut next_job_id = 1u64;

    for cell in enabled_cells {
        let Some(region) = matrix.regions.get(&cell.region_id) else {
            skipped_cells.push(SkippedMatrixCell {
                region_id: cell.region_id,
                source_id: cell.source_id,
                reason_zh: "区域已不存在".to_string(),
            });
            continue;
        };
        let Some(source) = matrix.sources.get(&cell.source_id) else {
            skipped_cells.push(SkippedMatrixCell {
                region_id: cell.region_id,
                source_id: cell.source_id,
                reason_zh: "输出源已不存在".to_string(),
            });
            continue;
        };
        if !region.enabled {
            skipped_cells.push(SkippedMatrixCell {
                region_id: cell.region_id,
                source_id: cell.source_id,
                reason_zh: "区域已禁用".to_string(),
            });
            continue;
        }
        if source.archived {
            skipped_cells.push(SkippedMatrixCell {
                region_id: cell.region_id,
                source_id: cell.source_id,
                reason_zh: "输出源已归档".to_string(),
            });
            continue;
        }
        if skip_muted_sources && source.muted {
            skipped_cells.push(SkippedMatrixCell {
                region_id: cell.region_id,
                source_id: cell.source_id,
                reason_zh: "输出源处于静音状态".to_string(),
            });
            continue;
        }

        let preset = match cell.preset_override_id.as_deref() {
            Some(pid) => catalog.get(pid)?,
            None => default_preset,
        };
        let preview =
            preview_wildcard_expansion(template, region, source, preset, context, Some(cell));
        let duration_ms = estimate_region_duration_ms(region, context.ppq);
        let tail_ms = preset.tail_policy.estimated_tail_ms();
        let estimated_bytes =
            estimate_audio_bytes(duration_ms, tail_ms, preset, source.channel_layout)?;

        let mut warnings_zh = Vec::new();
        if preview.was_sanitized {
            warnings_zh.push("文件名包含非法字符或保留名，已自动规范化".to_string());
        }
        if preview.was_truncated {
            warnings_zh.push("文件名超出长度上限，已自动截断".to_string());
        }

        let job = PlannedRenderJob {
            job_id: RenderJobId(next_job_id),
            region_id: region.id,
            source_id: source.id,
            preset_id: preset.id.clone(),
            relative_path: preview.relative_path.clone(),
            full_output_path: join_output_path(&context.output_root, &preview.relative_path),
            container: preset.container,
            sample_rate: preset.sample_rate,
            bit_depth: preset.bit_depth,
            channel_layout: source.channel_layout,
            estimated_duration_ms: duration_ms,
            tail_ms,
            estimated_bytes,
            collision_index: 0,
            warnings_zh,
        };
        next_job_id = next_job_id.saturating_add(1);
        raw_jobs.push(job);
    }

    if raw_jobs.is_empty() {
        return Err(RenderMatrixError::NoRunnableJobs);
    }

    let mut path_buckets: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, job) in raw_jobs.iter().enumerate() {
        let key = job.relative_path.to_ascii_lowercase();
        path_buckets.entry(key).or_default().push(idx);
    }

    let mut collisions = Vec::new();
    let mut skip_indices = BTreeSet::new();
    let mut occupied_paths: BTreeSet<String> = raw_jobs
        .iter()
        .map(|j| j.relative_path.to_ascii_lowercase())
        .collect();

    for (norm_path, indices) in &path_buckets {
        if indices.len() <= 1 {
            continue;
        }
        let job_ids: Vec<RenderJobId> = indices.iter().map(|&i| raw_jobs[i].job_id).collect();
        collisions.push(CollisionGroup {
            normalized_path: norm_path.clone(),
            job_ids,
            resolution: conflict_policy,
        });

        match conflict_policy {
            ConflictResolutionPolicy::Reject => {
                return Err(RenderMatrixError::PathCollisionRejected {
                    normalized_path: norm_path.clone(),
                    count: indices.len(),
                });
            }
            ConflictResolutionPolicy::OverwriteExisting => {
                for &idx in indices.iter().skip(1) {
                    raw_jobs[idx]
                        .warnings_zh
                        .push("存在重名冲突，将按策略覆盖先前文件".to_string());
                }
            }
            ConflictResolutionPolicy::SkipDuplicate => {
                for &idx in indices.iter().skip(1) {
                    skip_indices.insert(idx);
                    skipped_cells.push(SkippedMatrixCell {
                        region_id: raw_jobs[idx].region_id,
                        source_id: raw_jobs[idx].source_id,
                        reason_zh: "输出路径重复，已按策略跳过".to_string(),
                    });
                }
            }
            ConflictResolutionPolicy::AutoIncrement => {
                for &idx in indices.iter().skip(1) {
                    let base_rel = raw_jobs[idx].relative_path.clone();
                    let mut chosen = None;
                    for attempt in 1..=MAX_COLLISION_ATTEMPTS {
                        let candidate = append_collision_suffix(&base_rel, attempt);
                        let key = candidate.to_ascii_lowercase();
                        if !occupied_paths.contains(&key) {
                            occupied_paths.insert(key);
                            chosen = Some((attempt, candidate));
                            break;
                        }
                    }
                    let Some((attempt, new_rel)) = chosen else {
                        return Err(RenderMatrixError::CollisionLimitExceeded {
                            base_path: base_rel,
                        });
                    };
                    raw_jobs[idx].collision_index = attempt;
                    raw_jobs[idx].full_output_path =
                        join_output_path(&context.output_root, &new_rel);
                    raw_jobs[idx].relative_path = new_rel;
                    raw_jobs[idx]
                        .warnings_zh
                        .push(format!("检测到重名冲突，已自动附加序号 {:03}", attempt));
                }
            }
        }
    }

    let mut final_jobs = Vec::new();
    let mut total_duration = 0u64;
    let mut total_bytes = 0u64;
    for (idx, job) in raw_jobs.into_iter().enumerate() {
        if skip_indices.contains(&idx) {
            continue;
        }
        total_duration = total_duration.saturating_add(job.estimated_duration_ms);
        total_bytes = total_bytes.saturating_add(job.estimated_bytes);
        final_jobs.push(job);
    }

    if final_jobs.is_empty() {
        return Err(RenderMatrixError::NoRunnableJobs);
    }

    Ok(RenderBatchPlan {
        batch_id,
        matrix_revision: matrix.revision,
        phase: BatchPhase::Planned,
        conflict_policy,
        jobs: final_jobs,
        skipped_cells,
        collisions,
        total_estimated_duration_ms: total_duration,
        total_estimated_bytes: total_bytes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderJobProgress {
    pub job_id: RenderJobId,
    pub status: RenderJobStatus,
    pub bytes_written: u64,
    pub elapsed_ms: u64,
    pub error_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderBatchExecutor {
    plan: RenderBatchPlan,
    progress: BTreeMap<RenderJobId, RenderJobProgress>,
    phase: BatchPhase,
}

impl RenderBatchExecutor {
    pub fn new(plan: RenderBatchPlan) -> Self {
        let mut progress = BTreeMap::new();
        for job in &plan.jobs {
            progress.insert(
                job.job_id,
                RenderJobProgress {
                    job_id: job.job_id,
                    status: RenderJobStatus::Planned,
                    bytes_written: 0,
                    elapsed_ms: 0,
                    error_zh: None,
                },
            );
        }
        Self {
            phase: plan.phase,
            plan,
            progress,
        }
    }

    pub fn phase(&self) -> BatchPhase {
        self.phase
    }

    pub fn plan(&self) -> &RenderBatchPlan {
        &self.plan
    }

    pub fn job_progress(&self, job_id: RenderJobId) -> Option<&RenderJobProgress> {
        self.progress.get(&job_id)
    }

    pub fn start_batch(&mut self) -> Result<(), RenderMatrixError> {
        if !matches!(self.phase, BatchPhase::Planned | BatchPhase::Validated) {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "开始导出".to_string(),
            });
        }
        self.phase = BatchPhase::Exporting;
        Ok(())
    }

    pub fn mark_job_completed(
        &mut self,
        job_id: RenderJobId,
        bytes_written: u64,
        elapsed_ms: u64,
    ) -> Result<(), RenderMatrixError> {
        if self.phase != BatchPhase::Exporting {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "标记任务完成".to_string(),
            });
        }
        let entry = self
            .progress
            .get_mut(&job_id)
            .ok_or(RenderMatrixError::JobNotFound { job_id })?;
        if entry.status != RenderJobStatus::Planned {
            return Err(RenderMatrixError::InvalidJobTransition {
                job_id,
                from: entry.status.label_zh().to_string(),
                action: "标记完成".to_string(),
            });
        }
        entry.status = RenderJobStatus::Completed;
        entry.bytes_written = bytes_written;
        entry.elapsed_ms = elapsed_ms;
        entry.error_zh = None;
        self.refresh_batch_phase();
        Ok(())
    }

    pub fn mark_job_failed(
        &mut self,
        job_id: RenderJobId,
        error_zh: String,
        elapsed_ms: u64,
    ) -> Result<(), RenderMatrixError> {
        if self.phase != BatchPhase::Exporting {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "标记任务失败".to_string(),
            });
        }
        let entry = self
            .progress
            .get_mut(&job_id)
            .ok_or(RenderMatrixError::JobNotFound { job_id })?;
        if entry.status != RenderJobStatus::Planned {
            return Err(RenderMatrixError::InvalidJobTransition {
                job_id,
                from: entry.status.label_zh().to_string(),
                action: "标记失败".to_string(),
            });
        }
        entry.status = RenderJobStatus::Failed;
        entry.elapsed_ms = elapsed_ms;
        entry.error_zh = Some(error_zh);
        self.refresh_batch_phase();
        Ok(())
    }

    pub fn mark_job_skipped(
        &mut self,
        job_id: RenderJobId,
        reason_zh: String,
    ) -> Result<(), RenderMatrixError> {
        if self.phase != BatchPhase::Exporting {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "跳过任务".to_string(),
            });
        }
        let entry = self
            .progress
            .get_mut(&job_id)
            .ok_or(RenderMatrixError::JobNotFound { job_id })?;
        if entry.status != RenderJobStatus::Planned {
            return Err(RenderMatrixError::InvalidJobTransition {
                job_id,
                from: entry.status.label_zh().to_string(),
                action: "跳过".to_string(),
            });
        }
        entry.status = RenderJobStatus::Skipped;
        entry.error_zh = Some(reason_zh);
        self.refresh_batch_phase();
        Ok(())
    }

    pub fn cancel_remaining(&mut self) -> Result<usize, RenderMatrixError> {
        if !matches!(self.phase, BatchPhase::Planned | BatchPhase::Exporting) {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "取消剩余任务".to_string(),
            });
        }
        let mut cancelled = 0usize;
        for entry in self.progress.values_mut() {
            if entry.status == RenderJobStatus::Planned {
                entry.status = RenderJobStatus::Cancelled;
                entry.error_zh = Some("用户取消批量导出".to_string());
                cancelled += 1;
            }
        }
        self.phase = BatchPhase::Cancelled;
        Ok(cancelled)
    }

    pub fn retry_failed_jobs(&mut self) -> Result<usize, RenderMatrixError> {
        if self.phase != BatchPhase::CompletedWithErrors {
            return Err(RenderMatrixError::InvalidBatchTransition {
                from: self.phase.label_zh().to_string(),
                action: "重试失败任务".to_string(),
            });
        }
        let mut reset_count = 0usize;
        for entry in self.progress.values_mut() {
            if entry.status == RenderJobStatus::Failed {
                entry.status = RenderJobStatus::Planned;
                entry.bytes_written = 0;
                entry.elapsed_ms = 0;
                entry.error_zh = None;
                reset_count += 1;
            }
        }
        if reset_count > 0 {
            self.phase = BatchPhase::Exporting;
        }
        Ok(reset_count)
    }

    fn refresh_batch_phase(&mut self) {
        let has_pending = self.progress.values().any(|p| !p.status.is_terminal());
        if has_pending {
            self.phase = BatchPhase::Exporting;
            return;
        }
        let has_failed = self
            .progress
            .values()
            .any(|p| p.status == RenderJobStatus::Failed);
        if has_failed {
            self.phase = BatchPhase::CompletedWithErrors;
        } else {
            self.phase = BatchPhase::Completed;
        }
    }

    pub fn completed_count(&self) -> usize {
        self.progress
            .values()
            .filter(|p| p.status == RenderJobStatus::Completed)
            .count()
    }

    pub fn failed_count(&self) -> usize {
        self.progress
            .values()
            .filter(|p| p.status == RenderJobStatus::Failed)
            .count()
    }

    pub fn skipped_count(&self) -> usize {
        self.progress
            .values()
            .filter(|p| p.status == RenderJobStatus::Skipped)
            .count()
    }

    pub fn cancelled_count(&self) -> usize {
        self.progress
            .values()
            .filter(|p| p.status == RenderJobStatus::Cancelled)
            .count()
    }

    pub fn progress_percent_x100(&self) -> u32 {
        let total = self.progress.len();
        if total == 0 {
            return 10_000;
        }
        let done = self
            .progress
            .values()
            .filter(|p| p.status.is_terminal())
            .count();
        ((done as u64 * 10_000) / total as u64) as u32
    }

    pub fn export_report_zh(&self) -> String {
        format!(
            "批次 {} 状态：{} | 完成 {} / 失败 {} / 跳过 {} / 取消 {}",
            self.plan.batch_id.0,
            self.phase.label_zh(),
            self.completed_count(),
            self.failed_count(),
            self.skipped_count(),
            self.cancelled_count()
        )
    }
}

#[cfg(test)]
mod tests;
