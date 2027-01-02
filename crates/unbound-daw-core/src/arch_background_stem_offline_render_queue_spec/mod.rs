use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
const CHECKPOINT_SCHEMA_VERSION: u32 = 1;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHUNK_FRAMES: u64 = 256;
const MAX_CHUNK_FRAMES: u64 = 16_777_216;
const WAV_HEADER_OVERHEAD_BYTES: u64 = 4_096;
const AIFF_HEADER_OVERHEAD_BYTES: u64 = 4_096;
const FLAC_HEADER_OVERHEAD_BYTES: u64 = 16_384;
const OGG_HEADER_OVERHEAD_BYTES: u64 = 16_384;
const SIDECAR_MANIFEST_OVERHEAD_BYTES: u64 = 65_536;
const DEFAULT_MAX_FILENAME_LEN: usize = 180;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderQueueError {
    InvalidTaskSpec(String),
    DuplicateTaskId(u64),
    TaskNotFound(u64),
    InvalidStateTransition {
        task_id: u64,
        from: TaskLifecycleState,
        to: TaskLifecycleState,
    },
    DependencyMissing {
        task_id: u64,
        dependency_id: u64,
    },
    DependencyCycle {
        task_id: u64,
        cycle_path: Vec<u64>,
    },
    InvalidNamingTemplate(String),
    NamingCollision {
        path: String,
        existing_task_id: u64,
    },
    VolumeNotFound(String),
    InsufficientDiskSpace {
        mount_point: String,
        required_bytes: u64,
        usable_bytes: u64,
    },
    VolumeReadOnly(String),
    InvalidChunkIndex {
        task_id: u64,
        chunk_index: u32,
        total_chunks: u32,
    },
    CheckpointCorrupted(String),
    SpecFingerprintMismatch {
        task_id: u64,
        expected: u64,
        actual: u64,
    },
    CircuitBreakerOpen {
        reopen_at_ms: u64,
    },
    InvalidPolicy(String),
}

impl fmt::Display for RenderQueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTaskSpec(msg) => write!(f, "分轨渲染任务规格无效：{}", msg),
            Self::DuplicateTaskId(id) => write!(f, "渲染任务编号 {} 已存在于队列中", id),
            Self::TaskNotFound(id) => write!(f, "未找到编号为 {} 的分轨渲染任务", id),
            Self::InvalidStateTransition { task_id, from, to } => write!(
                f,
                "任务 {} 不允许从状态「{}」转换至「{}」",
                task_id,
                from.label_zh(),
                to.label_zh()
            ),
            Self::DependencyMissing {
                task_id,
                dependency_id,
            } => write!(
                f,
                "任务 {} 声明的前置依赖任务 {} 不存在",
                task_id, dependency_id
            ),
            Self::DependencyCycle {
                task_id,
                cycle_path,
            } => write!(f, "任务 {} 引入循环依赖链路：{:?}", task_id, cycle_path),
            Self::InvalidNamingTemplate(msg) => write!(f, "导出命名模板语法无效：{}", msg),
            Self::NamingCollision {
                path,
                existing_task_id,
            } => write!(
                f,
                "导出目标路径「{}」与任务 {} 冲突且策略禁止自动重命名",
                path, existing_task_id
            ),
            Self::VolumeNotFound(path) => {
                write!(f, "未匹配到路径「{}」对应的已注册磁盘卷", path)
            }
            Self::InsufficientDiskSpace {
                mount_point,
                required_bytes,
                usable_bytes,
            } => write!(
                f,
                "磁盘卷「{}」可用空间不足：需要 {} 字节，扣除预留与安全余量后仅剩 {} 字节",
                mount_point, required_bytes, usable_bytes
            ),
            Self::VolumeReadOnly(mount_point) => {
                write!(f, "磁盘卷「{}」处于只读状态，无法写入渲染产物", mount_point)
            }
            Self::InvalidChunkIndex {
                task_id,
                chunk_index,
                total_chunks,
            } => write!(
                f,
                "任务 {} 的断点块索引 {} 超出有效范围（总块数 {}）",
                task_id, chunk_index, total_chunks
            ),
            Self::CheckpointCorrupted(msg) => write!(f, "断点续传清单校验失败：{}", msg),
            Self::SpecFingerprintMismatch {
                task_id,
                expected,
                actual,
            } => write!(
                f,
                "任务 {} 续传规格指纹不一致：期望 {:#018x}，实际 {:#018x}",
                task_id, expected, actual
            ),
            Self::CircuitBreakerOpen { reopen_at_ms } => write!(
                f,
                "渲染队列熔断器处于开启状态，预计在时间戳 {} 毫秒后进入半开探测",
                reopen_at_ms
            ),
            Self::InvalidPolicy(msg) => write!(f, "队列调度或重试策略配置无效：{}", msg),
        }
    }
}

impl std::error::Error for RenderQueueError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderPriority {
    Background,
    Normal,
    High,
    UrgentDelivery,
    CriticalMaster,
}

impl RenderPriority {
    pub fn level(self) -> u8 {
        match self {
            Self::Background => 0,
            Self::Normal => 1,
            Self::High => 2,
            Self::UrgentDelivery => 3,
            Self::CriticalMaster => 4,
        }
    }

    pub fn from_level(level: u8) -> Self {
        match level {
            0 => Self::Background,
            1 => Self::Normal,
            2 => Self::High,
            3 => Self::UrgentDelivery,
            _ => Self::CriticalMaster,
        }
    }

    pub fn boost_by(self, delta: u8) -> Self {
        Self::from_level(self.level().saturating_add(delta))
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Background => "后台低优",
            Self::Normal => "标准优先级",
            Self::High => "高优先级",
            Self::UrgentDelivery => "加急交付",
            Self::CriticalMaster => "母带关键",
        }
    }

    pub fn token_name(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Normal => "normal",
            Self::High => "high",
            Self::UrgentDelivery => "urgent",
            Self::CriticalMaster => "critical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemCategory {
    Master,
    SubmixBus,
    AudioTrack,
    InstrumentTrack,
    AuxReturn,
    ClickGuide,
}

