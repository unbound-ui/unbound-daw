use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const GZIP_MAGIC_0: u8 = 0x1F;
const GZIP_MAGIC_1: u8 = 0x8B;
const GZIP_METHOD_DEFLATE: u8 = 0x08;
const GZIP_MIN_MEMBER_BYTES: usize = 18;
const GZIP_FLAG_FHCRC: u8 = 0x02;
const GZIP_FLAG_FEXTRA: u8 = 0x04;
const GZIP_FLAG_FNAME: u8 = 0x08;
const GZIP_FLAG_FCOMMENT: u8 = 0x10;
const GZIP_FLAG_RESERVED_MASK: u8 = 0xE0;
const ABLETON_MIN_TEMPO_BPM: f64 = 20.0;
const ABLETON_MAX_TEMPO_BPM: f64 = 999.0;
const ABLETON_MAX_COLOR_INDEX: u8 = 69;
const ABLETON_MAX_TIME_SIG_NUMERATOR: u8 = 99;
const ABLETON_MIN_MAJOR_VERSION: u16 = 4;
const ABLETON_MAX_MAJOR_VERSION: u16 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GzipEnvelopeLimits {
    pub max_compressed_bytes: usize,
    pub max_uncompressed_bytes: u32,
    pub max_expansion_ratio: u32,
}