impl StemCategory {
    pub fn token_name(self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::SubmixBus => "bus",
            Self::AudioTrack => "audio",
            Self::InstrumentTrack => "inst",
            Self::AuxReturn => "aux",
            Self::ClickGuide => "click",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Master => "主母线",
            Self::SubmixBus => "编组总线",
            Self::AudioTrack => "音频分轨",
            Self::InstrumentTrack => "虚拟乐器轨",
            Self::AuxReturn => "辅助效果返回",
            Self::ClickGuide => "节拍引导轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioContainerFormat {
    WavPcm16,
    WavPcm24,
    WavFloat32,
    Flac24,
    Aiff24,
    OggVorbis,
}

impl AudioContainerFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::WavPcm16 | Self::WavPcm24 | Self::WavFloat32 => "wav",
            Self::Flac24 => "flac",
            Self::Aiff24 => "aiff",
            Self::OggVorbis => "ogg",
        }
    }

    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::WavPcm16 => 2,
            Self::WavPcm24 | Self::Flac24 | Self::Aiff24 => 3,
            Self::WavFloat32 => 4,
            Self::OggVorbis => 1,
        }
    }

    pub fn bit_depth(self) -> u16 {
        match self {
            Self::WavPcm16 => 16,
            Self::WavPcm24 | Self::Flac24 | Self::Aiff24 => 24,
            Self::WavFloat32 => 32,
            Self::OggVorbis => 16,
        }
    }

    pub fn header_overhead_bytes(self) -> u64 {
        match self {
            Self::WavPcm16 | Self::WavPcm24 | Self::WavFloat32 => WAV_HEADER_OVERHEAD_BYTES,
            Self::Aiff24 => AIFF_HEADER_OVERHEAD_BYTES,
            Self::Flac24 => FLAC_HEADER_OVERHEAD_BYTES,
            Self::OggVorbis => OGG_HEADER_OVERHEAD_BYTES,
        }
    }

    pub fn size_ratio_permille(self) -> u64 {
        match self {
            Self::WavPcm16 | Self::WavPcm24 | Self::WavFloat32 | Self::Aiff24 => 1_000,
            Self::Flac24 => 850,
            Self::OggVorbis => 350,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn token_name(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Lcr => "lcr",
            Self::Quad => "quad",
            Self::Surround51 => "5p1",
            Self::Surround71 => "7p1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailPolicy {
    FixedTailMs(u32),
    SilenceThreshold {
        threshold_db_tenths: i16,
        hold_ms: u32,
        max_tail_ms: u32,
    },
}

impl TailPolicy {
    pub fn max_tail_ms(self) -> u32 {
        match self {
            Self::FixedTailMs(ms) => ms,
            Self::SilenceThreshold { max_tail_ms, .. } => max_tail_ms,
        }
    }

    pub fn validate(self) -> Result<(), RenderQueueError> {
        match self {
            Self::FixedTailMs(ms) => {
                if ms > 120_000 {
                    return Err(RenderQueueError::InvalidTaskSpec(
                        "固定尾音时长不得超过 120000 毫秒".to_string(),
                    ));
                }
                Ok(())
            }
            Self::SilenceThreshold {
                threshold_db_tenths,
                hold_ms,
                max_tail_ms,
            } => {
                if !(-1_440..=-120).contains(&threshold_db_tenths) {
                    return Err(RenderQueueError::InvalidTaskSpec(
                        "静音检测阈值必须位于 -144.0 dBFS 至 -12.0 dBFS 之间".to_string(),
                    ));
                }
                if hold_ms == 0 || hold_ms > 30_000 {
                    return Err(RenderQueueError::InvalidTaskSpec(
                        "静音保持窗口必须位于 1 至 30000 毫秒之间".to_string(),
                    ));
                }
                if max_tail_ms == 0 || max_tail_ms > 180_000 {
                    return Err(RenderQueueError::InvalidTaskSpec(
                        "最大尾音上限必须位于 1 至 180000 毫秒之间".to_string(),
                    ));
                }
                if hold_ms > max_tail_ms {
                    return Err(RenderQueueError::InvalidTaskSpec(
                        "静音保持窗口不得大于最大尾音上限".to_string(),
                    ));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TaskLifecycleState {
    Queued,
    Running,
    Preempted,
    PausedByDisk,
    RetryWait,
    Completed,
    FailedTerminal,
    Cancelled,
}

impl TaskLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Queued => "排队中",
            Self::Running => "渲染中",
            Self::Preempted => "已被抢占挂起",
            Self::PausedByDisk => "因磁盘空间暂停",
            Self::RetryWait => "等待退避重试",
            Self::Completed => "已完成",
            Self::FailedTerminal => "终态失败",
            Self::Cancelled => "已取消",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::FailedTerminal | Self::Cancelled
        )
    }

    pub fn is_schedulable(self) -> bool {
        matches!(self, Self::Queued | Self::Preempted)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTaskSpec {
    pub task_id: u64,
    pub project_name: String,
    pub stem_name: String,
    pub stem_index: u32,
    pub category: StemCategory,
    pub sample_rate_hz: u32,
    pub channels: ChannelLayout,
    pub format: AudioContainerFormat,
    pub start_frame: u64,
    pub end_frame: u64,
    pub chunk_frames: u64,
    pub priority: RenderPriority,
    pub allow_preempt: bool,
    pub tail_policy: TailPolicy,
    pub target_dir: String,
    pub naming_template: String,
    pub date_stamp: String,
    pub custom_tags: BTreeMap<String, String>,
    pub dependencies: BTreeSet<u64>,
    pub estimated_cpu_weight: u32,
}

impl RenderTaskSpec {
    pub fn total_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn max_tail_frames(&self) -> u64 {
        let tail_ms = u64::from(self.tail_policy.max_tail_ms());
        let sr = u64::from(self.sample_rate_hz);
        tail_ms.saturating_mul(sr).div_ceil(1_000)
    }

    pub fn total_chunks(&self) -> u32 {
        if self.chunk_frames == 0 {
            return 0;
        }
        let frames = self.total_frames();
        let count = frames.div_ceil(self.chunk_frames);
        if count > u64::from(u32::MAX) {
            u32::MAX
        } else {
            count as u32
        }
    }

    pub fn estimate_output_bytes(&self) -> u64 {
        let total_frames_with_tail = self.total_frames().saturating_add(self.max_tail_frames());
        let channels = u64::from(self.channels.channel_count());
        let raw_payload = total_frames_with_tail
            .saturating_mul(channels)
            .saturating_mul(self.format.bytes_per_sample());
        let scaled = raw_payload
            .saturating_mul(self.format.size_ratio_permille())
            .div_ceil(1_000);
        scaled
            .saturating_add(self.format.header_overhead_bytes())
            .saturating_add(SIDECAR_MANIFEST_OVERHEAD_BYTES)
    }

    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.task_id == 0 {
            return Err(RenderQueueError::InvalidTaskSpec(
                "任务编号必须大于 0".to_string(),
            ));
        }
        if self.project_name.trim().is_empty() {
            return Err(RenderQueueError::InvalidTaskSpec(
                "工程名称不能为空".to_string(),
            ));
        }
        if self.stem_name.trim().is_empty() {
            return Err(RenderQueueError::InvalidTaskSpec(
                "分轨名称不能为空".to_string(),
            ));
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(RenderQueueError::InvalidTaskSpec(format!(
                "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if self.end_frame <= self.start_frame {
            return Err(RenderQueueError::InvalidTaskSpec(
                "结束采样帧必须严格大于起始采样帧".to_string(),
            ));
        }
        if !(MIN_CHUNK_FRAMES..=MAX_CHUNK_FRAMES).contains(&self.chunk_frames) {
            return Err(RenderQueueError::InvalidTaskSpec(format!(
                "断点块长度 {} 帧超出允许范围（{}..={} 帧）",
                self.chunk_frames, MIN_CHUNK_FRAMES, MAX_CHUNK_FRAMES
            )));
        }
        if self.target_dir.trim().is_empty() {
            return Err(RenderQueueError::InvalidTaskSpec(
                "目标导出目录不能为空".to_string(),
            ));
        }
        if self.naming_template.trim().is_empty() {
            return Err(RenderQueueError::InvalidTaskSpec(
                "导出命名模板不能为空".to_string(),
            ));
        }
        if self.estimated_cpu_weight == 0 || self.estimated_cpu_weight > 1_000 {
            return Err(RenderQueueError::InvalidTaskSpec(
                "预估处理器负载权重必须位于 1 至 1000 之间".to_string(),
            ));
        }
        if self.dependencies.contains(&self.task_id) {
            return Err(RenderQueueError::DependencyCycle {
                task_id: self.task_id,
                cycle_path: vec![self.task_id, self.task_id],
            });
        }
        self.tail_policy.validate()?;
        let chunks = self.total_frames().div_ceil(self.chunk_frames);
        if chunks == 0 || chunks > u64::from(u32::MAX) {
            return Err(RenderQueueError::InvalidTaskSpec(
                "计算得到的断点分块总数超出可寻址上限".to_string(),
            ));
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u64(self.task_id);
        h.write_str(&self.project_name);
        h.write_str(&self.stem_name);
        h.write_u32(self.stem_index);
        h.write_str(self.category.token_name());
        h.write_u32(self.sample_rate_hz);
        h.write_u16(self.channels.channel_count());
        h.write_str(self.format.extension());
        h.write_u16(self.format.bit_depth());
        h.write_u64(self.start_frame);
        h.write_u64(self.end_frame);
        h.write_u64(self.chunk_frames);
        h.write_u32(self.tail_policy.max_tail_ms());
        h.write_str(&self.target_dir);
        h.write_str(&self.naming_template);
        h.finish()
    }
}

#[derive(Debug, Clone)]
pub struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    pub fn new() -> Self {
        Self {
            state: FNV1A_64_OFFSET_BASIS,
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state ^= u64::from(b);
            self.state = self.state.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    pub fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    pub fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    pub fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    pub fn finish(&self) -> u64 {
        self.state
    }
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingCollisionStrategy {
    AppendNumericSuffix,
    AppendTaskId,
    RejectOnCollision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingSanitizePolicy {
    pub max_filename_len: usize,
    pub replacement_char: char,
    pub lowercase_extension: bool,
    pub forbid_windows_reserved: bool,
    pub collapse_separators: bool,
    pub collision_strategy: NamingCollisionStrategy,
}

impl NamingSanitizePolicy {
    pub fn standard() -> Self {
        Self {
            max_filename_len: DEFAULT_MAX_FILENAME_LEN,
            replacement_char: '_',
            lowercase_extension: true,
            forbid_windows_reserved: true,
            collapse_separators: true,
            collision_strategy: NamingCollisionStrategy::AppendNumericSuffix,
        }
    }

    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.max_filename_len < 16 || self.max_filename_len > 255 {
            return Err(RenderQueueError::InvalidPolicy(
                "最大文件名长度限制必须位于 16 至 255 字符之间".to_string(),
            ));
        }
        if is_forbidden_filename_char(self.replacement_char) {
            return Err(RenderQueueError::InvalidPolicy(
                "文件名非法字符替换符本身属于系统禁止字符".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateSegment {
    Literal(String),
    Project,
    Stem,
    Index { width: usize },
    Category,
    SampleRate,
    BitDepth,
    Channels,
    Extension,
    Priority,
    Date,
    Tag(String),
}

fn parse_naming_template(template: &str) -> Result<Vec<TemplateSegment>, RenderQueueError> {
    if template.trim().is_empty() {
        return Err(RenderQueueError::InvalidNamingTemplate(
            "模板内容为空".to_string(),
        ));
    }
    let mut segments = Vec::new();
    let mut literal = String::new();
    let chars: Vec<char> = template.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '{' => {
                if !literal.is_empty() {
                    segments.push(TemplateSegment::Literal(core::mem::take(&mut literal)));
                }
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != '}' {
                    if chars[i] == '{' {
                        return Err(RenderQueueError::InvalidNamingTemplate(
                            "检测到未闭合的嵌套左花括号".to_string(),
                        ));
                    }
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(RenderQueueError::InvalidNamingTemplate(
                        "占位符缺少闭合右花括号".to_string(),
                    ));
                }
                let token: String = chars[start..i].iter().collect();
                let seg = match token.as_str() {
                    "project" => TemplateSegment::Project,
                    "stem" => TemplateSegment::Stem,
                    "index" => TemplateSegment::Index { width: 1 },
                    "index:02" => TemplateSegment::Index { width: 2 },
                    "index:03" => TemplateSegment::Index { width: 3 },
                    "index:04" => TemplateSegment::Index { width: 4 },
                    "category" => TemplateSegment::Category,
                    "sr" => TemplateSegment::SampleRate,
                    "bit" => TemplateSegment::BitDepth,
                    "ch" => TemplateSegment::Channels,
                    "ext" => TemplateSegment::Extension,
                    "priority" => TemplateSegment::Priority,
                    "date" => TemplateSegment::Date,
                    other => {
                        if let Some(tag_key) = other.strip_prefix("tag:") {
                            if tag_key.trim().is_empty() {
                                return Err(RenderQueueError::InvalidNamingTemplate(
                                    "自定义标签占位符缺少键名".to_string(),
                                ));
                            }
                            TemplateSegment::Tag(tag_key.to_string())
                        } else {
                            return Err(RenderQueueError::InvalidNamingTemplate(format!(
                                "不支持的命名占位符「{{{}}}」",
                                other
                            )));
                        }
                    }
                };
                segments.push(seg);
                i += 1;
            }
            '}' => {
                return Err(RenderQueueError::InvalidNamingTemplate(
                    "检测到孤立的右花括号".to_string(),
                ));
            }
            c => {
                literal.push(c);
                i += 1;
            }
        }
    }
    if !literal.is_empty() {
        segments.push(TemplateSegment::Literal(literal));
    }
    Ok(segments)
}

fn is_forbidden_filename_char(c: char) -> bool {
    c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
}

fn is_windows_reserved_name(stem: &str) -> bool {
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

fn sanitize_component(raw: &str, policy: &NamingSanitizePolicy) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_rep = false;
    for ch in raw.chars() {
        let mapped = if is_forbidden_filename_char(ch) {
            policy.replacement_char
        } else {
            ch
        };
        if policy.collapse_separators && mapped == policy.replacement_char {
            if !prev_rep {
                out.push(mapped);
                prev_rep = true;
            }
        } else {
            out.push(mapped);
            prev_rep = false;
        }
    }
    let trimmed = out.trim_matches(|c: char| c == ' ' || c == '.').to_string();
    if trimmed.is_empty() {
        "stem".to_string()
    } else {
        trimmed
    }
}

fn normalize_dir_path(dir: &str) -> String {
    let replaced = dir.replace('\\', "/");
    let mut trimmed = replaced.trim_end_matches('/').to_string();
    if trimmed.is_empty() && replaced.starts_with('/') {
        trimmed.push('/');
    }
    trimmed
}

fn join_dir_and_file(dir: &str, file: &str) -> String {
    let norm = normalize_dir_path(dir);
    if norm == "/" {
        format!("/{}", file)
    } else {
        format!("{}/{}", norm, file)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingRegistry {
    policy: NamingSanitizePolicy,
    occupied_lowercase_paths: BTreeMap<String, u64>,
    task_to_path: BTreeMap<u64, String>,
}

impl NamingRegistry {
    pub fn new(policy: NamingSanitizePolicy) -> Result<Self, RenderQueueError> {
        policy.validate()?;
        Ok(Self {
            policy,
            occupied_lowercase_paths: BTreeMap::new(),
            task_to_path: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &NamingSanitizePolicy {
        &self.policy
    }

    pub fn render_base_filename(&self, spec: &RenderTaskSpec) -> Result<String, RenderQueueError> {
        let segments = parse_naming_template(&spec.naming_template)?;
        let mut has_ext_token = false;
        let mut raw = String::new();
        for seg in segments {
            match seg {
                TemplateSegment::Literal(s) => raw.push_str(&s),
                TemplateSegment::Project => {
                    raw.push_str(&sanitize_component(&spec.project_name, &self.policy));
                }
                TemplateSegment::Stem => {
                    raw.push_str(&sanitize_component(&spec.stem_name, &self.policy));
                }
                TemplateSegment::Index { width } => {
                    raw.push_str(&format!("{:0width$}", spec.stem_index, width = width));
                }
                TemplateSegment::Category => raw.push_str(spec.category.token_name()),
                TemplateSegment::SampleRate => {
                    raw.push_str(&format!("{}Hz", spec.sample_rate_hz));
                }
                TemplateSegment::BitDepth => {
                    raw.push_str(&format!("{}bit", spec.format.bit_depth()));
                }
                TemplateSegment::Channels => raw.push_str(spec.channels.token_name()),
                TemplateSegment::Extension => {
                    has_ext_token = true;
                    raw.push_str(spec.format.extension());
                }
                TemplateSegment::Priority => raw.push_str(spec.priority.token_name()),
                TemplateSegment::Date => {
                    let date_str = if spec.date_stamp.trim().is_empty() {
                        "nodate"
                    } else {
                        spec.date_stamp.as_str()
                    };
                    raw.push_str(&sanitize_component(date_str, &self.policy));
                }
                TemplateSegment::Tag(key) => {
                    let val = match spec.custom_tags.get(&key) {
                        Some(v) if !v.trim().is_empty() => v.as_str(),
                        _ => "none",
                    };
                    raw.push_str(&sanitize_component(val, &self.policy));
                }
            }
        }
        let ext_raw = spec.format.extension();
        let ext = if self.policy.lowercase_extension {
            ext_raw.to_ascii_lowercase()
        } else {
            ext_raw.to_string()
        };
        let sanitized_full = sanitize_component(&raw, &self.policy);
        let (mut stem_part, final_ext) = if has_ext_token {
            match sanitized_full.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() && !e.is_empty() => (
                    s.to_string(),
                    if self.policy.lowercase_extension {
                        e.to_ascii_lowercase()
                    } else {
                        e.to_string()
                    },
                ),
                _ => (sanitized_full, ext),
            }
        } else {
            (sanitized_full, ext)
        };
        if self.policy.forbid_windows_reserved && is_windows_reserved_name(&stem_part) {
            stem_part = format!("{}{}", self.policy.replacement_char, stem_part);
        }
        let suffix_reserve = final_ext.len().saturating_add(1);
        let max_stem = self.policy.max_filename_len.saturating_sub(suffix_reserve);
        if stem_part.chars().count() > max_stem {
            stem_part = stem_part.chars().take(max_stem).collect();
        }
        Ok(format!("{}.{}", stem_part, final_ext))
    }

    pub fn reserve_unique_path(
        &mut self,
        spec: &RenderTaskSpec,
    ) -> Result<String, RenderQueueError> {
        if let Some(existing) = self.task_to_path.get(&spec.task_id) {
            return Ok(existing.clone());
        }
        let base_filename = self.render_base_filename(spec)?;
        let candidate = join_dir_and_file(&spec.target_dir, &base_filename);
        let lower = candidate.to_ascii_lowercase();
        if let Some(&owner_id) = self.occupied_lowercase_paths.get(&lower) {
            if owner_id == spec.task_id {
                return Ok(candidate);
            }
            let (stem_part, ext_part) = match base_filename.rsplit_once('.') {
                Some((s, e)) => (s.to_string(), e.to_string()),
                None => (base_filename.clone(), spec.format.extension().to_string()),
            };
            match self.policy.collision_strategy {
                NamingCollisionStrategy::RejectOnCollision => {
                    return Err(RenderQueueError::NamingCollision {
                        path: candidate,
                        existing_task_id: owner_id,
                    });
                }
                NamingCollisionStrategy::AppendTaskId => {
                    let suffix = format!("_t{}", spec.task_id);
                    let resolved_file = self.fit_suffixed_filename(&stem_part, &suffix, &ext_part);
                    let resolved = join_dir_and_file(&spec.target_dir, &resolved_file);
                    let resolved_lower = resolved.to_ascii_lowercase();
                    if let Some(&clash_id) = self.occupied_lowercase_paths.get(&resolved_lower) {
                        return Err(RenderQueueError::NamingCollision {
                            path: resolved,
                            existing_task_id: clash_id,
                        });
                    }
                    self.occupied_lowercase_paths
                        .insert(resolved_lower, spec.task_id);
                    self.task_to_path.insert(spec.task_id, resolved.clone());
                    Ok(resolved)
                }
                NamingCollisionStrategy::AppendNumericSuffix => {
                    let mut seq: u32 = 2;
                    loop {
                        let suffix = format!("_{:02}", seq);
                        let resolved_file =
                            self.fit_suffixed_filename(&stem_part, &suffix, &ext_part);
                        let resolved = join_dir_and_file(&spec.target_dir, &resolved_file);
                        let resolved_lower = resolved.to_ascii_lowercase();
                        if !self.occupied_lowercase_paths.contains_key(&resolved_lower) {
                            self.occupied_lowercase_paths
                                .insert(resolved_lower, spec.task_id);
                            self.task_to_path.insert(spec.task_id, resolved.clone());
                            return Ok(resolved);
                        }
                        seq = seq.saturating_add(1);
                        if seq > 9_999 {
                            return Err(RenderQueueError::NamingCollision {
                                path: resolved,
                                existing_task_id: owner_id,
                            });
                        }
                    }
                }
            }
        } else {
            self.occupied_lowercase_paths.insert(lower, spec.task_id);
            self.task_to_path.insert(spec.task_id, candidate.clone());
            Ok(candidate)
        }
    }

    pub fn release_task_path(&mut self, task_id: u64) -> Option<String> {
        if let Some(path) = self.task_to_path.remove(&task_id) {
            self.occupied_lowercase_paths
                .remove(&path.to_ascii_lowercase());
            Some(path)
        } else {
            None
        }
    }

    pub fn path_for_task(&self, task_id: u64) -> Option<&str> {
        self.task_to_path.get(&task_id).map(|s| s.as_str())
    }

    pub fn occupied_count(&self) -> usize {
        self.occupied_lowercase_paths.len()
    }

    fn fit_suffixed_filename(&self, stem: &str, suffix: &str, ext: &str) -> String {
        let extra = suffix.chars().count() + ext.chars().count() + 1;
        let max_stem = self.policy.max_filename_len.saturating_sub(extra);
        let clipped: String = stem.chars().take(max_stem).collect();
        format!("{}{}.{}", clipped, suffix, ext)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkStatus {
    Pending,
    InProgress,
    Committed,
    Corrupted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkDescriptor {
    pub chunk_index: u32,
    pub start_frame: u64,
    pub frame_count: u64,
    pub expected_bytes: u64,
    pub actual_bytes: u64,
    pub checksum_fnv64: u64,
    pub status: ChunkStatus,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderCheckpointManifest {
    pub schema_version: u32,
    pub task_id: u64,
    pub spec_fingerprint: u64,
    pub resolved_output_path: String,
    pub total_frames: u64,
    pub chunk_frames: u64,
    pub total_chunks: u32,
    pub chunks: BTreeMap<u32, ChunkDescriptor>,
    pub manifest_checksum: u64,
    pub saved_at_ms: u64,
}

impl RenderCheckpointManifest {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(self.schema_version);
        h.write_u64(self.task_id);
        h.write_u64(self.spec_fingerprint);
        h.write_str(&self.resolved_output_path);
        h.write_u64(self.total_frames);
        h.write_u64(self.chunk_frames);
        h.write_u32(self.total_chunks);
        h.write_u64(self.saved_at_ms);
        for (&idx, chunk) in &self.chunks {
            h.write_u32(idx);
            h.write_u64(chunk.start_frame);
            h.write_u64(chunk.frame_count);
            h.write_u64(chunk.expected_bytes);
            h.write_u64(chunk.actual_bytes);
            h.write_u64(chunk.checksum_fnv64);
            let status_code: u8 = match chunk.status {
                ChunkStatus::Pending => 0,
                ChunkStatus::InProgress => 1,
                ChunkStatus::Committed => 2,
                ChunkStatus::Corrupted => 3,
            };
            h.write_u8(status_code);
            h.write_u64(chunk.updated_at_ms);
        }
        h.finish()
    }

    pub fn seal(&mut self) {
        self.manifest_checksum = self.compute_checksum();
    }

    pub fn verify_integrity(&self) -> Result<(), RenderQueueError> {
        if self.schema_version != CHECKPOINT_SCHEMA_VERSION {
            return Err(RenderQueueError::CheckpointCorrupted(format!(
                "不支持的断点清单版本号 {}",
                self.schema_version
            )));
        }
        if self.chunks.len() != self.total_chunks as usize {
            return Err(RenderQueueError::CheckpointCorrupted(format!(
                "断点分块记录数量 {} 与声明总块数 {} 不符",
                self.chunks.len(),
                self.total_chunks
            )));
        }
        let expected = self.compute_checksum();
        if expected != self.manifest_checksum {
            return Err(RenderQueueError::CheckpointCorrupted(format!(
                "清单校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                expected, self.manifest_checksum
            )));
        }
        Ok(())
    }

    pub fn committed_chunk_count(&self) -> u32 {
        self.chunks
            .values()
            .filter(|c| c.status == ChunkStatus::Committed)
            .count() as u32
    }

    pub fn progress_permille(&self) -> u16 {
        if self.total_chunks == 0 {
            return 1_000;
        }
        let committed = u64::from(self.committed_chunk_count());
        let total = u64::from(self.total_chunks);
        ((committed.saturating_mul(1_000)) / total) as u16
    }

    pub fn next_pending_chunk(&self) -> Option<u32> {
        self.chunks
            .values()
            .find(|c| c.status != ChunkStatus::Committed)
            .map(|c| c.chunk_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskChunkObservation {
    pub chunk_index: u32,
    pub exists: bool,
    pub actual_bytes: u64,
    pub actual_checksum_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeAuditReport {
    pub task_id: u64,
    pub manifest_valid: bool,
    pub spec_matched: bool,
    pub reusable_chunks: BTreeSet<u32>,
    pub corrupted_chunks: BTreeSet<u32>,
    pub missing_chunks: BTreeSet<u32>,
    pub pending_chunks: BTreeSet<u32>,
    pub next_resume_chunk: Option<u32>,
    pub resume_progress_permille: u16,
    pub reusable_bytes: u64,
}

pub fn build_initial_manifest(
    spec: &RenderTaskSpec,
    resolved_output_path: &str,
    now_ms: u64,
) -> RenderCheckpointManifest {
    let total_frames = spec.total_frames();
    let total_chunks = spec.total_chunks();
    let bytes_per_frame =
        u64::from(spec.channels.channel_count()).saturating_mul(spec.format.bytes_per_sample());
    let mut chunks = BTreeMap::new();
    for idx in 0..total_chunks {
        let offset = u64::from(idx).saturating_mul(spec.chunk_frames);
        let remaining = total_frames.saturating_sub(offset);
        let frame_count = if remaining < spec.chunk_frames {
            remaining
        } else {
            spec.chunk_frames
        };
        let raw_bytes = frame_count.saturating_mul(bytes_per_frame);
        let expected_bytes = raw_bytes
            .saturating_mul(spec.format.size_ratio_permille())
            .div_ceil(1_000);
        chunks.insert(
            idx,
            ChunkDescriptor {
                chunk_index: idx,
                start_frame: spec.start_frame.saturating_add(offset),
                frame_count,
                expected_bytes,
                actual_bytes: 0,
                checksum_fnv64: 0,
                status: ChunkStatus::Pending,
                updated_at_ms: now_ms,
            },
        );
    }
    let mut manifest = RenderCheckpointManifest {
        schema_version: CHECKPOINT_SCHEMA_VERSION,
        task_id: spec.task_id,
        spec_fingerprint: spec.fingerprint(),
        resolved_output_path: resolved_output_path.to_string(),
        total_frames,
        chunk_frames: spec.chunk_frames,
        total_chunks,
        chunks,
        manifest_checksum: 0,
        saved_at_ms: now_ms,
    };
    manifest.seal();
    manifest
}

pub fn audit_manifest_for_resume(
    spec: &RenderTaskSpec,
    manifest: &RenderCheckpointManifest,
    observations: &BTreeMap<u32, DiskChunkObservation>,
) -> Result<ResumeAuditReport, RenderQueueError> {
    manifest.verify_integrity()?;
    let expected_fp = spec.fingerprint();
    if manifest.spec_fingerprint != expected_fp {
        return Err(RenderQueueError::SpecFingerprintMismatch {
            task_id: spec.task_id,
            expected: expected_fp,
            actual: manifest.spec_fingerprint,
        });
    }
    let mut reusable_chunks = BTreeSet::new();
    let mut corrupted_chunks = BTreeSet::new();
    let mut missing_chunks = BTreeSet::new();
    let mut pending_chunks = BTreeSet::new();
    let mut reusable_bytes = 0u64;

    for (&idx, desc) in &manifest.chunks {
        match desc.status {
            ChunkStatus::Committed => match observations.get(&idx) {
                Some(obs)
                    if obs.exists
                        && obs.actual_bytes == desc.actual_bytes
                        && obs.actual_checksum_fnv64 == desc.checksum_fnv64
                        && desc.checksum_fnv64 != 0 =>
                {
                    reusable_chunks.insert(idx);
                    reusable_bytes = reusable_bytes.saturating_add(obs.actual_bytes);
                }
                Some(obs) if !obs.exists => {
                    missing_chunks.insert(idx);
                }
                Some(_) => {
                    corrupted_chunks.insert(idx);
                }
                None => {
                    missing_chunks.insert(idx);
                }
            },
            ChunkStatus::Corrupted => {
                corrupted_chunks.insert(idx);
            }
            ChunkStatus::Pending | ChunkStatus::InProgress => {
                pending_chunks.insert(idx);
            }
        }
    }

    let next_resume_chunk = (0..manifest.total_chunks).find(|idx| !reusable_chunks.contains(idx));
    let resume_progress_permille = if manifest.total_chunks == 0 {
        1_000
    } else {
        ((reusable_chunks.len() as u64).saturating_mul(1_000) / u64::from(manifest.total_chunks))
            as u16
    };

    Ok(ResumeAuditReport {
        task_id: spec.task_id,
        manifest_valid: true,
        spec_matched: true,
        reusable_chunks,
        corrupted_chunks,
        missing_chunks,
        pending_chunks,
        next_resume_chunk,
        resume_progress_permille,
        reusable_bytes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskVolumeState {
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub reserved_by_queue_bytes: u64,
    pub min_free_headroom_bytes: u64,
    pub warning_free_bytes: u64,
    pub write_bandwidth_bytes_per_sec: u64,
    pub is_read_only: bool,
}

impl DiskVolumeState {
    pub fn usable_bytes(&self) -> u64 {
        self.available_bytes
            .saturating_sub(self.reserved_by_queue_bytes)
            .saturating_sub(self.min_free_headroom_bytes)
    }

    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.mount_point.trim().is_empty() {
            return Err(RenderQueueError::InvalidPolicy(
                "磁盘卷挂载点路径不能为空".to_string(),
            ));
        }
        if self.available_bytes > self.total_bytes {
            return Err(RenderQueueError::InvalidPolicy(format!(
                "磁盘卷「{}」可用空间不得超过总容量",
                self.mount_point
            )));
        }
        if self.warning_free_bytes < self.min_free_headroom_bytes {
            return Err(RenderQueueError::InvalidPolicy(format!(
                "磁盘卷「{}」预警水位不得低于硬性安全保留余量",
                self.mount_point
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskReservation {
    pub task_id: u64,
    pub mount_point: String,
    pub reserved_bytes: u64,
    pub committed_bytes: u64,
}

impl DiskReservation {
    pub fn remaining_reserved_bytes(&self) -> u64 {
        self.reserved_bytes.saturating_sub(self.committed_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskPreflightVerdict {
    Approved {
        mount_point: String,
        required_bytes: u64,
        remaining_after_reserve: u64,
    },
    ApprovedWithWarning {
        mount_point: String,
        required_bytes: u64,
        remaining_after_reserve: u64,
        warning_message: String,
    },
    RejectedInsufficientSpace {
        mount_point: String,
        required_bytes: u64,
        usable_bytes: u64,
        deficit_bytes: u64,
    },
    RejectedReadOnly {
        mount_point: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct DiskQuotaGuard {
    volumes: BTreeMap<String, DiskVolumeState>,
    reservations: BTreeMap<u64, DiskReservation>,
}

impl DiskQuotaGuard {
    pub fn new() -> Self {
        Self {
            volumes: BTreeMap::new(),
            reservations: BTreeMap::new(),
        }
    }

    pub fn register_volume(&mut self, mut state: DiskVolumeState) -> Result<(), RenderQueueError> {
        state.mount_point = normalize_dir_path(&state.mount_point);
        state.validate()?;
        self.volumes.insert(state.mount_point.clone(), state);
        Ok(())
    }

    pub fn update_volume_available_bytes(
        &mut self,
        mount_point: &str,
        available_bytes: u64,
    ) -> Result<(), RenderQueueError> {
        let norm = normalize_dir_path(mount_point);
        let vol = match self.volumes.get_mut(&norm) {
            Some(v) => v,
            None => return Err(RenderQueueError::VolumeNotFound(norm)),
        };
        if available_bytes > vol.total_bytes {
            return Err(RenderQueueError::InvalidPolicy(format!(
                "磁盘卷「{}」更新后的可用空间超过总容量",
                norm
            )));
        }
        vol.available_bytes = available_bytes;
        Ok(())
    }

    pub fn resolve_mount_point(&self, target_path: &str) -> Result<String, RenderQueueError> {
        let norm = normalize_dir_path(target_path);
        let mut best: Option<&String> = None;
        for mount in self.volumes.keys() {
            let matched = if mount == "/" {
                norm.starts_with('/')
            } else {
                norm == *mount
                    || match norm.strip_prefix(mount.as_str()) {
                        Some(rest) => rest.starts_with('/'),
                        None => false,
                    }
            };
            if matched {
                match best {
                    None => best = Some(mount),
                    Some(prev) if mount.len() > prev.len() => best = Some(mount),
                    _ => {}
                }
            }
        }
        match best {
            Some(m) => Ok(m.clone()),
            None => Err(RenderQueueError::VolumeNotFound(norm)),
        }
    }

    pub fn preflight(
        &self,
        target_path: &str,
        required_bytes: u64,
    ) -> Result<DiskPreflightVerdict, RenderQueueError> {
        let mount = self.resolve_mount_point(target_path)?;
        let vol = match self.volumes.get(&mount) {
            Some(v) => v,
            None => return Err(RenderQueueError::VolumeNotFound(mount)),
        };
        if vol.is_read_only {
            return Ok(DiskPreflightVerdict::RejectedReadOnly { mount_point: mount });
        }
        let usable = vol.usable_bytes();
        if required_bytes > usable {
            return Ok(DiskPreflightVerdict::RejectedInsufficientSpace {
                mount_point: mount,
                required_bytes,
                usable_bytes: usable,
                deficit_bytes: required_bytes.saturating_sub(usable),
            });
        }
        let remaining_free_after = vol
            .available_bytes
            .saturating_sub(vol.reserved_by_queue_bytes)
            .saturating_sub(required_bytes);
        if remaining_free_after < vol.warning_free_bytes {
            Ok(DiskPreflightVerdict::ApprovedWithWarning {
                mount_point: mount.clone(),
                required_bytes,
                remaining_after_reserve: remaining_free_after,
                warning_message: format!(
                    "磁盘卷「{}」预留后剩余空间 {} 字节低于预警水位 {} 字节",
                    mount, remaining_free_after, vol.warning_free_bytes
                ),
            })
        } else {
            Ok(DiskPreflightVerdict::Approved {
                mount_point: mount,
                required_bytes,
                remaining_after_reserve: remaining_free_after,
            })
        }
    }

    pub fn reserve_for_task(
        &mut self,
        task_id: u64,
        target_path: &str,
        required_bytes: u64,
    ) -> Result<DiskPreflightVerdict, RenderQueueError> {
        if let Some(existing) = self.reservations.get(&task_id) {
            return Ok(DiskPreflightVerdict::Approved {
                mount_point: existing.mount_point.clone(),
                required_bytes: existing.remaining_reserved_bytes(),
                remaining_after_reserve: self.volumes.get(&existing.mount_point).map_or(0, |v| {
                    v.available_bytes.saturating_sub(v.reserved_by_queue_bytes)
                }),
            });
        }
        let verdict = self.preflight(target_path, required_bytes)?;
        match &verdict {
            DiskPreflightVerdict::Approved { mount_point, .. }
            | DiskPreflightVerdict::ApprovedWithWarning { mount_point, .. } => {
                if let Some(vol) = self.volumes.get_mut(mount_point) {
                    vol.reserved_by_queue_bytes =
                        vol.reserved_by_queue_bytes.saturating_add(required_bytes);
                }
                self.reservations.insert(
                    task_id,
                    DiskReservation {
                        task_id,
                        mount_point: mount_point.clone(),
                        reserved_bytes: required_bytes,
                        committed_bytes: 0,
                    },
                );
                Ok(verdict)
            }
            DiskPreflightVerdict::RejectedInsufficientSpace {
                mount_point,
                required_bytes,
                usable_bytes,
                ..
            } => Err(RenderQueueError::InsufficientDiskSpace {
                mount_point: mount_point.clone(),
                required_bytes: *required_bytes,
                usable_bytes: *usable_bytes,
            }),
            DiskPreflightVerdict::RejectedReadOnly { mount_point } => {
                Err(RenderQueueError::VolumeReadOnly(mount_point.clone()))
            }
        }
    }

    pub fn record_written_bytes(&mut self, task_id: u64, newly_written: u64) {
        if let Some(res) = self.reservations.get_mut(&task_id) {
            let before_remaining = res.remaining_reserved_bytes();
            res.committed_bytes = res.committed_bytes.saturating_add(newly_written);
            let after_remaining = res.remaining_reserved_bytes();
            let released = before_remaining.saturating_sub(after_remaining);
            if let Some(vol) = self.volumes.get_mut(&res.mount_point) {
                vol.reserved_by_queue_bytes = vol.reserved_by_queue_bytes.saturating_sub(released);
                vol.available_bytes = vol.available_bytes.saturating_sub(newly_written);
            }
        }
    }

    pub fn release_reservation(&mut self, task_id: u64) -> Option<DiskReservation> {
        if let Some(res) = self.reservations.remove(&task_id) {
            let remaining = res.remaining_reserved_bytes();
            if let Some(vol) = self.volumes.get_mut(&res.mount_point) {
                vol.reserved_by_queue_bytes = vol.reserved_by_queue_bytes.saturating_sub(remaining);
            }
            Some(res)
        } else {
            None
        }
    }

    pub fn volume(&self, mount_point: &str) -> Option<&DiskVolumeState> {
        let norm = normalize_dir_path(mount_point);
        self.volumes.get(&norm)
    }

    pub fn total_reserved_bytes(&self) -> u64 {
        self.volumes
            .values()
            .fold(0u64, |acc, v| acc.saturating_add(v.reserved_by_queue_bytes))
    }

    pub fn volumes_under_pressure(&self) -> Vec<String> {
        self.volumes
            .values()
            .filter(|v| {
                v.is_read_only
                    || v.available_bytes.saturating_sub(v.reserved_by_queue_bytes)
                        < v.min_free_headroom_bytes
            })
            .map(|v| v.mount_point.clone())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFailureKind {
    TransientIo,
    DiskFull,
    PluginTimeout,
    WorkerCrashed,
    ChecksumMismatch,
    InvalidAudioGraph,
    PermissionDenied,
    CancelledByUser,
}

impl RenderFailureKind {
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::TransientIo | Self::PluginTimeout | Self::WorkerCrashed | Self::ChecksumMismatch
        )
    }

    pub fn counts_toward_circuit_breaker(self) -> bool {
        matches!(
            self,
            Self::TransientIo | Self::PluginTimeout | Self::WorkerCrashed | Self::DiskFull
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransientIo => "瞬时磁盘读写异常",
            Self::DiskFull => "磁盘空间耗尽",
            Self::PluginTimeout => "音频插件离线渲染超时",
            Self::WorkerCrashed => "渲染工作槽位异常退出",
            Self::ChecksumMismatch => "断点分块校验和不一致",
            Self::InvalidAudioGraph => "音频路由图拓扑非法",
            Self::PermissionDenied => "目标目录写入权限不足",
            Self::CancelledByUser => "用户主动取消",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub backoff_multiplier_num: u32,
    pub backoff_multiplier_den: u32,
    pub jitter_span_ms: u64,
    pub circuit_breaker_threshold: u32,
    pub circuit_breaker_cooldown_ms: u64,
}

impl RetryPolicy {
    pub fn standard() -> Self {
        Self {
            max_attempts: 4,
            base_backoff_ms: 1_000,
            max_backoff_ms: 60_000,
            backoff_multiplier_num: 2,
            backoff_multiplier_den: 1,
            jitter_span_ms: 250,
            circuit_breaker_threshold: 5,
            circuit_breaker_cooldown_ms: 30_000,
        }
    }

    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.max_attempts == 0 || self.max_attempts > 32 {
            return Err(RenderQueueError::InvalidPolicy(
                "最大重试次数必须位于 1 至 32 之间".to_string(),
            ));
        }
        if self.base_backoff_ms == 0 || self.base_backoff_ms > self.max_backoff_ms {
            return Err(RenderQueueError::InvalidPolicy(
                "基础退避时长必须大于 0 且不得超过最大退避时长".to_string(),
            ));
        }
        if self.backoff_multiplier_den == 0
            || self.backoff_multiplier_num < self.backoff_multiplier_den
        {
            return Err(RenderQueueError::InvalidPolicy(
                "退避倍率必须大于等于 1 且分母非零".to_string(),
            ));
        }
        if self.circuit_breaker_threshold == 0 {
            return Err(RenderQueueError::InvalidPolicy(
                "熔断器连续失败阈值必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn compute_backoff_ms(&self, task_id: u64, attempt: u32) -> u64 {
        let mut delay = self.base_backoff_ms;
        let steps = attempt.saturating_sub(1);
        for _ in 0..steps {
            let scaled = delay.saturating_mul(u64::from(self.backoff_multiplier_num))
                / u64::from(self.backoff_multiplier_den);
            delay = if scaled > self.max_backoff_ms {
                self.max_backoff_ms
            } else {
                scaled
            };
        }
        let jitter = if self.jitter_span_ms == 0 {
            0
        } else {
            let mut h = Fnv1a64::new();
            h.write_u64(task_id);
            h.write_u32(attempt);
            h.finish() % (self.jitter_span_ms.saturating_add(1))
        };
        let with_jitter = delay.saturating_add(jitter);
        if with_jitter > self.max_backoff_ms {
            self.max_backoff_ms
        } else {
            with_jitter
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitBreakerState {
    Closed,
    Open { reopen_at_ms: u64 },
    HalfOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailureDecision {
    ScheduledRetry {
        task_id: u64,
        attempt: u32,
        retry_at_ms: u64,
        backoff_ms: u64,
        reset_chunk: Option<u32>,
    },
    PausedByDisk {
        task_id: u64,
        reason: String,
    },
    TerminalFailure {
        task_id: u64,
        reason: String,
        cascaded_dependents: Vec<u64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptionPolicy {
    pub max_concurrent_workers: usize,
    pub max_total_cpu_weight: u32,
    pub min_priority_gap: u8,
    pub protect_near_completion_permille: u16,
    pub max_preempts_per_task: u32,
    pub aging_interval_ticks: u64,
    pub aging_boost_max_levels: u8,
}

impl PreemptionPolicy {
    pub fn standard() -> Self {
        Self {
            max_concurrent_workers: 4,
            max_total_cpu_weight: 1_000,
            min_priority_gap: 1,
            protect_near_completion_permille: 900,
            max_preempts_per_task: 3,
            aging_interval_ticks: 10,
            aging_boost_max_levels: 2,
        }
    }

    pub fn validate(&self) -> Result<(), RenderQueueError> {
        if self.max_concurrent_workers == 0 || self.max_concurrent_workers > 64 {
            return Err(RenderQueueError::InvalidPolicy(
                "最大并发渲染槽位数必须位于 1 至 64 之间".to_string(),
            ));
        }
        if self.max_total_cpu_weight == 0 {
            return Err(RenderQueueError::InvalidPolicy(
                "全局处理器负载权重上限必须大于 0".to_string(),
            ));
        }
        if self.protect_near_completion_permille > 1_000 {
            return Err(RenderQueueError::InvalidPolicy(
                "临近完成防抢占保护阈值不得超过 1000‰".to_string(),
            ));
        }
        if self.aging_interval_ticks == 0 {
            return Err(RenderQueueError::InvalidPolicy(
                "防饥饿老化步进周期必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTaskRecord {
    pub spec: RenderTaskSpec,
    pub state: TaskLifecycleState,
    pub effective_priority: RenderPriority,
    pub age_ticks: u64,
    pub preempt_count: u32,
    pub attempt_count: u32,
    pub next_retry_at_ms: Option<u64>,
    pub assigned_worker: Option<u32>,
    pub resolved_output_path: String,
    pub expected_total_bytes: u64,
    pub written_bytes: u64,
    pub manifest: RenderCheckpointManifest,
    pub last_error: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

impl RenderTaskRecord {
    pub fn progress_permille(&self) -> u16 {
        self.manifest.progress_permille()
    }

    pub fn remaining_bytes_estimate(&self) -> u64 {
        self.expected_total_bytes.saturating_sub(self.written_bytes)
    }

    pub fn recompute_effective_priority(&mut self, policy: &PreemptionPolicy) {
        let boost_steps = self.age_ticks / policy.aging_interval_ticks;
        let capped = if boost_steps > u64::from(policy.aging_boost_max_levels) {
            policy.aging_boost_max_levels
        } else {
            boost_steps as u8
        };
        self.effective_priority = self.spec.priority.boost_by(capped);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScheduleDecision {
    Dispatched {
        task_id: u64,
        worker_slot: u32,
        effective_priority: RenderPriority,
        next_chunk_index: u32,
        disk_warning: Option<String>,
    },
    PreemptedAndDispatched {
        victim_task_id: u64,
        incoming_task_id: u64,
        worker_slot: u32,
        victim_saved_progress_permille: u16,
        incoming_next_chunk_index: u32,
        disk_warning: Option<String>,
    },
    NoRunnableTask {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueAuditSnapshot {
    pub captured_at_ms: u64,
    pub total_tasks: usize,
    pub queued_count: usize,
    pub running_count: usize,
    pub preempted_count: usize,
    pub paused_by_disk_count: usize,
    pub retry_wait_count: usize,
    pub completed_count: usize,
    pub failed_terminal_count: usize,
    pub cancelled_count: usize,
    pub active_cpu_weight: u32,
    pub max_cpu_weight: u32,
    pub active_workers: usize,
    pub max_workers: usize,
    pub total_reserved_disk_bytes: u64,
    pub total_written_bytes: u64,
    pub circuit_state: CircuitBreakerState,
    pub consecutive_infra_failures: u32,
    pub overall_progress_permille: u16,
    pub state_digest_fnv64: u64,
}

#[derive(Debug, Clone)]
pub struct BackgroundStemRenderQueueEngine {
    preemption_policy: PreemptionPolicy,
    retry_policy: RetryPolicy,
    naming_registry: NamingRegistry,
    disk_guard: DiskQuotaGuard,
    tasks: BTreeMap<u64, RenderTaskRecord>,
    worker_slots: BTreeMap<u32, u64>,
    circuit_state: CircuitBreakerState,
    consecutive_infra_failures: u32,
    audit_events: Vec<String>,
}

impl BackgroundStemRenderQueueEngine {
    pub fn new(
        preemption_policy: PreemptionPolicy,
        retry_policy: RetryPolicy,
        naming_policy: NamingSanitizePolicy,
    ) -> Result<Self, RenderQueueError> {
        preemption_policy.validate()?;
        retry_policy.validate()?;
        let naming_registry = NamingRegistry::new(naming_policy)?;
        Ok(Self {
            preemption_policy,
            retry_policy,
            naming_registry,
            disk_guard: DiskQuotaGuard::new(),
            tasks: BTreeMap::new(),
            worker_slots: BTreeMap::new(),
            circuit_state: CircuitBreakerState::Closed,
            consecutive_infra_failures: 0,
            audit_events: Vec::new(),
        })
    }

    pub fn register_disk_volume(&mut self, state: DiskVolumeState) -> Result<(), RenderQueueError> {
        self.disk_guard.register_volume(state)
    }

    pub fn update_disk_available_bytes(
        &mut self,
        mount_point: &str,
        available_bytes: u64,
    ) -> Result<(), RenderQueueError> {
        self.disk_guard
            .update_volume_available_bytes(mount_point, available_bytes)
    }

    pub fn disk_guard(&self) -> &DiskQuotaGuard {
        &self.disk_guard
    }

    pub fn naming_registry(&self) -> &NamingRegistry {
        &self.naming_registry
    }

    pub fn task(&self, task_id: u64) -> Option<&RenderTaskRecord> {
        self.tasks.get(&task_id)
    }

    pub fn circuit_state(&self) -> CircuitBreakerState {
        self.circuit_state
    }

    pub fn audit_events(&self) -> &[String] {
        &self.audit_events
    }

    pub fn enqueue_task(
        &mut self,
        spec: RenderTaskSpec,
        now_ms: u64,
    ) -> Result<String, RenderQueueError> {
        spec.validate()?;
        if self.tasks.contains_key(&spec.task_id) {
            return Err(RenderQueueError::DuplicateTaskId(spec.task_id));
        }
        for &dep_id in &spec.dependencies {
            if !self.tasks.contains_key(&dep_id) {
                return Err(RenderQueueError::DependencyMissing {
                    task_id: spec.task_id,
                    dependency_id: dep_id,
                });
            }
        }
        self.detect_dependency_cycle(spec.task_id, &spec.dependencies)?;
        let resolved_output_path = self.naming_registry.reserve_unique_path(&spec)?;
        let expected_total_bytes = spec.estimate_output_bytes();
        let manifest = build_initial_manifest(&spec, &resolved_output_path, now_ms);
        let task_id = spec.task_id;
        let base_priority = spec.priority;
        let record = RenderTaskRecord {
            spec,
            state: TaskLifecycleState::Queued,
            effective_priority: base_priority,
            age_ticks: 0,
            preempt_count: 0,
            attempt_count: 0,
            next_retry_at_ms: None,
            assigned_worker: None,
            resolved_output_path: resolved_output_path.clone(),
            expected_total_bytes,
            written_bytes: 0,
            manifest,
            last_error: None,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        };
        self.tasks.insert(task_id, record);
        self.audit_events.push(format!(
            "入队任务 {}（优先级：{}，输出：{}）",
            task_id,
            base_priority.label_zh(),
            resolved_output_path
        ));
        Ok(resolved_output_path)
    }

    fn detect_dependency_cycle(
        &self,
        new_task_id: u64,
        new_deps: &BTreeSet<u64>,
    ) -> Result<(), RenderQueueError> {
        let mut stack: Vec<(u64, Vec<u64>)> = Vec::new();
        for &dep in new_deps {
            stack.push((dep, vec![new_task_id, dep]));
        }
        let mut visited = BTreeSet::new();
        while let Some((curr, path)) = stack.pop() {
            if curr == new_task_id {
                return Err(RenderQueueError::DependencyCycle {
                    task_id: new_task_id,
                    cycle_path: path,
                });
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(rec) = self.tasks.get(&curr) {
                for &next_dep in &rec.spec.dependencies {
                    let mut next_path = path.clone();
                    next_path.push(next_dep);
                    stack.push((next_dep, next_path));
                }
            }
        }
        Ok(())
    }

    pub fn advance_aging_ticks(&mut self, ticks: u64) {
        if ticks == 0 {
            return;
        }
        let policy = self.preemption_policy.clone();
        for rec in self.tasks.values_mut() {
            if rec.state.is_schedulable() {
                rec.age_ticks = rec.age_ticks.saturating_add(ticks);
                rec.recompute_effective_priority(&policy);
            }
        }
    }

    pub fn wake_due_retries(&mut self, now_ms: u64) -> Vec<u64> {
        let mut woken = Vec::new();
        for rec in self.tasks.values_mut() {
            if rec.state == TaskLifecycleState::RetryWait {
                if let Some(retry_at) = rec.next_retry_at_ms {
                    if now_ms >= retry_at {
                        rec.state = TaskLifecycleState::Queued;
                        rec.next_retry_at_ms = None;
                        rec.updated_at_ms = now_ms;
                        woken.push(rec.spec.task_id);
                    }
                }
            }
        }
        woken
    }

    pub fn wake_paused_disk_tasks(&mut self, now_ms: u64) -> Vec<u64> {
        let mut woken = Vec::new();
        let paused_ids: Vec<u64> = self
            .tasks
            .values()
            .filter(|r| r.state == TaskLifecycleState::PausedByDisk)
            .map(|r| r.spec.task_id)
            .collect();
        for tid in paused_ids {
            let check = match self.tasks.get(&tid) {
                Some(r) => (r.resolved_output_path.clone(), r.remaining_bytes_estimate()),
                None => continue,
            };
            if let Ok(
                DiskPreflightVerdict::Approved { .. }
                | DiskPreflightVerdict::ApprovedWithWarning { .. },
            ) = self.disk_guard.preflight(&check.0, check.1)
            {
                if let Some(rec) = self.tasks.get_mut(&tid) {
                    rec.state = TaskLifecycleState::Queued;
                    rec.updated_at_ms = now_ms;
                    woken.push(tid);
                }
            }
        }
        woken
    }

    pub fn pause_tasks_under_disk_pressure(&mut self, now_ms: u64) -> Vec<u64> {
        let pressured_mounts: BTreeSet<String> = self
            .disk_guard
            .volumes_under_pressure()
            .into_iter()
            .collect();
        if pressured_mounts.is_empty() {
            return Vec::new();
        }
        let mut running_candidates: Vec<(RenderPriority, u64)> = self
            .tasks
            .values()
            .filter(|r| r.state == TaskLifecycleState::Running)
            .filter_map(|r| {
                let mount = self
                    .disk_guard
                    .resolve_mount_point(&r.resolved_output_path)
                    .ok()?;
                if pressured_mounts.contains(&mount) {
                    Some((r.effective_priority, r.spec.task_id))
                } else {
                    None
                }
            })
            .collect();
        running_candidates.sort();
        let mut paused = Vec::new();
        for (_, tid) in running_candidates {
            if let Some(rec) = self.tasks.get_mut(&tid) {
                if let Some(slot) = rec.assigned_worker.take() {
                    self.worker_slots.remove(&slot);
                }
                rec.state = TaskLifecycleState::PausedByDisk;
                rec.updated_at_ms = now_ms;
                rec.last_error =
                    Some("检测到目标磁盘卷可用空间低于安全余量，任务已保护性暂停".to_string());
                rec.manifest.saved_at_ms = now_ms;
                rec.manifest.seal();
                self.disk_guard.release_reservation(tid);
                paused.push(tid);
                self.audit_events
                    .push(format!("磁盘压力保护性暂停任务 {}", tid));
            }
            if self.disk_guard.volumes_under_pressure().is_empty() {
                break;
            }
        }
        paused
    }

    pub fn schedule_next(&mut self, now_ms: u64) -> Result<ScheduleDecision, RenderQueueError> {
        self.wake_due_retries(now_ms);
        match self.circuit_state {
            CircuitBreakerState::Open { reopen_at_ms } => {
                if now_ms < reopen_at_ms {
                    return Err(RenderQueueError::CircuitBreakerOpen { reopen_at_ms });
                }
                self.circuit_state = CircuitBreakerState::HalfOpen;
                self.audit_events.push(format!(
                    "熔断器冷却到期（{} ms），切换至半开探测状态",
                    now_ms
                ));
            }
            CircuitBreakerState::Closed | CircuitBreakerState::HalfOpen => {}
        }

        if self.circuit_state == CircuitBreakerState::HalfOpen && !self.worker_slots.is_empty() {
            return Ok(ScheduleDecision::NoRunnableTask {
                reason: "熔断器处于半开探测期，仅允许单任务探针运行".to_string(),
            });
        }

        let candidates = self.collect_runnable_candidates();
        if candidates.is_empty() {
            return Ok(ScheduleDecision::NoRunnableTask {
                reason: "当前没有满足依赖条件的可调度分轨任务".to_string(),
            });
        }

        let mut last_defer_reason = "所有候选任务均因资源或磁盘配额暂缓".to_string();

        for incoming_id in candidates {
            let (incoming_prio, incoming_weight, incoming_path, incoming_remaining, next_chunk) =
                match self.tasks.get(&incoming_id) {
                    Some(r) => (
                        r.effective_priority,
                        r.spec.estimated_cpu_weight,
                        r.resolved_output_path.clone(),
                        r.remaining_bytes_estimate(),
                        match r.manifest.next_pending_chunk() {
                            Some(idx) => idx,
                            None => 0,
                        },
                    ),
                    None => continue,
                };

            let active_weight = self.active_cpu_weight();
            let free_slot = self.find_free_worker_slot();

            if let Some(slot) = free_slot {
                if active_weight.saturating_add(incoming_weight)
                    <= self.preemption_policy.max_total_cpu_weight
                {
                    match self.disk_guard.reserve_for_task(
                        incoming_id,
                        &incoming_path,
                        incoming_remaining,
                    ) {
                        Ok(verdict) => {
                            let disk_warning = match verdict {
                                DiskPreflightVerdict::ApprovedWithWarning {
                                    warning_message,
                                    ..
                                } => Some(warning_message),
                                _ => None,
                            };
                            self.assign_task_to_slot(incoming_id, slot, next_chunk, now_ms);
                            return Ok(ScheduleDecision::Dispatched {
                                task_id: incoming_id,
                                worker_slot: slot,
                                effective_priority: incoming_prio,
                                next_chunk_index: next_chunk,
                                disk_warning,
                            });
                        }
                        Err(RenderQueueError::InsufficientDiskSpace {
                            mount_point,
                            required_bytes,
                            usable_bytes,
                        }) => {
                            if let Some(rec) = self.tasks.get_mut(&incoming_id) {
                                rec.state = TaskLifecycleState::PausedByDisk;
                                rec.updated_at_ms = now_ms;
                                rec.last_error = Some(format!(
                                    "磁盘卷「{}」可用空间不足（需 {} 字节，可用 {} 字节）",
                                    mount_point, required_bytes, usable_bytes
                                ));
                            }
                            last_defer_reason = format!(
                                "任务 {} 因磁盘卷「{}」空间不足已转入磁盘暂停状态",
                                incoming_id, mount_point
                            );
                            continue;
                        }
                        Err(err) => return Err(err),
                    }
                }
            }

            if let Some((victim_id, victim_slot)) =
                self.find_preemption_victim(incoming_prio, incoming_weight)
            {
                let victim_remaining = self
                    .tasks
                    .get(&victim_id)
                    .map_or(0, |r| r.remaining_bytes_estimate());
                let victim_mount = self.tasks.get(&victim_id).and_then(|r| {
                    self.disk_guard
                        .resolve_mount_point(&r.resolved_output_path)
                        .ok()
                });
                let incoming_mount = self.disk_guard.resolve_mount_point(&incoming_path)?;
                let same_mount = victim_mount.as_deref() == Some(incoming_mount.as_str());
                let effective_need = if same_mount {
                    incoming_remaining.saturating_sub(victim_remaining)
                } else {
                    incoming_remaining
                };
                let preflight = self.disk_guard.preflight(&incoming_path, effective_need)?;
                match preflight {
                    DiskPreflightVerdict::RejectedInsufficientSpace {
                        mount_point,
                        required_bytes,
                        usable_bytes,
                        ..
                    } => {
                        if let Some(rec) = self.tasks.get_mut(&incoming_id) {
                            rec.state = TaskLifecycleState::PausedByDisk;
                            rec.updated_at_ms = now_ms;
                            rec.last_error = Some(format!(
                                "即使抢占释放后，磁盘卷「{}」仍不足（需 {} 字节，可用 {} 字节）",
                                mount_point, required_bytes, usable_bytes
                            ));
                        }
                        last_defer_reason = format!(
                            "任务 {} 磁盘预检未通过，已暂停等待磁盘空间释放",
                            incoming_id
                        );
                        continue;
                    }
                    DiskPreflightVerdict::RejectedReadOnly { mount_point } => {
                        return Err(RenderQueueError::VolumeReadOnly(mount_point));
                    }
                    DiskPreflightVerdict::Approved { .. }
                    | DiskPreflightVerdict::ApprovedWithWarning { .. } => {}
                }

                let victim_progress = self.preempt_running_task(victim_id, now_ms);
                let reserve_verdict = self.disk_guard.reserve_for_task(
                    incoming_id,
                    &incoming_path,
                    incoming_remaining,
                )?;
                let disk_warning = match reserve_verdict {
                    DiskPreflightVerdict::ApprovedWithWarning {
                        warning_message, ..
                    } => Some(warning_message),
                    _ => None,
                };
                self.assign_task_to_slot(incoming_id, victim_slot, next_chunk, now_ms);
                self.audit_events.push(format!(
                    "任务 {}（{}）抢占任务 {}（槽位 {}，已保存进度 {}‰）",
                    incoming_id,
                    incoming_prio.label_zh(),
                    victim_id,
                    victim_slot,
                    victim_progress
                ));
                return Ok(ScheduleDecision::PreemptedAndDispatched {
                    victim_task_id: victim_id,
                    incoming_task_id: incoming_id,
                    worker_slot: victim_slot,
                    victim_saved_progress_permille: victim_progress,
                    incoming_next_chunk_index: next_chunk,
                    disk_warning,
                });
            } else {
                last_defer_reason = format!(
                    "渲染槽位或处理器权重已满，且无可满足抢占条件的运行中任务（候选任务 {}）",
                    incoming_id
                );
            }
        }

        Ok(ScheduleDecision::NoRunnableTask {
            reason: last_defer_reason,
        })
    }

    fn collect_runnable_candidates(&self) -> Vec<u64> {
        let mut ready: Vec<(RenderPriority, u64, u64)> = Vec::new();
        for rec in self.tasks.values() {
            if !rec.state.is_schedulable() {
                continue;
            }
            let deps_done = rec.spec.dependencies.iter().all(|dep_id| {
                self.tasks
                    .get(dep_id)
                    .map_or(false, |d| d.state == TaskLifecycleState::Completed)
            });
            if deps_done {
                ready.push((rec.effective_priority, rec.age_ticks, rec.spec.task_id));
            }
        }
        ready.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
        });
        ready.into_iter().map(|(_, _, id)| id).collect()
    }

    fn active_cpu_weight(&self) -> u32 {
        self.worker_slots.values().fold(0u32, |acc, &tid| {
            let w = self
                .tasks
                .get(&tid)
                .map_or(0, |r| r.spec.estimated_cpu_weight);
            acc.saturating_add(w)
        })
    }

    fn find_free_worker_slot(&self) -> Option<u32> {
        for slot in 0..(self.preemption_policy.max_concurrent_workers as u32) {
            if !self.worker_slots.contains_key(&slot) {
                return Some(slot);
            }
        }
        None
    }

    fn find_preemption_victim(
        &self,
        incoming_priority: RenderPriority,
        incoming_weight: u32,
    ) -> Option<(u64, u32)> {
        let active_weight = self.active_cpu_weight();
        let mut best: Option<(RenderPriority, u16, u64, u32)> = None;
        for (&slot, &tid) in &self.worker_slots {
            let rec = match self.tasks.get(&tid) {
                Some(r) => r,
                None => continue,
            };
            if !rec.spec.allow_preempt {
                continue;
            }
            if rec.preempt_count >= self.preemption_policy.max_preempts_per_task {
                continue;
            }
            let gap = incoming_priority
                .level()
                .saturating_sub(rec.effective_priority.level());
            if incoming_priority.level() <= rec.effective_priority.level()
                || gap < self.preemption_policy.min_priority_gap
            {
                continue;
            }
            let progress = rec.progress_permille();
            if progress >= self.preemption_policy.protect_near_completion_permille {
                continue;
            }
            let weight_after = active_weight
                .saturating_sub(rec.spec.estimated_cpu_weight)
                .saturating_add(incoming_weight);
            if weight_after > self.preemption_policy.max_total_cpu_weight {
                continue;
            }
            let candidate = (rec.effective_priority, progress, tid, slot);
            match best {
                None => best = Some(candidate),
                Some(prev) => {
                    let ord = candidate
                        .0
                        .cmp(&prev.0)
                        .then_with(|| candidate.1.cmp(&prev.1))
                        .then_with(|| prev.2.cmp(&candidate.2));
                    if ord == Ordering::Less {
                        best = Some(candidate);
                    }
                }
            }
        }
        best.map(|(_, _, tid, slot)| (tid, slot))
    }

    fn preempt_running_task(&mut self, victim_id: u64, now_ms: u64) -> u16 {
        let mut saved_progress = 0u16;
        if let Some(rec) = self.tasks.get_mut(&victim_id) {
            if let Some(slot) = rec.assigned_worker.take() {
                self.worker_slots.remove(&slot);
            }
            for chunk in rec.manifest.chunks.values_mut() {
                if chunk.status == ChunkStatus::InProgress {
                    chunk.status = ChunkStatus::Pending;
                    chunk.updated_at_ms = now_ms;
                }
            }
            rec.state = TaskLifecycleState::Preempted;
            rec.preempt_count = rec.preempt_count.saturating_add(1);
            rec.updated_at_ms = now_ms;
            rec.manifest.saved_at_ms = now_ms;
            rec.manifest.seal();
            saved_progress = rec.progress_permille();
        }
        self.disk_guard.release_reservation(victim_id);
        saved_progress
    }

    fn assign_task_to_slot(&mut self, task_id: u64, slot: u32, next_chunk: u32, now_ms: u64) {
        self.worker_slots.insert(slot, task_id);
        if let Some(rec) = self.tasks.get_mut(&task_id) {
            rec.state = TaskLifecycleState::Running;
            rec.assigned_worker = Some(slot);
            rec.attempt_count = rec.attempt_count.saturating_add(1);
            rec.updated_at_ms = now_ms;
            if let Some(chunk) = rec.manifest.chunks.get_mut(&next_chunk) {
                if chunk.status == ChunkStatus::Pending {
                    chunk.status = ChunkStatus::InProgress;
                    chunk.updated_at_ms = now_ms;
                }
            }
            rec.manifest.saved_at_ms = now_ms;
            rec.manifest.seal();
        }
    }

    pub fn commit_chunk(
        &mut self,
        task_id: u64,
        chunk_index: u32,
        actual_bytes: u64,
        checksum_fnv64: u64,
        now_ms: u64,
    ) -> Result<bool, RenderQueueError> {
        let rec = match self.tasks.get_mut(&task_id) {
            Some(r) => r,
            None => return Err(RenderQueueError::TaskNotFound(task_id)),
        };
        if rec.state != TaskLifecycleState::Running {
            return Err(RenderQueueError::InvalidStateTransition {
                task_id,
                from: rec.state,
                to: TaskLifecycleState::Running,
            });
        }
        if chunk_index >= rec.manifest.total_chunks {
            return Err(RenderQueueError::InvalidChunkIndex {
                task_id,
                chunk_index,
                total_chunks: rec.manifest.total_chunks,
            });
        }
        if checksum_fnv64 == 0 {
            return Err(RenderQueueError::CheckpointCorrupted(
                "已提交断点块的校验和不得为零".to_string(),
            ));
        }
        let mut newly_written = 0u64;
        if let Some(chunk) = rec.manifest.chunks.get_mut(&chunk_index) {
            if chunk.status != ChunkStatus::Committed {
                newly_written = actual_bytes;
                chunk.actual_bytes = actual_bytes;
                chunk.checksum_fnv64 = checksum_fnv64;
                chunk.status = ChunkStatus::Committed;
                chunk.updated_at_ms = now_ms;
                rec.written_bytes = rec.written_bytes.saturating_add(actual_bytes);
            }
        }
        let next_chunk = rec.manifest.next_pending_chunk();
        let completed = next_chunk.is_none();
        if let Some(next_idx) = next_chunk {
            if let Some(next_desc) = rec.manifest.chunks.get_mut(&next_idx) {
                if next_desc.status == ChunkStatus::Pending {
                    next_desc.status = ChunkStatus::InProgress;
                    next_desc.updated_at_ms = now_ms;
                }
            }
        }
        rec.manifest.saved_at_ms = now_ms;
        rec.manifest.seal();
        rec.updated_at_ms = now_ms;

        if newly_written > 0 {
            self.disk_guard.record_written_bytes(task_id, newly_written);
        }

        if completed {
            let slot_opt = self.tasks.get_mut(&task_id).and_then(|r| {
                r.state = TaskLifecycleState::Completed;
                r.assigned_worker.take()
            });
            if let Some(slot) = slot_opt {
                self.worker_slots.remove(&slot);
            }
            self.disk_guard.release_reservation(task_id);
            self.consecutive_infra_failures = 0;
            if self.circuit_state == CircuitBreakerState::HalfOpen {
                self.circuit_state = CircuitBreakerState::Closed;
                self.audit_events
                    .push("半开探测任务渲染成功，熔断器已恢复关闭状态".to_string());
            }
            self.audit_events
                .push(format!("分轨任务 {} 全部断点块渲染完成", task_id));
        }

        Ok(completed)
    }

    pub fn report_task_failure(
        &mut self,
        task_id: u64,
        kind: RenderFailureKind,
        detail: &str,
        failed_chunk: Option<u32>,
        now_ms: u64,
    ) -> Result<FailureDecision, RenderQueueError> {
        let (attempt_count, current_state) = match self.tasks.get(&task_id) {
            Some(r) => (r.attempt_count, r.state),
            None => return Err(RenderQueueError::TaskNotFound(task_id)),
        };
        if current_state.is_terminal() {
            return Err(RenderQueueError::InvalidStateTransition {
                task_id,
                from: current_state,
                to: TaskLifecycleState::FailedTerminal,
            });
        }

        if let Some(rec) = self.tasks.get_mut(&task_id) {
            if let Some(slot) = rec.assigned_worker.take() {
                self.worker_slots.remove(&slot);
            }
            if let Some(cidx) = failed_chunk {
                if let Some(chunk) = rec.manifest.chunks.get_mut(&cidx) {
                    chunk.status = if kind == RenderFailureKind::ChecksumMismatch {
                        ChunkStatus::Corrupted
                    } else {
                        ChunkStatus::Pending
                    };
                    chunk.updated_at_ms = now_ms;
                }
            } else {
                for chunk in rec.manifest.chunks.values_mut() {
                    if chunk.status == ChunkStatus::InProgress {
                        chunk.status = ChunkStatus::Pending;
                        chunk.updated_at_ms = now_ms;
                    }
                }
            }
            rec.manifest.saved_at_ms = now_ms;
            rec.manifest.seal();
            rec.updated_at_ms = now_ms;
        }
        self.disk_guard.release_reservation(task_id);

        if kind.counts_toward_circuit_breaker() {
            self.consecutive_infra_failures = self.consecutive_infra_failures.saturating_add(1);
            if self.circuit_state == CircuitBreakerState::HalfOpen
                || self.consecutive_infra_failures >= self.retry_policy.circuit_breaker_threshold
            {
                let reopen_at_ms =
                    now_ms.saturating_add(self.retry_policy.circuit_breaker_cooldown_ms);
                self.circuit_state = CircuitBreakerState::Open { reopen_at_ms };
                self.audit_events.push(format!(
                    "连续基础设施故障达到 {} 次，熔断器开启至 {} ms",
                    self.consecutive_infra_failures, reopen_at_ms
                ));
            }
        }

        if kind == RenderFailureKind::DiskFull {
            let reason = format!("{}：{}", kind.label_zh(), detail);
            if let Some(rec) = self.tasks.get_mut(&task_id) {
                rec.state = TaskLifecycleState::PausedByDisk;
                rec.last_error = Some(reason.clone());
            }
            return Ok(FailureDecision::PausedByDisk { task_id, reason });
        }

        if kind.is_retryable() && attempt_count < self.retry_policy.max_attempts {
            let backoff_ms = self.retry_policy.compute_backoff_ms(task_id, attempt_count);
            let retry_at_ms = now_ms.saturating_add(backoff_ms);
            if let Some(rec) = self.tasks.get_mut(&task_id) {
                rec.state = TaskLifecycleState::RetryWait;
                rec.next_retry_at_ms = Some(retry_at_ms);
                rec.last_error = Some(format!(
                    "{}（第 {} 次尝试失败，{} ms 后重试）：{}",
                    kind.label_zh(),
                    attempt_count,
                    backoff_ms,
                    detail
                ));
            }
            self.audit_events.push(format!(
                "任务 {} 触发退避重试：延迟 {} ms（目标时间 {} ms）",
                task_id, backoff_ms, retry_at_ms
            ));
            return Ok(FailureDecision::ScheduledRetry {
                task_id,
                attempt: attempt_count,
                retry_at_ms,
                backoff_ms,
                reset_chunk: failed_chunk,
            });
        }

        let reason = format!("{}（已达终态）：{}", kind.label_zh(), detail);
        if let Some(rec) = self.tasks.get_mut(&task_id) {
            rec.state = TaskLifecycleState::FailedTerminal;
            rec.next_retry_at_ms = None;
            rec.last_error = Some(reason.clone());
        }
        let cascaded_dependents = self.cascade_fail_dependents(task_id, now_ms);
        Ok(FailureDecision::TerminalFailure {
            task_id,
            reason,
            cascaded_dependents,
        })
    }

    fn cascade_fail_dependents(&mut self, failed_root_id: u64, now_ms: u64) -> Vec<u64> {
        let mut queue = vec![failed_root_id];
        let mut cascaded = Vec::new();
        while let Some(curr) = queue.pop() {
            let direct_deps: Vec<u64> = self
                .tasks
                .values()
                .filter(|r| !r.state.is_terminal() && r.spec.dependencies.contains(&curr))
                .map(|r| r.spec.task_id)
                .collect();
            for dep_tid in direct_deps {
                if let Some(rec) = self.tasks.get_mut(&dep_tid) {
                    if let Some(slot) = rec.assigned_worker.take() {
                        self.worker_slots.remove(&slot);
                    }
                    rec.state = TaskLifecycleState::FailedTerminal;
                    rec.updated_at_ms = now_ms;
                    rec.last_error = Some(format!(
                        "前置依赖任务 {} 进入终态失败，已级联中止当前任务",
                        curr
                    ));
                }
                self.disk_guard.release_reservation(dep_tid);
                cascaded.push(dep_tid);
                queue.push(dep_tid);
            }
        }
        cascaded.sort();
        cascaded.dedup();
        cascaded
    }

    pub fn cancel_task(&mut self, task_id: u64, now_ms: u64) -> Result<Vec<u64>, RenderQueueError> {
        let state = match self.tasks.get(&task_id) {
            Some(r) => r.state,
            None => return Err(RenderQueueError::TaskNotFound(task_id)),
        };
        if state == TaskLifecycleState::Completed {
            return Err(RenderQueueError::InvalidStateTransition {
                task_id,
                from: state,
                to: TaskLifecycleState::Cancelled,
            });
        }
        if let Some(rec) = self.tasks.get_mut(&task_id) {
            if let Some(slot) = rec.assigned_worker.take() {
                self.worker_slots.remove(&slot);
            }
            rec.state = TaskLifecycleState::Cancelled;
            rec.updated_at_ms = now_ms;
            rec.last_error = Some("任务已被用户取消".to_string());
        }
        self.disk_guard.release_reservation(task_id);
        self.naming_registry.release_task_path(task_id);
        let cascaded = self.cascade_fail_dependents(task_id, now_ms);
        Ok(cascaded)
    }

    pub fn export_checkpoint_manifest(
        &self,
        task_id: u64,
    ) -> Result<RenderCheckpointManifest, RenderQueueError> {
        match self.tasks.get(&task_id) {
            Some(r) => Ok(r.manifest.clone()),
            None => Err(RenderQueueError::TaskNotFound(task_id)),
        }
    }

    pub fn apply_checkpoint_resume(
        &mut self,
        task_id: u64,
        manifest: &RenderCheckpointManifest,
        observations: &BTreeMap<u32, DiskChunkObservation>,
        now_ms: u64,
    ) -> Result<ResumeAuditReport, RenderQueueError> {
        let spec = match self.tasks.get(&task_id) {
            Some(r) => r.spec.clone(),
            None => return Err(RenderQueueError::TaskNotFound(task_id)),
        };
        let report = audit_manifest_for_resume(&spec, manifest, observations)?;
        if let Some(rec) = self.tasks.get_mut(&task_id) {
            if let Some(slot) = rec.assigned_worker.take() {
                self.worker_slots.remove(&slot);
            }
            let mut restored = manifest.clone();
            for (&idx, chunk) in restored.chunks.iter_mut() {
                if report.reusable_chunks.contains(&idx) {
                    chunk.status = ChunkStatus::Committed;
                } else {
                    chunk.status = ChunkStatus::Pending;
                    chunk.actual_bytes = 0;
                    chunk.checksum_fnv64 = 0;
                    chunk.updated_at_ms = now_ms;
                }
            }
            restored.saved_at_ms = now_ms;
            restored.seal();
            rec.manifest = restored;
            rec.written_bytes = report.reusable_bytes;
            rec.updated_at_ms = now_ms;
            rec.next_retry_at_ms = None;
            rec.state = if report.next_resume_chunk.is_none() {
                TaskLifecycleState::Completed
            } else {
                TaskLifecycleState::Queued
            };
        }
        self.disk_guard.release_reservation(task_id);
        self.audit_events.push(format!(
            "任务 {} 完成断点续传审计：复用 {} 块，重置损坏 {} 块、缺失 {} 块",
            task_id,
            report.reusable_chunks.len(),
            report.corrupted_chunks.len(),
            report.missing_chunks.len()
        ));
        Ok(report)
    }

    pub fn audit_snapshot(&self, captured_at_ms: u64) -> QueueAuditSnapshot {
        let mut queued_count = 0usize;
        let mut running_count = 0usize;
        let mut preempted_count = 0usize;
        let mut paused_by_disk_count = 0usize;
        let mut retry_wait_count = 0usize;
        let mut completed_count = 0usize;
        let mut failed_terminal_count = 0usize;
        let mut cancelled_count = 0usize;
        let mut total_written_bytes = 0u64;
        let mut total_chunks_sum = 0u64;
        let mut committed_chunks_sum = 0u64;

        let mut h = Fnv1a64::new();
        h.write_u64(captured_at_ms);

        for (&tid, rec) in &self.tasks {
            match rec.state {
                TaskLifecycleState::Queued => queued_count += 1,
                TaskLifecycleState::Running => running_count += 1,
                TaskLifecycleState::Preempted => preempted_count += 1,
                TaskLifecycleState::PausedByDisk => paused_by_disk_count += 1,
                TaskLifecycleState::RetryWait => retry_wait_count += 1,
                TaskLifecycleState::Completed => completed_count += 1,
                TaskLifecycleState::FailedTerminal => failed_terminal_count += 1,
                TaskLifecycleState::Cancelled => cancelled_count += 1,
            }
            total_written_bytes = total_written_bytes.saturating_add(rec.written_bytes);
            total_chunks_sum =
                total_chunks_sum.saturating_add(u64::from(rec.manifest.total_chunks));
            committed_chunks_sum = committed_chunks_sum
                .saturating_add(u64::from(rec.manifest.committed_chunk_count()));
            h.write_u64(tid);
            h.write_u8(rec.effective_priority.level());
            h.write_u64(rec.written_bytes);
            h.write_u64(rec.manifest.manifest_checksum);
        }

        let overall_progress_permille = if total_chunks_sum == 0 {
            0
        } else {
            (committed_chunks_sum.saturating_mul(1_000) / total_chunks_sum) as u16
        };

        QueueAuditSnapshot {
            captured_at_ms,
            total_tasks: self.tasks.len(),
            queued_count,
            running_count,
            preempted_count,
            paused_by_disk_count,
            retry_wait_count,
            completed_count,
            failed_terminal_count,
            cancelled_count,
            active_cpu_weight: self.active_cpu_weight(),
            max_cpu_weight: self.preemption_policy.max_total_cpu_weight,
            active_workers: self.worker_slots.len(),
            max_workers: self.preemption_policy.max_concurrent_workers,
            total_reserved_disk_bytes: self.disk_guard.total_reserved_bytes(),
            total_written_bytes,
            circuit_state: self.circuit_state,
            consecutive_infra_failures: self.consecutive_infra_failures,
            overall_progress_permille,
            state_digest_fnv64: h.finish(),
        }
    }
}

#[cfg(test)]
mod tests;