impl GzipEnvelopeLimits {
    pub fn standard() -> Self {
        Self {
            max_compressed_bytes: 64 * 1024 * 1024,
            max_uncompressed_bytes: 512 * 1024 * 1024,
            max_expansion_ratio: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GzipEnvelopeInfo {
    pub flags: u8,
    pub mtime: u32,
    pub extra_flags: u8,
    pub os_code: u8,
    pub header_bytes: usize,
    pub compressed_payload_bytes: usize,
    pub original_filename: Option<String>,
    pub comment: Option<String>,
    pub header_crc16: Option<u16>,
    pub trailer_crc32: u32,
    pub trailer_isize: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlsXmlLimits {
    pub max_tracks: usize,
    pub max_return_tracks: usize,
    pub max_group_depth: usize,
    pub max_devices_per_chain: usize,
    pub max_total_devices: usize,
    pub max_rack_depth: usize,
    pub max_branches_per_rack: usize,
    pub max_scenes: usize,
}

impl AlsXmlLimits {
    pub fn standard() -> Self {
        Self {
            max_tracks: 1024,
            max_return_tracks: 12,
            max_group_depth: 8,
            max_devices_per_chain: 128,
            max_total_devices: 8192,
            max_rack_depth: 8,
            max_branches_per_rack: 128,
            max_scenes: 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsSchemaHeader {
    pub major_version: u16,
    pub minor_version: String,
    pub schema_change_count: u32,
    pub creator: String,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlsTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsTrackKind {
    AudioTrack,
    MidiTrack,
    ReturnTrack,
    GroupTrack,
    MasterTrack,
}

impl AlsTrackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::MidiTrack => "MIDI 轨道",
            Self::ReturnTrack => "返回轨道",
            Self::GroupTrack => "编组轨道",
            Self::MasterTrack => "主输出轨道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsDeviceKind {
    MidiEffect,
    Instrument,
    AudioEffect,
    MidiEffectRack,
    InstrumentRack,
    AudioEffectRack,
    DrumRack,
    MaxForLive,
    PluginVst2,
    PluginVst3,
    PluginAu,
}

impl AlsDeviceKind {
    pub fn is_rack(self) -> bool {
        matches!(
            self,
            Self::MidiEffectRack | Self::InstrumentRack | Self::AudioEffectRack | Self::DrumRack
        )
    }

    pub fn is_midi_only(self) -> bool {
        matches!(self, Self::MidiEffect | Self::MidiEffectRack)
    }

    pub fn is_instrument(self) -> bool {
        matches!(
            self,
            Self::Instrument | Self::InstrumentRack | Self::DrumRack
        )
    }

    pub fn is_audio_only(self) -> bool {
        matches!(self, Self::AudioEffect | Self::AudioEffectRack)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MidiEffect => "MIDI 效果器",
            Self::Instrument => "乐器设备",
            Self::AudioEffect => "音频效果器",
            Self::MidiEffectRack => "MIDI 效果器机架",
            Self::InstrumentRack => "乐器机架",
            Self::AudioEffectRack => "音频效果器机架",
            Self::DrumRack => "鼓机架",
            Self::MaxForLive => "Max for Live 设备",
            Self::PluginVst2 => "VST2 插件",
            Self::PluginVst3 => "VST3 插件",
            Self::PluginAu => "AU 插件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsDeviceBranch {
    pub branch_id: u64,
    pub name: String,
    pub is_muted: bool,
    pub devices: Vec<AlsDeviceNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsDeviceNode {
    pub device_id: u64,
    pub pointee_id: u64,
    pub kind: AlsDeviceKind,
    pub class_name: String,
    pub display_name: String,
    pub is_on: bool,
    pub branches: Vec<AlsDeviceBranch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsTrackNode {
    pub track_id: u64,
    pub pointee_id: u64,
    pub kind: AlsTrackKind,
    pub name: String,
    pub color_index: u8,
    pub group_id: Option<u64>,
    pub is_folded: bool,
    pub send_count: usize,
    pub devices: Vec<AlsDeviceNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsSceneNode {
    pub scene_id: u64,
    pub name: String,
    pub tempo_override_hundredths: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsProjectDocument {
    pub schema: AlsSchemaHeader,
    pub next_pointee_id: u64,
    pub tempo_bpm: f64,
    pub time_signature: AlsTimeSignature,
    pub tracks: Vec<AlsTrackNode>,
    pub scenes: Vec<AlsSceneNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsDeviceIndexEntry {
    pub pointee_id: u64,
    pub track_id: u64,
    pub device_id: u64,
    pub kind: AlsDeviceKind,
    pub class_name: String,
    pub rack_depth: usize,
    pub canonical_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsProjectIndexReport {
    pub total_tracks: usize,
    pub total_devices: usize,
    pub total_scenes: usize,
    pub total_pointees: usize,
    pub max_observed_group_depth: usize,
    pub max_observed_rack_depth: usize,
    pub next_pointee_id_headroom: u64,
    pub track_counts_by_kind: BTreeMap<AlsTrackKind, usize>,
    pub device_counts_by_kind: BTreeMap<AlsDeviceKind, usize>,
    pub device_index_by_pointee: BTreeMap<u64, AlsDeviceIndexEntry>,
    pub allocated_pointee_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsSpecError {
    GzipTooShort {
        actual: usize,
        minimum: usize,
    },
    GzipInvalidMagic {
        first: u8,
        second: u8,
    },
    GzipUnsupportedMethod {
        method: u8,
    },
    GzipReservedFlagsSet {
        flags: u8,
    },
    GzipTruncatedHeader {
        section: &'static str,
    },
    GzipInvalidUtf8Field {
        section: &'static str,
    },
    GzipCompressedSizeExceeded {
        actual: usize,
        limit: usize,
    },
    GzipUncompressedSizeExceeded {
        declared: u32,
        limit: u32,
    },
    GzipExpansionRatioExceeded {
        declared: u32,
        compressed: usize,
        max_ratio: u32,
    },
    GzipEmptyPayload,
    InvalidMajorVersion {
        version: u16,
    },
    InvalidMinorVersion {
        value: String,
    },
    ZeroSchemaChangeCount,
    InvalidCreator {
        value: String,
    },
    InvalidRevision {
        value: String,
    },
    InvalidTempoBpm,
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidXmlLimits {
        field: &'static str,
    },
    EmptyTrackList,
    TrackCountExceeded {
        actual: usize,
        limit: usize,
    },
    ReturnTrackCountExceeded {
        actual: usize,
        limit: usize,
    },
    InvalidMasterTrackCount {
        actual: usize,
    },
    EmptySceneList,
    SceneCountExceeded {
        actual: usize,
        limit: usize,
    },
    DuplicateSceneId {
        scene_id: u64,
    },
    InvalidSceneName {
        scene_id: u64,
    },
    InvalidSceneTempoOverride {
        scene_id: u64,
        hundredths: u32,
    },
    DuplicateTrackId {
        track_id: u64,
    },
    DuplicatePointeeId {
        pointee_id: u64,
    },
    PointeeIdOutOfBound {
        pointee_id: u64,
        next_pointee_id: u64,
    },
    InvalidTrackName {
        track_id: u64,
    },
    InvalidTrackColorIndex {
        track_id: u64,
        color_index: u8,
    },
    ForbiddenTrackGrouping {
        track_id: u64,
        kind: AlsTrackKind,
    },
    MissingGroupTrack {
        track_id: u64,
        group_id: u64,
    },
    GroupTargetNotGroupTrack {
        track_id: u64,
        target_id: u64,
        target_kind: AlsTrackKind,
    },
    GroupSelfReference {
        track_id: u64,
    },
    GroupCycleDetected {
        track_id: u64,
    },
    GroupDepthExceeded {
        track_id: u64,
        depth: usize,
        limit: usize,
    },
    TrackSendCountMismatch {
        track_id: u64,
        actual: usize,
        expected: usize,
    },
    DeviceChainLengthExceeded {
        track_id: u64,
        actual: usize,
        limit: usize,
    },
    TotalDeviceCountExceeded {
        actual: usize,
        limit: usize,
    },
    DuplicateDeviceIdInChain {
        track_id: u64,
        device_id: u64,
    },
    InvalidDeviceClassName {
        track_id: u64,
        device_id: u64,
    },
    InvalidDeviceDisplayName {
        track_id: u64,
        device_id: u64,
    },
    UnexpectedDeviceBranches {
        track_id: u64,
        device_id: u64,
        kind: AlsDeviceKind,
    },
    RackDepthExceeded {
        track_id: u64,
        device_id: u64,
        depth: usize,
        limit: usize,
    },
    RackBranchCountExceeded {
        track_id: u64,
        device_id: u64,
        actual: usize,
        limit: usize,
    },
    DuplicateBranchId {
        track_id: u64,
        device_id: u64,
        branch_id: u64,
    },
    InvalidBranchName {
        track_id: u64,
        device_id: u64,
        branch_id: u64,
    },
    IncompatibleDeviceInTrack {
        track_id: u64,
        device_id: u64,
        track_kind: AlsTrackKind,
        device_kind: AlsDeviceKind,
    },
    InvalidSignalFlowOrder {
        track_id: u64,
        device_id: u64,
        reason: &'static str,
    },
    IncompatibleDeviceInRackBranch {
        track_id: u64,
        rack_kind: AlsDeviceKind,
        device_id: u64,
        device_kind: AlsDeviceKind,
    },
}

impl fmt::Display for AlsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GzipTooShort { actual, minimum } => {
                write!(
                    f,
                    "Gzip 容器长度不足：当前 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::GzipInvalidMagic { first, second } => {
                write!(
                    f,
                    "Gzip 魔数无效：读取到 0x{first:02X} 0x{second:02X}，预期 0x1F 0x8B"
                )
            }
            Self::GzipUnsupportedMethod { method } => {
                write!(
                    f,
                    "Gzip 压缩算法不受支持：方法编号 0x{method:02X}，仅允许 DEFLATE (0x08)"
                )
            }
            Self::GzipReservedFlagsSet { flags } => {
                write!(f, "Gzip 标志位包含非法保留位：0x{flags:02X}")
            }
            Self::GzipTruncatedHeader { section } => {
                write!(f, "Gzip 头部区段截断：{section}")
            }
            Self::GzipInvalidUtf8Field { section } => {
                write!(f, "Gzip 头部文本字段编码无效：{section}")
            }
            Self::GzipCompressedSizeExceeded { actual, limit } => {
                write!(
                    f,
                    "Gzip 压缩体积超限：当前 {actual} 字节，上限 {limit} 字节"
                )
            }
            Self::GzipUncompressedSizeExceeded { declared, limit } => {
                write!(
                    f,
                    "Gzip 声明解压体积超限：当前 {declared} 字节，上限 {limit} 字节"
                )
            }
            Self::GzipExpansionRatioExceeded {
                declared,
                compressed,
                max_ratio,
            } => {
                write!(
                    f,
                    "Gzip 解压膨胀比超限：声明解压 {declared} 字节，压缩载荷 {compressed} 字节，最大允许 {max_ratio} 倍"
                )
            }
            Self::GzipEmptyPayload => write!(f, "Gzip 压缩数据载荷为空"),
            Self::InvalidMajorVersion { version } => {
                write!(f, "Ableton XML 主版本号越界：{version}")
            }
            Self::InvalidMinorVersion { value } => {
                write!(f, "Ableton XML 次版本号格式无效：{value}")
            }
            Self::ZeroSchemaChangeCount => write!(f, "Ableton XML 模式变更计数必须大于 0"),
            Self::InvalidCreator { value } => {
                write!(f, "Ableton XML 创建者标识无效：{value}")
            }
            Self::InvalidRevision { value } => {
                write!(f, "Ableton XML 修订号必须为非空十六进制字符串：{value}")
            }
            Self::InvalidTempoBpm => {
                write!(f, "工程速度 BPM 无效：必须为 20.0 至 999.0 之间的有限数值")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "工程拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidXmlLimits { field } => {
                write!(f, "XML 校验上限配置无效：字段 {field} 必须大于 0")
            }
            Self::EmptyTrackList => write!(f, "工程轨道列表不能为空"),
            Self::TrackCountExceeded { actual, limit } => {
                write!(f, "工程轨道总数超限：当前 {actual}，上限 {limit}")
            }
            Self::ReturnTrackCountExceeded { actual, limit } => {
                write!(f, "返回轨道数量超限：当前 {actual}，上限 {limit}")
            }
            Self::InvalidMasterTrackCount { actual } => {
                write!(f, "主输出轨道数量必须为 1，当前为 {actual}")
            }
            Self::EmptySceneList => write!(f, "工程场景列表不能为空"),
            Self::SceneCountExceeded { actual, limit } => {
                write!(f, "工程场景数量超限：当前 {actual}，上限 {limit}")
            }
            Self::DuplicateSceneId { scene_id } => {
                write!(f, "场景编号重复：{scene_id}")
            }
            Self::InvalidSceneName { scene_id } => {
                write!(f, "场景 {scene_id} 名称包含非法控制字符")
            }
            Self::InvalidSceneTempoOverride {
                scene_id,
                hundredths,
            } => {
                write!(
                    f,
                    "场景 {scene_id} 覆盖速度越界：{hundredths} 百分之一拍每分钟"
                )
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号重复：{track_id}")
            }
            Self::DuplicatePointeeId { pointee_id } => {
                write!(f, "全局引用目标编号 PointeeId 重复：{pointee_id}")
            }
            Self::PointeeIdOutOfBound {
                pointee_id,
                next_pointee_id,
            } => {
                write!(
                    f,
                    "全局引用目标编号 {pointee_id} 越界，必须严格小于 NextPointeeId ({next_pointee_id})"
                )
            }
            Self::InvalidTrackName { track_id } => {
                write!(f, "轨道 {track_id} 名称为空或包含控制字符")
            }
            Self::InvalidTrackColorIndex {
                track_id,
                color_index,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 颜色索引 {color_index} 超出调色板范围 0..=69"
                )
            }
            Self::ForbiddenTrackGrouping { track_id, kind } => {
                write!(
                    f,
                    "轨道 {track_id}（{}）不允许隶属编组轨道",
                    kind.label_zh()
                )
            }
            Self::MissingGroupTrack { track_id, group_id } => {
                write!(f, "轨道 {track_id} 引用的父编组轨道 {group_id} 不存在")
            }
            Self::GroupTargetNotGroupTrack {
                track_id,
                target_id,
                target_kind,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 引用的父节点 {target_id} 类型为 {}，并非编组轨道",
                    target_kind.label_zh()
                )
            }
            Self::GroupSelfReference { track_id } => {
                write!(f, "编组轨道 {track_id} 不能将自身设为父编组")
            }
            Self::GroupCycleDetected { track_id } => {
                write!(f, "编组轨道拓扑检测到循环引用，涉及轨道 {track_id}")
            }
            Self::GroupDepthExceeded {
                track_id,
                depth,
                limit,
            } => {
                write!(f, "轨道 {track_id} 编组嵌套深度 {depth} 超过上限 {limit}")
            }
            Self::TrackSendCountMismatch {
                track_id,
                actual,
                expected,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 发送通道数 {actual} 与返回轨道数 {expected} 不一致"
                )
            }
            Self::DeviceChainLengthExceeded {
                track_id,
                actual,
                limit,
            } => {
                write!(f, "轨道 {track_id} 单链设备数 {actual} 超过上限 {limit}")
            }
            Self::TotalDeviceCountExceeded { actual, limit } => {
                write!(f, "工程设备总数 {actual} 超过上限 {limit}")
            }
            Self::DuplicateDeviceIdInChain {
                track_id,
                device_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 同一设备链内出现重复设备编号 {device_id}"
                )
            }
            Self::InvalidDeviceClassName {
                track_id,
                device_id,
            } => {
                write!(f, "轨道 {track_id} 设备 {device_id} 的 XML 类名无效")
            }
            Self::InvalidDeviceDisplayName {
                track_id,
                device_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 设备 {device_id} 的显示名称为空或包含控制字符"
                )
            }
            Self::UnexpectedDeviceBranches {
                track_id,
                device_id,
                kind,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 非机架设备 {device_id}（{}）不允许包含子分支",
                    kind.label_zh()
                )
            }
            Self::RackDepthExceeded {
                track_id,
                device_id,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 机架设备 {device_id} 嵌套深度 {depth} 超过上限 {limit}"
                )
            }
            Self::RackBranchCountExceeded {
                track_id,
                device_id,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 机架设备 {device_id} 分支数量 {actual} 超过上限 {limit}"
                )
            }
            Self::DuplicateBranchId {
                track_id,
                device_id,
                branch_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 机架设备 {device_id} 内存在重复分支编号 {branch_id}"
                )
            }
            Self::InvalidBranchName {
                track_id,
                device_id,
                branch_id,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 机架设备 {device_id} 分支 {branch_id} 名称为空或包含控制字符"
                )
            }
            Self::IncompatibleDeviceInTrack {
                track_id,
                device_id,
                track_kind,
                device_kind,
            } => {
                write!(
                    f,
                    "轨道 {track_id}（{}）不兼容设备 {device_id}（{}）",
                    track_kind.label_zh(),
                    device_kind.label_zh()
                )
            }
            Self::InvalidSignalFlowOrder {
                track_id,
                device_id,
                reason,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 设备 {device_id} 信号流顺序非法：{reason}"
                )
            }
            Self::IncompatibleDeviceInRackBranch {
                track_id,
                rack_kind,
                device_id,
                device_kind,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 的 {} 分支不兼容设备 {device_id}（{}）",
                    rack_kind.label_zh(),
                    device_kind.label_zh()
                )
            }
        }
    }
}

impl Error for AlsSpecError {}

fn has_control_char(text: &str) -> bool {
    text.chars().any(|c| c.is_control())
}

fn is_valid_non_empty_text(text: &str) -> bool {
    !text.trim().is_empty() && !has_control_char(text)
}

fn is_valid_xml_tag_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_nul_terminated_string(
    bytes: &[u8],
    start: usize,
    payload_end: usize,
    section: &'static str,
) -> Result<(String, usize), AlsSpecError> {
    let slice = bytes
        .get(start..payload_end)
        .ok_or(AlsSpecError::GzipTruncatedHeader { section })?;
    let nul_pos = slice
        .iter()
        .position(|&b| b == 0)
        .ok_or(AlsSpecError::GzipTruncatedHeader { section })?;
    let text = std::str::from_utf8(&slice[..nul_pos])
        .map_err(|_| AlsSpecError::GzipInvalidUtf8Field { section })?;
    Ok((text.to_string(), start + nul_pos + 1))
}

pub fn parse_gzip_envelope_header(
    bytes: &[u8],
    limits: &GzipEnvelopeLimits,
) -> Result<GzipEnvelopeInfo, AlsSpecError> {
    if bytes.len() > limits.max_compressed_bytes {
        return Err(AlsSpecError::GzipCompressedSizeExceeded {
            actual: bytes.len(),
            limit: limits.max_compressed_bytes,
        });
    }
    if bytes.len() < GZIP_MIN_MEMBER_BYTES {
        return Err(AlsSpecError::GzipTooShort {
            actual: bytes.len(),
            minimum: GZIP_MIN_MEMBER_BYTES,
        });
    }
    if bytes[0] != GZIP_MAGIC_0 || bytes[1] != GZIP_MAGIC_1 {
        return Err(AlsSpecError::GzipInvalidMagic {
            first: bytes[0],
            second: bytes[1],
        });
    }
    if bytes[2] != GZIP_METHOD_DEFLATE {
        return Err(AlsSpecError::GzipUnsupportedMethod { method: bytes[2] });
    }
    let flags = bytes[3];
    if (flags & GZIP_FLAG_RESERVED_MASK) != 0 {
        return Err(AlsSpecError::GzipReservedFlagsSet { flags });
    }
    let mtime = read_u32_le(bytes, 4).ok_or(AlsSpecError::GzipTruncatedHeader {
        section: "固定 10 字节头",
    })?;
    let extra_flags = bytes[8];
    let os_code = bytes[9];
    let payload_end = bytes.len() - 8;
    let mut cursor = 10usize;

    if (flags & GZIP_FLAG_FEXTRA) != 0 {
        let xlen = read_u16_le(bytes, cursor).ok_or(AlsSpecError::GzipTruncatedHeader {
            section: "FEXTRA 长度字段",
        })? as usize;
        cursor = cursor
            .checked_add(2)
            .and_then(|v| v.checked_add(xlen))
            .ok_or(AlsSpecError::GzipTruncatedHeader {
                section: "FEXTRA 扩展区段",
            })?;
        if cursor > payload_end {
            return Err(AlsSpecError::GzipTruncatedHeader {
                section: "FEXTRA 扩展区段",
            });
        }
    }

    let original_filename = if (flags & GZIP_FLAG_FNAME) != 0 {
        let (name, next_cursor) =
            read_nul_terminated_string(bytes, cursor, payload_end, "FNAME 原始文件名")?;
        cursor = next_cursor;
        Some(name)
    } else {
        None
    };

    let comment = if (flags & GZIP_FLAG_FCOMMENT) != 0 {
        let (text, next_cursor) =
            read_nul_terminated_string(bytes, cursor, payload_end, "FCOMMENT 备注字段")?;
        cursor = next_cursor;
        Some(text)
    } else {
        None
    };

    let header_crc16 = if (flags & GZIP_FLAG_FHCRC) != 0 {
        if cursor + 2 > payload_end {
            return Err(AlsSpecError::GzipTruncatedHeader {
                section: "FHCRC 头部校验码",
            });
        }
        let crc = read_u16_le(bytes, cursor).ok_or(AlsSpecError::GzipTruncatedHeader {
            section: "FHCRC 头部校验码",
        })?;
        cursor += 2;
        Some(crc)
    } else {
        None
    };

    if cursor >= payload_end {
        return Err(AlsSpecError::GzipEmptyPayload);
    }

    let compressed_payload_bytes = payload_end - cursor;
    let trailer_crc32 =
        read_u32_le(bytes, payload_end).ok_or(AlsSpecError::GzipTruncatedHeader {
            section: "尾部 CRC32",
        })?;
    let trailer_isize =
        read_u32_le(bytes, payload_end + 4).ok_or(AlsSpecError::GzipTruncatedHeader {
            section: "尾部 ISIZE",
        })?;

    if trailer_isize > limits.max_uncompressed_bytes {
        return Err(AlsSpecError::GzipUncompressedSizeExceeded {
            declared: trailer_isize,
            limit: limits.max_uncompressed_bytes,
        });
    }

    let max_allowed_uncompressed = u128::from(compressed_payload_bytes as u64)
        .saturating_mul(u128::from(limits.max_expansion_ratio));
    if u128::from(trailer_isize) > max_allowed_uncompressed {
        return Err(AlsSpecError::GzipExpansionRatioExceeded {
            declared: trailer_isize,
            compressed: compressed_payload_bytes,
            max_ratio: limits.max_expansion_ratio,
        });
    }

    Ok(GzipEnvelopeInfo {
        flags,
        mtime,
        extra_flags,
        os_code,
        header_bytes: cursor,
        compressed_payload_bytes,
        original_filename,
        comment,
        header_crc16,
        trailer_crc32,
        trailer_isize,
    })
}

pub fn validate_schema_header(header: &AlsSchemaHeader) -> Result<(), AlsSpecError> {
    if header.major_version < ABLETON_MIN_MAJOR_VERSION
        || header.major_version > ABLETON_MAX_MAJOR_VERSION
    {
        return Err(AlsSpecError::InvalidMajorVersion {
            version: header.major_version,
        });
    }
    if header.minor_version.is_empty()
        || !header
            .minor_version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err(AlsSpecError::InvalidMinorVersion {
            value: header.minor_version.clone(),
        });
    }
    if header.schema_change_count == 0 {
        return Err(AlsSpecError::ZeroSchemaChangeCount);
    }
    if !is_valid_non_empty_text(&header.creator) {
        return Err(AlsSpecError::InvalidCreator {
            value: header.creator.clone(),
        });
    }
    if let Some(rev) = &header.revision
        && (rev.is_empty() || !rev.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err(AlsSpecError::InvalidRevision { value: rev.clone() });
    }
    Ok(())
}

pub fn validate_time_signature(sig: AlsTimeSignature) -> Result<(), AlsSpecError> {
    let valid_denom = matches!(sig.denominator, 1 | 2 | 4 | 8 | 16);
    if sig.numerator == 0 || sig.numerator > ABLETON_MAX_TIME_SIG_NUMERATOR || !valid_denom {
        return Err(AlsSpecError::InvalidTimeSignature {
            numerator: sig.numerator,
            denominator: sig.denominator,
        });
    }
    Ok(())
}

fn validate_xml_limits(limits: &AlsXmlLimits) -> Result<(), AlsSpecError> {
    if limits.max_tracks == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_tracks",
        });
    }
    if limits.max_return_tracks == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_return_tracks",
        });
    }
    if limits.max_group_depth == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_group_depth",
        });
    }
    if limits.max_devices_per_chain == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_devices_per_chain",
        });
    }
    if limits.max_total_devices == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_total_devices",
        });
    }
    if limits.max_rack_depth == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_rack_depth",
        });
    }
    if limits.max_branches_per_rack == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_branches_per_rack",
        });
    }
    if limits.max_scenes == 0 {
        return Err(AlsSpecError::InvalidXmlLimits {
            field: "max_scenes",
        });
    }
    Ok(())
}

fn register_pointee_id(
    pointee_id: u64,
    next_pointee_id: u64,
    allocated: &mut BTreeSet<u64>,
) -> Result<(), AlsSpecError> {
    if pointee_id >= next_pointee_id {
        return Err(AlsSpecError::PointeeIdOutOfBound {
            pointee_id,
            next_pointee_id,
        });
    }
    if !allocated.insert(pointee_id) {
        return Err(AlsSpecError::DuplicatePointeeId { pointee_id });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChainContext {
    MidiTrackRoot,
    AudioOnlyTrackRoot(AlsTrackKind),
    MidiRackBranch,
    InstrumentRackBranch,
    AudioRackBranch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SignalStage {
    Midi,
    Instrument,
    Audio,
}

struct DeviceWalkContext<'a> {
    track_id: u64,
    next_pointee_id: u64,
    limits: &'a AlsXmlLimits,
    allocated_pointee_ids: &'a mut BTreeSet<u64>,
    device_counts_by_kind: &'a mut BTreeMap<AlsDeviceKind, usize>,
    device_index_by_pointee: &'a mut BTreeMap<u64, AlsDeviceIndexEntry>,
    total_devices: &'a mut usize,
    max_observed_rack_depth: &'a mut usize,
}

fn validate_device_compatibility_and_stage(
    track_id: u64,
    device_id: u64,
    device_kind: AlsDeviceKind,
    context: ChainContext,
    stage: &mut SignalStage,
) -> Result<(), AlsSpecError> {
    match context {
        ChainContext::AudioOnlyTrackRoot(track_kind) => {
            if device_kind.is_midi_only() || device_kind.is_instrument() {
                return Err(AlsSpecError::IncompatibleDeviceInTrack {
                    track_id,
                    device_id,
                    track_kind,
                    device_kind,
                });
            }
            *stage = SignalStage::Audio;
            Ok(())
        }
        ChainContext::MidiRackBranch => {
            if device_kind.is_instrument() || device_kind.is_audio_only() {
                return Err(AlsSpecError::IncompatibleDeviceInRackBranch {
                    track_id,
                    rack_kind: AlsDeviceKind::MidiEffectRack,
                    device_id,
                    device_kind,
                });
            }
            Ok(())
        }
        ChainContext::AudioRackBranch => {
            if device_kind.is_midi_only() || device_kind.is_instrument() {
                return Err(AlsSpecError::IncompatibleDeviceInRackBranch {
                    track_id,
                    rack_kind: AlsDeviceKind::AudioEffectRack,
                    device_id,
                    device_kind,
                });
            }
            *stage = SignalStage::Audio;
            Ok(())
        }
        ChainContext::MidiTrackRoot | ChainContext::InstrumentRackBranch => {
            if device_kind.is_midi_only() {
                if *stage != SignalStage::Midi {
                    return Err(AlsSpecError::InvalidSignalFlowOrder {
                        track_id,
                        device_id,
                        reason: "MIDI 效果器不能位于乐器或音频效果器之后",
                    });
                }
            } else if device_kind.is_instrument() {
                if *stage == SignalStage::Instrument {
                    return Err(AlsSpecError::InvalidSignalFlowOrder {
                        track_id,
                        device_id,
                        reason: "单条信号链中不允许串行放置多个乐器设备",
                    });
                }
                if *stage == SignalStage::Audio {
                    return Err(AlsSpecError::InvalidSignalFlowOrder {
                        track_id,
                        device_id,
                        reason: "乐器设备不能位于音频效果器之后",
                    });
                }
                *stage = SignalStage::Instrument;
            } else if device_kind.is_audio_only() {
                *stage = SignalStage::Audio;
            }
            Ok(())
        }
    }
}

fn walk_device_chain(
    devices: &[AlsDeviceNode],
    context: ChainContext,
    rack_depth: usize,
    path_prefix: &str,
    walk: &mut DeviceWalkContext<'_>,
) -> Result<(), AlsSpecError> {
    if devices.len() > walk.limits.max_devices_per_chain {
        return Err(AlsSpecError::DeviceChainLengthExceeded {
            track_id: walk.track_id,
            actual: devices.len(),
            limit: walk.limits.max_devices_per_chain,
        });
    }

    let mut seen_device_ids = BTreeSet::new();
    let mut stage = match context {
        ChainContext::AudioOnlyTrackRoot(_) | ChainContext::AudioRackBranch => SignalStage::Audio,
        ChainContext::MidiTrackRoot
        | ChainContext::MidiRackBranch
        | ChainContext::InstrumentRackBranch => SignalStage::Midi,
    };

    for (slot_idx, device) in devices.iter().enumerate() {
        if !seen_device_ids.insert(device.device_id) {
            return Err(AlsSpecError::DuplicateDeviceIdInChain {
                track_id: walk.track_id,
                device_id: device.device_id,
            });
        }
        if !is_valid_xml_tag_name(&device.class_name) {
            return Err(AlsSpecError::InvalidDeviceClassName {
                track_id: walk.track_id,
                device_id: device.device_id,
            });
        }
        if !is_valid_non_empty_text(&device.display_name) {
            return Err(AlsSpecError::InvalidDeviceDisplayName {
                track_id: walk.track_id,
                device_id: device.device_id,
            });
        }
        register_pointee_id(
            device.pointee_id,
            walk.next_pointee_id,
            walk.allocated_pointee_ids,
        )?;
        validate_device_compatibility_and_stage(
            walk.track_id,
            device.device_id,
            device.kind,
            context,
            &mut stage,
        )?;

        *walk.total_devices += 1;
        if *walk.total_devices > walk.limits.max_total_devices {
            return Err(AlsSpecError::TotalDeviceCountExceeded {
                actual: *walk.total_devices,
                limit: walk.limits.max_total_devices,
            });
        }

        let count_entry = walk.device_counts_by_kind.entry(device.kind).or_insert(0);
        *count_entry += 1;

        let canonical_path = format!("{path_prefix}>dev[{slot_idx}]:{}", device.device_id);
        walk.device_index_by_pointee.insert(
            device.pointee_id,
            AlsDeviceIndexEntry {
                pointee_id: device.pointee_id,
                track_id: walk.track_id,
                device_id: device.device_id,
                kind: device.kind,
                class_name: device.class_name.clone(),
                rack_depth,
                canonical_path: canonical_path.clone(),
            },
        );

        if !device.kind.is_rack() {
            if !device.branches.is_empty() {
                return Err(AlsSpecError::UnexpectedDeviceBranches {
                    track_id: walk.track_id,
                    device_id: device.device_id,
                    kind: device.kind,
                });
            }
            continue;
        }

        let next_depth = rack_depth + 1;
        if next_depth > walk.limits.max_rack_depth {
            return Err(AlsSpecError::RackDepthExceeded {
                track_id: walk.track_id,
                device_id: device.device_id,
                depth: next_depth,
                limit: walk.limits.max_rack_depth,
            });
        }
        if next_depth > *walk.max_observed_rack_depth {
            *walk.max_observed_rack_depth = next_depth;
        }
        if device.branches.len() > walk.limits.max_branches_per_rack {
            return Err(AlsSpecError::RackBranchCountExceeded {
                track_id: walk.track_id,
                device_id: device.device_id,
                actual: device.branches.len(),
                limit: walk.limits.max_branches_per_rack,
            });
        }

        let branch_context = match device.kind {
            AlsDeviceKind::MidiEffectRack => ChainContext::MidiRackBranch,
            AlsDeviceKind::InstrumentRack | AlsDeviceKind::DrumRack => {
                ChainContext::InstrumentRackBranch
            }
            AlsDeviceKind::AudioEffectRack => ChainContext::AudioRackBranch,
            _ => ChainContext::AudioRackBranch,
        };

        let mut seen_branch_ids = BTreeSet::new();
        for (branch_idx, branch) in device.branches.iter().enumerate() {
            if !seen_branch_ids.insert(branch.branch_id) {
                return Err(AlsSpecError::DuplicateBranchId {
                    track_id: walk.track_id,
                    device_id: device.device_id,
                    branch_id: branch.branch_id,
                });
            }
            if !is_valid_non_empty_text(&branch.name) {
                return Err(AlsSpecError::InvalidBranchName {
                    track_id: walk.track_id,
                    device_id: device.device_id,
                    branch_id: branch.branch_id,
                });
            }
            let branch_prefix =
                format!("{canonical_path}>branch[{branch_idx}]:{}", branch.branch_id);
            walk_device_chain(
                &branch.devices,
                branch_context,
                next_depth,
                &branch_prefix,
                walk,
            )?;
        }
    }

    Ok(())
}

pub fn validate_and_index_als_project(
    doc: &AlsProjectDocument,
    limits: &AlsXmlLimits,
) -> Result<AlsProjectIndexReport, AlsSpecError> {
    validate_xml_limits(limits)?;
    validate_schema_header(&doc.schema)?;

    if !doc.tempo_bpm.is_finite()
        || doc.tempo_bpm < ABLETON_MIN_TEMPO_BPM
        || doc.tempo_bpm > ABLETON_MAX_TEMPO_BPM
    {
        return Err(AlsSpecError::InvalidTempoBpm);
    }
    validate_time_signature(doc.time_signature)?;

    if doc.tracks.is_empty() {
        return Err(AlsSpecError::EmptyTrackList);
    }
    if doc.tracks.len() > limits.max_tracks {
        return Err(AlsSpecError::TrackCountExceeded {
            actual: doc.tracks.len(),
            limit: limits.max_tracks,
        });
    }

    if doc.scenes.is_empty() {
        return Err(AlsSpecError::EmptySceneList);
    }
    if doc.scenes.len() > limits.max_scenes {
        return Err(AlsSpecError::SceneCountExceeded {
            actual: doc.scenes.len(),
            limit: limits.max_scenes,
        });
    }

    let mut seen_scene_ids = BTreeSet::new();
    for scene in &doc.scenes {
        if !seen_scene_ids.insert(scene.scene_id) {
            return Err(AlsSpecError::DuplicateSceneId {
                scene_id: scene.scene_id,
            });
        }
        if has_control_char(&scene.name) {
            return Err(AlsSpecError::InvalidSceneName {
                scene_id: scene.scene_id,
            });
        }
        if let Some(hundredths) = scene.tempo_override_hundredths
            && !(2_000..=99_900).contains(&hundredths)
        {
            return Err(AlsSpecError::InvalidSceneTempoOverride {
                scene_id: scene.scene_id,
                hundredths,
            });
        }
    }

    let mut track_meta = BTreeMap::new();
    let mut track_counts_by_kind = BTreeMap::new();
    let mut allocated_pointee_ids = BTreeSet::new();

    for track in &doc.tracks {
        if track_meta
            .insert(track.track_id, (track.kind, track.group_id))
            .is_some()
        {
            return Err(AlsSpecError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if !is_valid_non_empty_text(&track.name) {
            return Err(AlsSpecError::InvalidTrackName {
                track_id: track.track_id,
            });
        }
        if track.color_index > ABLETON_MAX_COLOR_INDEX {
            return Err(AlsSpecError::InvalidTrackColorIndex {
                track_id: track.track_id,
                color_index: track.color_index,
            });
        }
        register_pointee_id(
            track.pointee_id,
            doc.next_pointee_id,
            &mut allocated_pointee_ids,
        )?;
        let kind_count = track_counts_by_kind.entry(track.kind).or_insert(0);
        *kind_count += 1;
    }

    let master_count = track_counts_by_kind
        .get(&AlsTrackKind::MasterTrack)
        .copied()
        .unwrap_or(0);
    if master_count != 1 {
        return Err(AlsSpecError::InvalidMasterTrackCount {
            actual: master_count,
        });
    }

    let return_count = track_counts_by_kind
        .get(&AlsTrackKind::ReturnTrack)
        .copied()
        .unwrap_or(0);
    if return_count > limits.max_return_tracks {
        return Err(AlsSpecError::ReturnTrackCountExceeded {
            actual: return_count,
            limit: limits.max_return_tracks,
        });
    }

    let mut max_observed_group_depth = 0usize;
    for track in &doc.tracks {
        if track.kind != AlsTrackKind::MasterTrack && track.send_count != return_count {
            return Err(AlsSpecError::TrackSendCountMismatch {
                track_id: track.track_id,
                actual: track.send_count,
                expected: return_count,
            });
        }
        if track.kind == AlsTrackKind::MasterTrack && track.send_count != 0 {
            return Err(AlsSpecError::TrackSendCountMismatch {
                track_id: track.track_id,
                actual: track.send_count,
                expected: 0,
            });
        }

        if let Some(group_id) = track.group_id {
            if matches!(
                track.kind,
                AlsTrackKind::ReturnTrack | AlsTrackKind::MasterTrack
            ) {
                return Err(AlsSpecError::ForbiddenTrackGrouping {
                    track_id: track.track_id,
                    kind: track.kind,
                });
            }
            if group_id == track.track_id {
                return Err(AlsSpecError::GroupSelfReference {
                    track_id: track.track_id,
                });
            }

            let mut visited = BTreeSet::new();
            visited.insert(track.track_id);
            let mut current_group = Some(group_id);
            let mut depth = 0usize;

            while let Some(gid) = current_group {
                let Some(&(target_kind, parent_group)) = track_meta.get(&gid) else {
                    return Err(AlsSpecError::MissingGroupTrack {
                        track_id: track.track_id,
                        group_id: gid,
                    });
                };
                if target_kind != AlsTrackKind::GroupTrack {
                    return Err(AlsSpecError::GroupTargetNotGroupTrack {
                        track_id: track.track_id,
                        target_id: gid,
                        target_kind,
                    });
                }
                if !visited.insert(gid) {
                    return Err(AlsSpecError::GroupCycleDetected {
                        track_id: track.track_id,
                    });
                }
                depth += 1;
                if depth > limits.max_group_depth {
                    return Err(AlsSpecError::GroupDepthExceeded {
                        track_id: track.track_id,
                        depth,
                        limit: limits.max_group_depth,
                    });
                }
                current_group = parent_group;
            }

            if depth > max_observed_group_depth {
                max_observed_group_depth = depth;
            }
        }
    }

    let mut device_counts_by_kind = BTreeMap::new();
    let mut device_index_by_pointee = BTreeMap::new();
    let mut total_devices = 0usize;
    let mut max_observed_rack_depth = 0usize;

    for (track_idx, track) in doc.tracks.iter().enumerate() {
        let root_context = match track.kind {
            AlsTrackKind::MidiTrack => ChainContext::MidiTrackRoot,
            other => ChainContext::AudioOnlyTrackRoot(other),
        };
        let track_prefix = format!("track[{track_idx}]:{}", track.track_id);
        let mut walk = DeviceWalkContext {
            track_id: track.track_id,
            next_pointee_id: doc.next_pointee_id,
            limits,
            allocated_pointee_ids: &mut allocated_pointee_ids,
            device_counts_by_kind: &mut device_counts_by_kind,
            device_index_by_pointee: &mut device_index_by_pointee,
            total_devices: &mut total_devices,
            max_observed_rack_depth: &mut max_observed_rack_depth,
        };
        walk_device_chain(&track.devices, root_context, 0, &track_prefix, &mut walk)?;
    }

    let max_pointee_id = allocated_pointee_ids
        .iter()
        .next_back()
        .copied()
        .unwrap_or(0);
    let next_pointee_id_headroom = doc
        .next_pointee_id
        .saturating_sub(max_pointee_id.saturating_add(1));

    Ok(AlsProjectIndexReport {
        total_tracks: doc.tracks.len(),
        total_devices,
        total_scenes: doc.scenes.len(),
        total_pointees: allocated_pointee_ids.len(),
        max_observed_group_depth,
        max_observed_rack_depth,
        next_pointee_id_headroom,
        track_counts_by_kind,
        device_counts_by_kind,
        device_index_by_pointee,
        allocated_pointee_ids,
    })
}

pub fn validate_als_gzip_and_project(
    gzip_bytes: &[u8],
    gzip_limits: &GzipEnvelopeLimits,
    doc: &AlsProjectDocument,
    xml_limits: &AlsXmlLimits,
) -> Result<(GzipEnvelopeInfo, AlsProjectIndexReport), AlsSpecError> {
    let gzip_info = parse_gzip_envelope_header(gzip_bytes, gzip_limits)?;
    let report = validate_and_index_als_project(doc, xml_limits)?;
    Ok((gzip_info, report))
}

#[cfg(test)]
mod tests;
