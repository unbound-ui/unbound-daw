use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_ADM_TRACKS_LIMIT: usize = 128;
const CHNA_HEADER_BYTES: usize = 4;
const CHNA_RECORD_BYTES: usize = 40;
const CHNA_UID_BYTES: usize = 12;
const CHNA_TRACK_REF_BYTES: usize = 14;
const CHNA_PACK_REF_BYTES: usize = 11;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn max_adm_tracks_limit() -> usize {
    MAX_ADM_TRACKS_LIMIT
}

pub fn chna_record_size_bytes() -> usize {
    CHNA_RECORD_BYTES
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdmBwfSpecError {
    EmptyIdentifier {
        entity: &'static str,
    },
    InvalidIdentifierFormat {
        entity: &'static str,
        id: String,
        expected_prefix: &'static str,
    },
    DuplicateIdentifier {
        entity: &'static str,
        id: String,
    },
    MissingReference {
        source_entity: &'static str,
        source_id: String,
        target_entity: &'static str,
        target_id: String,
    },
    InvalidChannelTypeDefinition {
        id: String,
        type_code: u16,
    },
    ChnaChunkTooShort {
        actual_bytes: usize,
        expected_min_bytes: usize,
    },
    ChnaChunkLengthMismatch {
        declared_uids: u16,
        actual_bytes: usize,
        expected_bytes: usize,
    },
    ChnaTrackIndexOutOfRange {
        track_index: u16,
        max_tracks: u16,
    },
    ChnaAsciiFieldInvalid {
        field: &'static str,
        record_index: usize,
    },
    ChnaPadByteNonZero {
        record_index: usize,
        actual_pad: u8,
    },
    ChnaUidCountMismatch {
        header_num_uids: u16,
        records_len: usize,
    },
    ChnaOrphanReference {
        record_index: usize,
        detail: String,
    },
    NonFiniteFloat {
        context: &'static str,
    },
    CoordinateOutOfRange {
        block_id: String,
        axis: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    BlockTimeRangeInvalid {
        block_id: String,
        rtime_ns: u64,
        duration_ns: u64,
    },
    BlockTimelineNotSorted {
        channel_id: String,
        previous_block_id: String,
        current_block_id: String,
    },
    BlockTimelineOverlap {
        channel_id: String,
        first_block_id: String,
        second_block_id: String,
        overlap_start_ns: u64,
        overlap_end_ns: u64,
    },
    BlockJumpPositionViolation {
        channel_id: String,
        block_id: String,
        interpolation_ns: u64,
        duration_ns: u64,
    },
    MixedCoordinateSystem {
        channel_id: String,
        block_id: String,
    },
    ChannelBudgetExceeded {
        bed_channels: usize,
        object_channels: usize,
        other_channels: usize,
        total_channels: usize,
        max_channels: usize,
    },
    BedLayoutChannelMismatch {
        pack_id: String,
        layout_label: &'static str,
        expected_channels: usize,
        actual_channels: usize,
    },
    BedSpeakerLabelDuplicate {
        pack_id: String,
        speaker_label: String,
    },
    BedSpeakerLabelMissing {
        pack_id: String,
        speaker_label: String,
    },
    LoudnessOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    LoudnessInconsistency {
        owner_id: String,
        detail: String,
    },
}

impl fmt::Display for AdmBwfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { entity } => {
                write!(f, "实体 {entity} 的标识符不能为空")
            }
            Self::InvalidIdentifierFormat {
                entity,
                id,
                expected_prefix,
            } => {
                write!(
                    f,
                    "实体 {entity} 的标识符 {id} 格式不合规，必须以 {expected_prefix} 开头并包含合法编码"
                )
            }
            Self::DuplicateIdentifier { entity, id } => {
                write!(f, "实体 {entity} 存在重复标识符 {id}")
            }
            Self::MissingReference {
                source_entity,
                source_id,
                target_entity,
                target_id,
            } => {
                write!(
                    f,
                    "实体 {source_entity}({source_id}) 引用的目标 {target_entity}({target_id}) 不存在"
                )
            }
            Self::InvalidChannelTypeDefinition { id, type_code } => {
                write!(
                    f,
                    "通道格式 {id} 的类型定义码 0x{type_code:04X} 不属于 ITU-R BS.2076 合法集合"
                )
            }
            Self::ChnaChunkTooShort {
                actual_bytes,
                expected_min_bytes,
            } => {
                write!(
                    f,
                    "chna 数据块长度不足：实际 {actual_bytes} 字节，至少需要 {expected_min_bytes} 字节头部"
                )
            }
            Self::ChnaChunkLengthMismatch {
                declared_uids,
                actual_bytes,
                expected_bytes,
            } => {
                write!(
                    f,
                    "chna 数据块长度与头部声明不匹配：声明 {declared_uids} 条记录需 {expected_bytes} 字节，实际 {actual_bytes} 字节"
                )
            }
            Self::ChnaTrackIndexOutOfRange {
                track_index,
                max_tracks,
            } => {
                write!(
                    f,
                    "chna 音轨序号 {track_index} 超出合法范围（必须位于 1 至 {max_tracks} 之间）"
                )
            }
            Self::ChnaAsciiFieldInvalid {
                field,
                record_index,
            } => {
                write!(
                    f,
                    "chna 第 {record_index} 条记录的固定宽度字段 {field} 包含非法字符或超出字节上限"
                )
            }
            Self::ChnaPadByteNonZero {
                record_index,
                actual_pad,
            } => {
                write!(
                    f,
                    "chna 第 {record_index} 条记录的保留填充字节必须为 0x00，实际为 0x{actual_pad:02X}"
                )
            }
            Self::ChnaUidCountMismatch {
                header_num_uids,
                records_len,
            } => {
                write!(
                    f,
                    "chna 头部声明的记录数 {header_num_uids} 与实际记录条数 {records_len} 不一致"
                )
            }
            Self::ChnaOrphanReference {
                record_index,
                detail,
            } => {
                write!(
                    f,
                    "chna 第 {record_index} 条记录与 ADM 元数据引用不一致：{detail}"
                )
            }
            Self::NonFiniteFloat { context } => {
                write!(f, "字段 {context} 包含非有限浮点数（NaN 或无穷大）")
            }
            Self::CoordinateOutOfRange {
                block_id,
                axis,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "时间块 {block_id} 的参数 {axis} 数值 {value:.4} 超出合法区间 [{min:.2}, {max:.2}]"
                )
            }
            Self::BlockTimeRangeInvalid {
                block_id,
                rtime_ns,
                duration_ns,
            } => {
                write!(
                    f,
                    "时间块 {block_id} 的时间区间非法：起点 {rtime_ns} 纳秒，时长 {duration_ns} 纳秒"
                )
            }
            Self::BlockTimelineNotSorted {
                channel_id,
                previous_block_id,
                current_block_id,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的时间块未按起始时间升序排列：{current_block_id} 早于前驱块 {previous_block_id}"
                )
            }
            Self::BlockTimelineOverlap {
                channel_id,
                first_block_id,
                second_block_id,
                overlap_start_ns,
                overlap_end_ns,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的时间块 {first_block_id} 与 {second_block_id} 在 [{overlap_start_ns}, {overlap_end_ns}] 纳秒区间发生重叠"
                )
            }
            Self::BlockJumpPositionViolation {
                channel_id,
                block_id,
                interpolation_ns,
                duration_ns,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的时间块 {block_id} 跳跃插值时长 {interpolation_ns} 纳秒超过块总时长 {duration_ns} 纳秒"
                )
            }
            Self::MixedCoordinateSystem {
                channel_id,
                block_id,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的时间块 {block_id} 与同通道其他块混用了极坐标和笛卡尔坐标系"
                )
            }
            Self::ChannelBudgetExceeded {
                bed_channels,
                object_channels,
                other_channels,
                total_channels,
                max_channels,
            } => {
                write!(
                    f,
                    "空间音频通道预算超限：声床 {bed_channels} 轨 + 对象 {object_channels} 轨 + 其他 {other_channels} 轨 = 总计 {total_channels} 轨，超过上限 {max_channels} 轨"
                )
            }
            Self::BedLayoutChannelMismatch {
                pack_id,
                layout_label,
                expected_channels,
                actual_channels,
            } => {
                write!(
                    f,
                    "声床包 {pack_id} 声明布局 {layout_label} 需 {expected_channels} 声道，实际配置为 {actual_channels} 声道"
                )
            }
            Self::BedSpeakerLabelDuplicate {
                pack_id,
                speaker_label,
            } => {
                write!(f, "声床包 {pack_id} 中存在重复扬声器标签 {speaker_label}")
            }
            Self::BedSpeakerLabelMissing {
                pack_id,
                speaker_label,
            } => {
                write!(f, "声床包 {pack_id} 缺少必需的扬声器标签 {speaker_label}")
            }
            Self::LoudnessOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "响度字段 {field} 数值 {value:.2} 超出合法区间 [{min:.2}, {max:.2}]"
                )
            }
            Self::LoudnessInconsistency { owner_id, detail } => {
                write!(f, "实体 {owner_id} 的响度元数据存在一致性冲突：{detail}")
            }
        }
    }
}

impl Error for AdmBwfSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdmTypeDefinition {
    DirectSpeakers,
    Matrix,
    Objects,
    Hoa,
    Binaural,
}

impl AdmTypeDefinition {
    pub fn type_code(self) -> u16 {
        match self {
            Self::DirectSpeakers => 0x0001,
            Self::Matrix => 0x0002,
            Self::Objects => 0x0003,
            Self::Hoa => 0x0004,
            Self::Binaural => 0x0005,
        }
    }

    pub fn from_type_code(id: &str, code: u16) -> Result<Self, AdmBwfSpecError> {
        match code {
            0x0001 => Ok(Self::DirectSpeakers),
            0x0002 => Ok(Self::Matrix),
            0x0003 => Ok(Self::Objects),
            0x0004 => Ok(Self::Hoa),
            0x0005 => Ok(Self::Binaural),
            _ => Err(AdmBwfSpecError::InvalidChannelTypeDefinition {
                id: id.to_string(),
                type_code: code,
            }),
        }
    }

    pub fn type_label(self) -> &'static str {
        match self {
            Self::DirectSpeakers => "DirectSpeakers",
            Self::Matrix => "Matrix",
            Self::Objects => "Objects",
            Self::Hoa => "HOA",
            Self::Binaural => "Binaural",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayout {
    Stereo20,
    Surround51,
    Atmos512,
    Atmos514,
    Atmos712,
    Atmos714,
}

impl BedLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0",
            Self::Surround51 => "5.1",
            Self::Atmos512 => "5.1.2",
            Self::Atmos514 => "5.1.4",
            Self::Atmos712 => "7.1.2",
            Self::Atmos714 => "7.1.4",
        }
    }

    pub fn expected_speakers(self) -> &'static [&'static str] {
        match self {
            Self::Stereo20 => &["L", "R"],
            Self::Surround51 => &["L", "R", "C", "LFE", "Ls", "Rs"],
            Self::Atmos512 => &["L", "R", "C", "LFE", "Ls", "Rs", "Ltf", "Rtf"],
            Self::Atmos514 => &["L", "R", "C", "LFE", "Ls", "Rs", "Ltf", "Rtf", "Ltr", "Rtr"],
            Self::Atmos712 => &[
                "L", "R", "C", "LFE", "Lss", "Rss", "Lrs", "Rrs", "Ltf", "Rtf",
            ],
            Self::Atmos714 => &[
                "L", "R", "C", "LFE", "Lss", "Rss", "Lrs", "Rrs", "Ltf", "Rtf", "Ltr", "Rtr",
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.expected_speakers().len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolarPosition {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BlockPosition {
    Polar(PolarPosition),
    Cartesian(CartesianPosition),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockFormat {
    pub id: String,
    pub rtime_ns: u64,
    pub duration_ns: u64,
    pub position: BlockPosition,
    pub gain_linear: f64,
    pub jump_position: bool,
    pub interpolation_length_ns: Option<u64>,
    pub zone_exclusion: bool,
    pub object_divergence: f64,
}

impl AudioBlockFormat {
    pub fn end_ns(&self) -> Result<u64, AdmBwfSpecError> {
        self.rtime_ns.checked_add(self.duration_ns).ok_or_else(|| {
            AdmBwfSpecError::BlockTimeRangeInvalid {
                block_id: self.id.clone(),
                rtime_ns: self.rtime_ns,
                duration_ns: self.duration_ns,
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterpolatedBlockState {
    pub block_id: String,
    pub sample_time_ns: u64,
    pub position: BlockPosition,
    pub gain_linear: f64,
    pub object_divergence: f64,
    pub jumped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineAuditReport {
    pub channel_id: String,
    pub block_count: usize,
    pub jump_block_count: usize,
    pub gap_count: usize,
    pub total_span_ns: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMetadata {
    pub integrated_lufs: f64,
    pub loudness_range_lu: Option<f64>,
    pub max_true_peak_dbtp: Option<f64>,
    pub max_momentary_lufs: Option<f64>,
    pub max_short_term_lufs: Option<f64>,
    pub dialogue_lufs: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoudnessDeliveryProfile {
    ItuBs2076General,
    DolbyAtmosHome,
    BroadcastEbuR128,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessAuditSummary {
    pub profile: LoudnessDeliveryProfile,
    pub checked_programmes: usize,
    pub checked_contents: usize,
    pub max_observed_integrated_lufs: Option<f64>,
    pub max_observed_true_peak_dbtp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioProgramme {
    pub id: String,
    pub name: String,
    pub language: String,
    pub start_ns: u64,
    pub end_ns: u64,
    pub loudness: Option<LoudnessMetadata>,
    pub content_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioContent {
    pub id: String,
    pub name: String,
    pub language: String,
    pub loudness: Option<LoudnessMetadata>,
    pub object_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioObject {
    pub id: String,
    pub name: String,
    pub start_ns: u64,
    pub duration_ns: Option<u64>,
    pub gain_db: f64,
    pub mute: bool,
    pub interact: bool,
    pub pack_format_ids: Vec<String>,
    pub track_uid_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioPackFormat {
    pub id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub bed_layout: Option<BedLayout>,
    pub channel_format_ids: Vec<String>,
    pub sub_pack_format_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioChannelFormat {
    pub id: String,
    pub name: String,
    pub type_definition: AdmTypeDefinition,
    pub speaker_label: Option<String>,
    pub blocks: Vec<AudioBlockFormat>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioStreamFormat {
    pub id: String,
    pub name: String,
    pub format_label: String,
    pub channel_format_id: Option<String>,
    pub pack_format_id: Option<String>,
    pub track_format_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioTrackFormat {
    pub id: String,
    pub name: String,
    pub format_label: String,
    pub stream_format_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioTrackUid {
    pub id: String,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub track_format_id: String,
    pub pack_format_id: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdmDocument {
    pub programmes: BTreeMap<String, AudioProgramme>,
    pub contents: BTreeMap<String, AudioContent>,
    pub objects: BTreeMap<String, AudioObject>,
    pub pack_formats: BTreeMap<String, AudioPackFormat>,
    pub channel_formats: BTreeMap<String, AudioChannelFormat>,
    pub stream_formats: BTreeMap<String, AudioStreamFormat>,
    pub track_formats: BTreeMap<String, AudioTrackFormat>,
    pub track_uids: BTreeMap<String, AudioTrackUid>,
}

impl AdmDocument {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_programme(&mut self, item: AudioProgramme) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioProgramme", &item.id, "APR_")?;
        if self.programmes.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioProgramme",
                id: item.id,
            });
        }
        self.programmes.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_content(&mut self, item: AudioContent) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioContent", &item.id, "ACO_")?;
        if self.contents.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioContent",
                id: item.id,
            });
        }
        self.contents.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_object(&mut self, item: AudioObject) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioObject", &item.id, "AO_")?;
        if self.objects.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioObject",
                id: item.id,
            });
        }
        self.objects.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_pack_format(&mut self, item: AudioPackFormat) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioPackFormat", &item.id, "AP_")?;
        if self.pack_formats.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioPackFormat",
                id: item.id,
            });
        }
        self.pack_formats.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_channel_format(
        &mut self,
        item: AudioChannelFormat,
    ) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioChannelFormat", &item.id, "AC_")?;
        if self.channel_formats.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioChannelFormat",
                id: item.id,
            });
        }
        self.channel_formats.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_stream_format(&mut self, item: AudioStreamFormat) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioStreamFormat", &item.id, "AS_")?;
        if self.stream_formats.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioStreamFormat",
                id: item.id,
            });
        }
        self.stream_formats.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_track_format(&mut self, item: AudioTrackFormat) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioTrackFormat", &item.id, "AT_")?;
        if self.track_formats.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioTrackFormat",
                id: item.id,
            });
        }
        self.track_formats.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn insert_track_uid(&mut self, item: AudioTrackUid) -> Result<(), AdmBwfSpecError> {
        validate_id_prefix("audioTrackUID", &item.id, "ATU_")?;
        if self.track_uids.contains_key(&item.id) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioTrackUID",
                id: item.id,
            });
        }
        self.track_uids.insert(item.id.clone(), item);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaRecord {
    pub track_index: u16,
    pub uid: String,
    pub track_ref: String,
    pub pack_ref: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaChunk {
    pub num_tracks: u16,
    pub records: Vec<ChnaRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelBudgetSummary {
    pub bed_pack_count: usize,
    pub bed_channels: usize,
    pub object_channels: usize,
    pub other_channels: usize,
    pub total_channels: usize,
    pub max_channels: usize,
    pub remaining_channels: usize,
    pub bed_layouts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlCanonicalSummary {
    pub programme_count: usize,
    pub content_count: usize,
    pub object_count: usize,
    pub pack_format_count: usize,
    pub channel_format_count: usize,
    pub stream_format_count: usize,
    pub track_format_count: usize,
    pub track_uid_count: usize,
    pub total_block_formats: usize,
    pub canonical_axml: String,
    pub fnv1a_64_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmBwfValidationReport {
    pub channel_budget: ChannelBudgetSummary,
    pub loudness_audit: LoudnessAuditSummary,
    pub timeline_audits: Vec<TimelineAuditReport>,
    pub axml_summary: AxmlCanonicalSummary,
}

fn validate_id_prefix(
    entity: &'static str,
    id: &str,
    expected_prefix: &'static str,
) -> Result<(), AdmBwfSpecError> {
    if id.is_empty() {
        return Err(AdmBwfSpecError::EmptyIdentifier { entity });
    }
    if !id.starts_with(expected_prefix) || id.len() <= expected_prefix.len() {
        return Err(AdmBwfSpecError::InvalidIdentifierFormat {
            entity,
            id: id.to_string(),
            expected_prefix,
        });
    }
    let suffix = &id[expected_prefix.len()..];
    if !suffix.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_') {
        return Err(AdmBwfSpecError::InvalidIdentifierFormat {
            entity,
            id: id.to_string(),
            expected_prefix,
        });
    }
    Ok(())
}

fn check_finite(context: &'static str, value: f64) -> Result<(), AdmBwfSpecError> {
    if !value.is_finite() {
        return Err(AdmBwfSpecError::NonFiniteFloat { context });
    }
    Ok(())
}

fn check_block_axis(
    block_id: &str,
    axis: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AdmBwfSpecError> {
    check_finite(axis, value)?;
    if value < min || value > max {
        return Err(AdmBwfSpecError::CoordinateOutOfRange {
            block_id: block_id.to_string(),
            axis,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn polar_to_cartesian(polar: PolarPosition) -> Result<CartesianPosition, AdmBwfSpecError> {
    check_block_axis("polar", "azimuth_deg", polar.azimuth_deg, -180.0, 180.0)?;
    check_block_axis("polar", "elevation_deg", polar.elevation_deg, -90.0, 90.0)?;
    check_block_axis("polar", "distance", polar.distance, 0.0, 1.0)?;

    let az = polar.azimuth_deg.to_radians();
    let el = polar.elevation_deg.to_radians();
    let cos_el = el.cos();

    Ok(CartesianPosition {
        x: -polar.distance * az.sin() * cos_el,
        y: polar.distance * az.cos() * cos_el,
        z: polar.distance * el.sin(),
    })
}

pub fn cartesian_to_polar(cart: CartesianPosition) -> Result<PolarPosition, AdmBwfSpecError> {
    check_block_axis("cartesian", "x", cart.x, -1.0, 1.0)?;
    check_block_axis("cartesian", "y", cart.y, -1.0, 1.0)?;
    check_block_axis("cartesian", "z", cart.z, -1.0, 1.0)?;

    let distance = (cart.x * cart.x + cart.y * cart.y + cart.z * cart.z).sqrt();
    if distance <= 1e-12 {
        return Ok(PolarPosition {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance: 0.0,
        });
    }

    let clamped_distance = distance.min(1.0);
    let elevation_deg = (cart.z / distance).clamp(-1.0, 1.0).asin().to_degrees();
    let horizontal = (cart.x * cart.x + cart.y * cart.y).sqrt();
    let azimuth_deg = if horizontal <= 1e-12 {
        0.0
    } else {
        (-cart.x).atan2(cart.y).to_degrees()
    };

    Ok(PolarPosition {
        azimuth_deg,
        elevation_deg,
        distance: clamped_distance,
    })
}

pub fn encode_chna_chunk(chunk: &ChnaChunk) -> Result<Vec<u8>, AdmBwfSpecError> {
    if chunk.num_tracks == 0 || usize::from(chunk.num_tracks) > MAX_ADM_TRACKS_LIMIT {
        return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
            track_index: chunk.num_tracks,
            max_tracks: MAX_ADM_TRACKS_LIMIT as u16,
        });
    }
    let num_uids =
        u16::try_from(chunk.records.len()).map_err(|_| AdmBwfSpecError::ChnaUidCountMismatch {
            header_num_uids: u16::MAX,
            records_len: chunk.records.len(),
        })?;

    let total_bytes = CHNA_HEADER_BYTES + chunk.records.len() * CHNA_RECORD_BYTES;
    let mut out = Vec::with_capacity(total_bytes);
    out.extend_from_slice(&chunk.num_tracks.to_le_bytes());
    out.extend_from_slice(&num_uids.to_le_bytes());

    for (idx, rec) in chunk.records.iter().enumerate() {
        if rec.track_index == 0 || rec.track_index > chunk.num_tracks {
            return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
                track_index: rec.track_index,
                max_tracks: chunk.num_tracks,
            });
        }
        out.extend_from_slice(&rec.track_index.to_le_bytes());
        write_fixed_ascii(&mut out, &rec.uid, CHNA_UID_BYTES, "uid", idx)?;
        write_fixed_ascii(
            &mut out,
            &rec.track_ref,
            CHNA_TRACK_REF_BYTES,
            "track_ref",
            idx,
        )?;
        write_fixed_ascii(
            &mut out,
            &rec.pack_ref,
            CHNA_PACK_REF_BYTES,
            "pack_ref",
            idx,
        )?;
        out.push(0x00);
    }

    Ok(out)
}

fn write_fixed_ascii(
    out: &mut Vec<u8>,
    value: &str,
    width: usize,
    field: &'static str,
    record_index: usize,
) -> Result<(), AdmBwfSpecError> {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > width {
        return Err(AdmBwfSpecError::ChnaAsciiFieldInvalid {
            field,
            record_index,
        });
    }
    if !bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
        return Err(AdmBwfSpecError::ChnaAsciiFieldInvalid {
            field,
            record_index,
        });
    }
    out.extend_from_slice(bytes);
    for _ in bytes.len()..width {
        out.push(0x00);
    }
    Ok(())
}

pub fn decode_chna_chunk(bytes: &[u8]) -> Result<ChnaChunk, AdmBwfSpecError> {
    if bytes.len() < CHNA_HEADER_BYTES {
        return Err(AdmBwfSpecError::ChnaChunkTooShort {
            actual_bytes: bytes.len(),
            expected_min_bytes: CHNA_HEADER_BYTES,
        });
    }
    let num_tracks = u16::from_le_bytes([bytes[0], bytes[1]]);
    let num_uids = u16::from_le_bytes([bytes[2], bytes[3]]);

    if num_tracks == 0 || usize::from(num_tracks) > MAX_ADM_TRACKS_LIMIT {
        return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
            track_index: num_tracks,
            max_tracks: MAX_ADM_TRACKS_LIMIT as u16,
        });
    }

    let expected_bytes = CHNA_HEADER_BYTES + usize::from(num_uids) * CHNA_RECORD_BYTES;
    if bytes.len() != expected_bytes {
        return Err(AdmBwfSpecError::ChnaChunkLengthMismatch {
            declared_uids: num_uids,
            actual_bytes: bytes.len(),
            expected_bytes,
        });
    }

    let mut records = Vec::with_capacity(usize::from(num_uids));
    for idx in 0..usize::from(num_uids) {
        let offset = CHNA_HEADER_BYTES + idx * CHNA_RECORD_BYTES;
        let rec_slice = &bytes[offset..offset + CHNA_RECORD_BYTES];
        let track_index = u16::from_le_bytes([rec_slice[0], rec_slice[1]]);
        if track_index == 0 || track_index > num_tracks {
            return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
                track_index,
                max_tracks: num_tracks,
            });
        }
        let uid = read_fixed_ascii(&rec_slice[2..14], "uid", idx)?;
        let track_ref = read_fixed_ascii(&rec_slice[14..28], "track_ref", idx)?;
        let pack_ref = read_fixed_ascii(&rec_slice[28..39], "pack_ref", idx)?;
        let pad = rec_slice[39];
        if pad != 0x00 {
            return Err(AdmBwfSpecError::ChnaPadByteNonZero {
                record_index: idx,
                actual_pad: pad,
            });
        }
        records.push(ChnaRecord {
            track_index,
            uid,
            track_ref,
            pack_ref,
        });
    }

    if records.len() != usize::from(num_uids) {
        return Err(AdmBwfSpecError::ChnaUidCountMismatch {
            header_num_uids: num_uids,
            records_len: records.len(),
        });
    }

    Ok(ChnaChunk {
        num_tracks,
        records,
    })
}

fn read_fixed_ascii(
    slice: &[u8],
    field: &'static str,
    record_index: usize,
) -> Result<String, AdmBwfSpecError> {
    let mut end = slice.len();
    for (i, &b) in slice.iter().enumerate() {
        if b == 0x00 {
            end = i;
            break;
        }
    }
    if end == 0 {
        return Err(AdmBwfSpecError::ChnaAsciiFieldInvalid {
            field,
            record_index,
        });
    }
    if slice[end..].iter().any(|&b| b != 0x00) {
        return Err(AdmBwfSpecError::ChnaAsciiFieldInvalid {
            field,
            record_index,
        });
    }
    let text_bytes = &slice[..end];
    if !text_bytes.iter().all(|b| (0x20..=0x7E).contains(b)) {
        return Err(AdmBwfSpecError::ChnaAsciiFieldInvalid {
            field,
            record_index,
        });
    }
    String::from_utf8(text_bytes.to_vec()).map_err(|_| AdmBwfSpecError::ChnaAsciiFieldInvalid {
        field,
        record_index,
    })
}

pub fn validate_adm_hierarchy(doc: &AdmDocument) -> Result<(), AdmBwfSpecError> {
    for (id, prog) in &doc.programmes {
        validate_id_prefix("audioProgramme", id, "APR_")?;
        if prog.end_ns < prog.start_ns {
            return Err(AdmBwfSpecError::BlockTimeRangeInvalid {
                block_id: id.clone(),
                rtime_ns: prog.start_ns,
                duration_ns: 0,
            });
        }
        for content_id in &prog.content_ids {
            if !doc.contents.contains_key(content_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioProgramme",
                    source_id: id.clone(),
                    target_entity: "audioContent",
                    target_id: content_id.clone(),
                });
            }
        }
    }

    for (id, content) in &doc.contents {
        validate_id_prefix("audioContent", id, "ACO_")?;
        for object_id in &content.object_ids {
            if !doc.objects.contains_key(object_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioContent",
                    source_id: id.clone(),
                    target_entity: "audioObject",
                    target_id: object_id.clone(),
                });
            }
        }
    }

    for (id, obj) in &doc.objects {
        validate_id_prefix("audioObject", id, "AO_")?;
        check_finite("audioObject.gain_db", obj.gain_db)?;
        for pack_id in &obj.pack_format_ids {
            if !doc.pack_formats.contains_key(pack_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioObject",
                    source_id: id.clone(),
                    target_entity: "audioPackFormat",
                    target_id: pack_id.clone(),
                });
            }
        }
        for uid_id in &obj.track_uid_ids {
            if !doc.track_uids.contains_key(uid_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioObject",
                    source_id: id.clone(),
                    target_entity: "audioTrackUID",
                    target_id: uid_id.clone(),
                });
            }
        }
    }

    for (id, pack) in &doc.pack_formats {
        validate_id_prefix("audioPackFormat", id, "AP_")?;
        for ch_id in &pack.channel_format_ids {
            if !doc.channel_formats.contains_key(ch_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioPackFormat",
                    source_id: id.clone(),
                    target_entity: "audioChannelFormat",
                    target_id: ch_id.clone(),
                });
            }
        }
        for sub_pack_id in &pack.sub_pack_format_ids {
            if !doc.pack_formats.contains_key(sub_pack_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioPackFormat",
                    source_id: id.clone(),
                    target_entity: "audioPackFormat",
                    target_id: sub_pack_id.clone(),
                });
            }
        }
    }

    for id in doc.channel_formats.keys() {
        validate_id_prefix("audioChannelFormat", id, "AC_")?;
    }

    for (id, stream) in &doc.stream_formats {
        validate_id_prefix("audioStreamFormat", id, "AS_")?;
        if let Some(ch_id) = &stream.channel_format_id
            && !doc.channel_formats.contains_key(ch_id)
        {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioStreamFormat",
                source_id: id.clone(),
                target_entity: "audioChannelFormat",
                target_id: ch_id.clone(),
            });
        }
        if let Some(pack_id) = &stream.pack_format_id
            && !doc.pack_formats.contains_key(pack_id)
        {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioStreamFormat",
                source_id: id.clone(),
                target_entity: "audioPackFormat",
                target_id: pack_id.clone(),
            });
        }
        for tf_id in &stream.track_format_ids {
            if !doc.track_formats.contains_key(tf_id) {
                return Err(AdmBwfSpecError::MissingReference {
                    source_entity: "audioStreamFormat",
                    source_id: id.clone(),
                    target_entity: "audioTrackFormat",
                    target_id: tf_id.clone(),
                });
            }
        }
    }

    for (id, track_format) in &doc.track_formats {
        validate_id_prefix("audioTrackFormat", id, "AT_")?;
        if !doc
            .stream_formats
            .contains_key(&track_format.stream_format_id)
        {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioTrackFormat",
                source_id: id.clone(),
                target_entity: "audioStreamFormat",
                target_id: track_format.stream_format_id.clone(),
            });
        }
    }

    for (id, uid) in &doc.track_uids {
        validate_id_prefix("audioTrackUID", id, "ATU_")?;
        if !doc.track_formats.contains_key(&uid.track_format_id) {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioTrackUID",
                source_id: id.clone(),
                target_entity: "audioTrackFormat",
                target_id: uid.track_format_id.clone(),
            });
        }
        if !doc.pack_formats.contains_key(&uid.pack_format_id) {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioTrackUID",
                source_id: id.clone(),
                target_entity: "audioPackFormat",
                target_id: uid.pack_format_id.clone(),
            });
        }
    }

    Ok(())
}

pub fn validate_chna_against_adm(
    chna: &ChnaChunk,
    doc: &AdmDocument,
) -> Result<(), AdmBwfSpecError> {
    if chna.num_tracks == 0 || usize::from(chna.num_tracks) > MAX_ADM_TRACKS_LIMIT {
        return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
            track_index: chna.num_tracks,
            max_tracks: MAX_ADM_TRACKS_LIMIT as u16,
        });
    }

    for (idx, rec) in chna.records.iter().enumerate() {
        if rec.track_index == 0 || rec.track_index > chna.num_tracks {
            return Err(AdmBwfSpecError::ChnaTrackIndexOutOfRange {
                track_index: rec.track_index,
                max_tracks: chna.num_tracks,
            });
        }
        let Some(uid_entity) = doc.track_uids.get(&rec.uid) else {
            return Err(AdmBwfSpecError::ChnaOrphanReference {
                record_index: idx,
                detail: format!("未找到对应的 audioTrackUID({})", rec.uid),
            });
        };
        if !doc.track_formats.contains_key(&rec.track_ref) {
            return Err(AdmBwfSpecError::ChnaOrphanReference {
                record_index: idx,
                detail: format!("未找到对应的 audioTrackFormat({})", rec.track_ref),
            });
        }
        if !doc.pack_formats.contains_key(&rec.pack_ref) {
            return Err(AdmBwfSpecError::ChnaOrphanReference {
                record_index: idx,
                detail: format!("未找到对应的 audioPackFormat({})", rec.pack_ref),
            });
        }
        if uid_entity.track_format_id != rec.track_ref {
            return Err(AdmBwfSpecError::ChnaOrphanReference {
                record_index: idx,
                detail: format!(
                    "audioTrackUID({}) 绑定的 trackFormat 为 {}，与 chna 记录的 {} 冲突",
                    rec.uid, uid_entity.track_format_id, rec.track_ref
                ),
            });
        }
        if uid_entity.pack_format_id != rec.pack_ref {
            return Err(AdmBwfSpecError::ChnaOrphanReference {
                record_index: idx,
                detail: format!(
                    "audioTrackUID({}) 绑定的 packFormat 为 {}，与 chna 记录的 {} 冲突",
                    rec.uid, uid_entity.pack_format_id, rec.pack_ref
                ),
            });
        }
    }

    Ok(())
}

fn validate_block_fields(block: &AudioBlockFormat) -> Result<(), AdmBwfSpecError> {
    validate_id_prefix("audioBlockFormat", &block.id, "AB_")?;
    let _ = block.end_ns()?;
    match block.position {
        BlockPosition::Polar(polar) => {
            check_block_axis(&block.id, "azimuth_deg", polar.azimuth_deg, -180.0, 180.0)?;
            check_block_axis(&block.id, "elevation_deg", polar.elevation_deg, -90.0, 90.0)?;
            check_block_axis(&block.id, "distance", polar.distance, 0.0, 1.0)?;
        }
        BlockPosition::Cartesian(cart) => {
            check_block_axis(&block.id, "x", cart.x, -1.0, 1.0)?;
            check_block_axis(&block.id, "y", cart.y, -1.0, 1.0)?;
            check_block_axis(&block.id, "z", cart.z, -1.0, 1.0)?;
        }
    }
    check_block_axis(&block.id, "gain_linear", block.gain_linear, 0.0, 4.0)?;
    check_block_axis(
        &block.id,
        "object_divergence",
        block.object_divergence,
        0.0,
        1.0,
    )?;
    Ok(())
}

pub fn validate_channel_timeline(
    channel: &AudioChannelFormat,
) -> Result<TimelineAuditReport, AdmBwfSpecError> {
    let mut seen_ids = BTreeSet::new();
    let mut expected_polar: Option<bool> = None;
    let mut prev_block: Option<(&AudioBlockFormat, u64)> = None;
    let mut jump_block_count = 0usize;
    let mut gap_count = 0usize;
    let mut min_start = u64::MAX;
    let mut max_end = 0u64;

    for block in &channel.blocks {
        validate_block_fields(block)?;
        if !seen_ids.insert(block.id.clone()) {
            return Err(AdmBwfSpecError::DuplicateIdentifier {
                entity: "audioBlockFormat",
                id: block.id.clone(),
            });
        }

        let is_polar = matches!(block.position, BlockPosition::Polar(_));
        if let Some(first_polar) = expected_polar {
            if first_polar != is_polar {
                return Err(AdmBwfSpecError::MixedCoordinateSystem {
                    channel_id: channel.id.clone(),
                    block_id: block.id.clone(),
                });
            }
        } else {
            expected_polar = Some(is_polar);
        }

        if block.jump_position {
            jump_block_count += 1;
            if let Some(interp_ns) = block.interpolation_length_ns
                && interp_ns > block.duration_ns
            {
                return Err(AdmBwfSpecError::BlockJumpPositionViolation {
                    channel_id: channel.id.clone(),
                    block_id: block.id.clone(),
                    interpolation_ns: interp_ns,
                    duration_ns: block.duration_ns,
                });
            }
        }

        let end_ns = block.end_ns()?;
        if let Some((prev, prev_end_ns)) = prev_block {
            if block.rtime_ns < prev.rtime_ns {
                return Err(AdmBwfSpecError::BlockTimelineNotSorted {
                    channel_id: channel.id.clone(),
                    previous_block_id: prev.id.clone(),
                    current_block_id: block.id.clone(),
                });
            }
            if block.rtime_ns < prev_end_ns {
                return Err(AdmBwfSpecError::BlockTimelineOverlap {
                    channel_id: channel.id.clone(),
                    first_block_id: prev.id.clone(),
                    second_block_id: block.id.clone(),
                    overlap_start_ns: block.rtime_ns,
                    overlap_end_ns: prev_end_ns.min(end_ns),
                });
            }
            if block.rtime_ns > prev_end_ns {
                gap_count += 1;
            }
        }

        min_start = min_start.min(block.rtime_ns);
        max_end = max_end.max(end_ns);
        prev_block = Some((block, end_ns));
    }

    let total_span_ns = if channel.blocks.is_empty() {
        0
    } else {
        max_end.saturating_sub(min_start)
    };

    Ok(TimelineAuditReport {
        channel_id: channel.id.clone(),
        block_count: channel.blocks.len(),
        jump_block_count,
        gap_count,
        total_span_ns,
    })
}

fn interpolate_azimuth_deg(start_deg: f64, end_deg: f64, t: f64) -> f64 {
    let mut delta = (end_deg - start_deg) % 360.0;
    if delta > 180.0 {
        delta -= 360.0;
    } else if delta < -180.0 {
        delta += 360.0;
    }
    let mut value = start_deg + delta * t;
    while value > 180.0 {
        value -= 360.0;
    }
    while value < -180.0 {
        value += 360.0;
    }
    value
}

fn interpolate_position(prev: BlockPosition, curr: BlockPosition, t: f64) -> BlockPosition {
    match (prev, curr) {
        (BlockPosition::Polar(a), BlockPosition::Polar(b)) => BlockPosition::Polar(PolarPosition {
            azimuth_deg: interpolate_azimuth_deg(a.azimuth_deg, b.azimuth_deg, t),
            elevation_deg: a.elevation_deg + (b.elevation_deg - a.elevation_deg) * t,
            distance: a.distance + (b.distance - a.distance) * t,
        }),
        (BlockPosition::Cartesian(a), BlockPosition::Cartesian(b)) => {
            BlockPosition::Cartesian(CartesianPosition {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
                z: a.z + (b.z - a.z) * t,
            })
        }
        (_, target) => target,
    }
}

pub fn interpolate_block_position(
    channel: &AudioChannelFormat,
    sample_time_ns: u64,
) -> Result<Option<InterpolatedBlockState>, AdmBwfSpecError> {
    let _ = validate_channel_timeline(channel)?;

    for (idx, block) in channel.blocks.iter().enumerate() {
        let end_ns = block.end_ns()?;
        let in_block = if block.duration_ns == 0 {
            sample_time_ns == block.rtime_ns
        } else {
            sample_time_ns >= block.rtime_ns && sample_time_ns <= end_ns
        };
        if !in_block {
            continue;
        }

        let elapsed_ns = sample_time_ns.saturating_sub(block.rtime_ns);
        let prev = if idx > 0 {
            Some(&channel.blocks[idx - 1])
        } else {
            None
        };

        let (factor, jumped) = if let Some(_prev_block) = prev {
            if block.jump_position {
                match block.interpolation_length_ns {
                    None | Some(0) => (1.0, true),
                    Some(interp_len) => {
                        if elapsed_ns >= interp_len {
                            (1.0, false)
                        } else {
                            (elapsed_ns as f64 / interp_len as f64, false)
                        }
                    }
                }
            } else if block.duration_ns == 0 {
                (1.0, false)
            } else {
                (elapsed_ns as f64 / block.duration_ns as f64, false)
            }
        } else {
            (
                1.0,
                block.jump_position && block.interpolation_length_ns.unwrap_or(0) == 0,
            )
        };

        let (position, gain_linear, object_divergence) = if let Some(prev_block) = prev {
            (
                interpolate_position(prev_block.position, block.position, factor),
                prev_block.gain_linear + (block.gain_linear - prev_block.gain_linear) * factor,
                prev_block.object_divergence
                    + (block.object_divergence - prev_block.object_divergence) * factor,
            )
        } else {
            (block.position, block.gain_linear, block.object_divergence)
        };

        return Ok(Some(InterpolatedBlockState {
            block_id: block.id.clone(),
            sample_time_ns,
            position,
            gain_linear,
            object_divergence,
            jumped,
        }));
    }

    Ok(None)
}

pub fn validate_routing_and_channel_budget(
    doc: &AdmDocument,
    max_tracks: usize,
) -> Result<ChannelBudgetSummary, AdmBwfSpecError> {
    let mut bed_pack_count = 0usize;
    let mut bed_layouts = Vec::new();

    for (pack_id, pack) in &doc.pack_formats {
        if let Some(layout) = pack.bed_layout {
            bed_pack_count += 1;
            bed_layouts.push(format!("{}:{}", pack_id, layout.label()));
            let expected_speakers = layout.expected_speakers();
            if pack.channel_format_ids.len() != expected_speakers.len() {
                return Err(AdmBwfSpecError::BedLayoutChannelMismatch {
                    pack_id: pack_id.clone(),
                    layout_label: layout.label(),
                    expected_channels: expected_speakers.len(),
                    actual_channels: pack.channel_format_ids.len(),
                });
            }

            let mut seen_speakers = BTreeSet::new();
            for ch_id in &pack.channel_format_ids {
                let Some(channel) = doc.channel_formats.get(ch_id) else {
                    return Err(AdmBwfSpecError::MissingReference {
                        source_entity: "audioPackFormat",
                        source_id: pack_id.clone(),
                        target_entity: "audioChannelFormat",
                        target_id: ch_id.clone(),
                    });
                };
                if let Some(label) = &channel.speaker_label {
                    if !seen_speakers.insert(label.clone()) {
                        return Err(AdmBwfSpecError::BedSpeakerLabelDuplicate {
                            pack_id: pack_id.clone(),
                            speaker_label: label.clone(),
                        });
                    }
                }
            }

            for &required in expected_speakers {
                if !seen_speakers.contains(required) {
                    return Err(AdmBwfSpecError::BedSpeakerLabelMissing {
                        pack_id: pack_id.clone(),
                        speaker_label: required.to_string(),
                    });
                }
            }
        }
    }

    let mut bed_channels = 0usize;
    let mut object_channels = 0usize;
    let mut other_channels = 0usize;

    for uid in doc.track_uids.values() {
        let Some(pack) = doc.pack_formats.get(&uid.pack_format_id) else {
            return Err(AdmBwfSpecError::MissingReference {
                source_entity: "audioTrackUID",
                source_id: uid.id.clone(),
                target_entity: "audioPackFormat",
                target_id: uid.pack_format_id.clone(),
            });
        };
        match pack.type_definition {
            AdmTypeDefinition::DirectSpeakers => bed_channels += 1,
            AdmTypeDefinition::Objects => object_channels += 1,
            AdmTypeDefinition::Matrix | AdmTypeDefinition::Hoa | AdmTypeDefinition::Binaural => {
                other_channels += 1
            }
        }
    }

    let total_channels = bed_channels + object_channels + other_channels;
    if total_channels > max_tracks {
        return Err(AdmBwfSpecError::ChannelBudgetExceeded {
            bed_channels,
            object_channels,
            other_channels,
            total_channels,
            max_channels: max_tracks,
        });
    }

    Ok(ChannelBudgetSummary {
        bed_pack_count,
        bed_channels,
        object_channels,
        other_channels,
        total_channels,
        max_channels: max_tracks,
        remaining_channels: max_tracks.saturating_sub(total_channels),
        bed_layouts,
    })
}

fn validate_single_loudness(
    owner_id: &str,
    meta: &LoudnessMetadata,
    profile: LoudnessDeliveryProfile,
) -> Result<(), AdmBwfSpecError> {
    check_loudness_range("integrated_lufs", meta.integrated_lufs, -70.0, 0.0)?;
    if let Some(lra) = meta.loudness_range_lu {
        check_loudness_range("loudness_range_lu", lra, 0.0, 60.0)?;
    }
    if let Some(tp) = meta.max_true_peak_dbtp {
        check_loudness_range("max_true_peak_dbtp", tp, -70.0, 12.0)?;
    }
    if let Some(mom) = meta.max_momentary_lufs {
        check_loudness_range("max_momentary_lufs", mom, -70.0, 0.0)?;
    }
    if let Some(st) = meta.max_short_term_lufs {
        check_loudness_range("max_short_term_lufs", st, -70.0, 0.0)?;
    }
    if let Some(dlg) = meta.dialogue_lufs {
        check_loudness_range("dialogue_lufs", dlg, -70.0, 0.0)?;
    }

    if let Some(st) = meta.max_short_term_lufs
        && st + 0.1 < meta.integrated_lufs
    {
        return Err(AdmBwfSpecError::LoudnessInconsistency {
            owner_id: owner_id.to_string(),
            detail: format!(
                "最大短期响度 {:.2} LUFS 不得低于集成响度 {:.2} LUFS",
                st, meta.integrated_lufs
            ),
        });
    }

    if let (Some(mom), Some(st)) = (meta.max_momentary_lufs, meta.max_short_term_lufs)
        && mom + 0.1 < st
    {
        return Err(AdmBwfSpecError::LoudnessInconsistency {
            owner_id: owner_id.to_string(),
            detail: format!(
                "最大瞬时响度 {:.2} LUFS 不得低于最大短期响度 {:.2} LUFS",
                mom, st
            ),
        });
    }

    match profile {
        LoudnessDeliveryProfile::ItuBs2076General => {}
        LoudnessDeliveryProfile::DolbyAtmosHome => {
            if meta.integrated_lufs > -18.0 {
                return Err(AdmBwfSpecError::LoudnessInconsistency {
                    owner_id: owner_id.to_string(),
                    detail: format!(
                        "杜比全景声家庭发行要求集成响度不超过 -18.0 LKFS，当前为 {:.2} LKFS",
                        meta.integrated_lufs
                    ),
                });
            }
            if let Some(tp) = meta.max_true_peak_dbtp
                && tp > -1.0
            {
                return Err(AdmBwfSpecError::LoudnessInconsistency {
                    owner_id: owner_id.to_string(),
                    detail: format!(
                        "杜比全景声家庭发行要求最大真峰值不超过 -1.0 dBTP，当前为 {:.2} dBTP",
                        tp
                    ),
                });
            }
        }
        LoudnessDeliveryProfile::BroadcastEbuR128 => {
            if (meta.integrated_lufs - (-23.0)).abs() > 1.0 {
                return Err(AdmBwfSpecError::LoudnessInconsistency {
                    owner_id: owner_id.to_string(),
                    detail: format!(
                        "广播 EBU R128 规范要求集成响度位于 -23.0 ± 1.0 LUFS，当前为 {:.2} LUFS",
                        meta.integrated_lufs
                    ),
                });
            }
            if let Some(tp) = meta.max_true_peak_dbtp
                && tp > -1.0
            {
                return Err(AdmBwfSpecError::LoudnessInconsistency {
                    owner_id: owner_id.to_string(),
                    detail: format!(
                        "广播 EBU R128 规范要求最大真峰值不超过 -1.0 dBTP，当前为 {:.2} dBTP",
                        tp
                    ),
                });
            }
        }
    }

    Ok(())
}

fn check_loudness_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AdmBwfSpecError> {
    check_finite(field, value)?;
    if value < min || value > max {
        return Err(AdmBwfSpecError::LoudnessOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_loudness_consistency(
    doc: &AdmDocument,
    profile: LoudnessDeliveryProfile,
) -> Result<LoudnessAuditSummary, AdmBwfSpecError> {
    let mut checked_programmes = 0usize;
    let mut checked_contents = 0usize;
    let mut max_integrated: Option<f64> = None;
    let mut max_true_peak: Option<f64> = None;

    for (prog_id, prog) in &doc.programmes {
        if let Some(meta) = &prog.loudness {
            validate_single_loudness(prog_id, meta, profile)?;
            checked_programmes += 1;
            max_integrated = Some(
                max_integrated.map_or(meta.integrated_lufs, |cur| cur.max(meta.integrated_lufs)),
            );
            if let Some(tp) = meta.max_true_peak_dbtp {
                max_true_peak = Some(max_true_peak.map_or(tp, |cur| cur.max(tp)));
            }

            let mut max_content_integrated: Option<f64> = None;
            for cid in &prog.content_ids {
                if let Some(content) = doc.contents.get(cid)
                    && let Some(c_meta) = &content.loudness
                {
                    max_content_integrated = Some(
                        max_content_integrated.map_or(c_meta.integrated_lufs, |cur| {
                            cur.max(c_meta.integrated_lufs)
                        }),
                    );
                }
            }

            if let Some(max_c) = max_content_integrated
                && meta.integrated_lufs + 12.0 < max_c
            {
                return Err(AdmBwfSpecError::LoudnessInconsistency {
                    owner_id: prog_id.clone(),
                    detail: format!(
                        "节目集成响度 {:.2} LUFS 远低于子内容最高集成响度 {:.2} LUFS（差值超过 12.0 LU）",
                        meta.integrated_lufs, max_c
                    ),
                });
            }
        }
    }

    for (content_id, content) in &doc.contents {
        if let Some(meta) = &content.loudness {
            validate_single_loudness(content_id, meta, profile)?;
            checked_contents += 1;
            max_integrated = Some(
                max_integrated.map_or(meta.integrated_lufs, |cur| cur.max(meta.integrated_lufs)),
            );
            if let Some(tp) = meta.max_true_peak_dbtp {
                max_true_peak = Some(max_true_peak.map_or(tp, |cur| cur.max(tp)));
            }
        }
    }

    Ok(LoudnessAuditSummary {
        profile,
        checked_programmes,
        checked_contents,
        max_observed_integrated_lufs: max_integrated,
        max_observed_true_peak_dbtp: max_true_peak,
    })
}

fn escape_xml_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_ns_timecode(ns: u64) -> String {
    let total_secs = ns / 1_000_000_000;
    let frac_ms = (ns % 1_000_000_000) / 10_000;
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{frac_ms:05}")
}

fn compute_fnv1a_64_hex(data: &[u8]) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    format!("{hash:016x}")
}

pub fn build_canonical_axml_summary(
    doc: &AdmDocument,
) -> Result<AxmlCanonicalSummary, AdmBwfSpecError> {
    validate_adm_hierarchy(doc)?;

    let mut xml = String::new();
    xml.push_str(
        "<ebuCoreMain schema=\"ITU-R-BS.2076-2\"><coreMetadata><format><audioFormatExtended>",
    );

    for prog in doc.programmes.values() {
        xml.push_str(&format!(
            "<audioProgramme audioProgrammeID=\"{}\" audioProgrammeName=\"{}\" audioProgrammeLanguage=\"{}\" start=\"{}\" end=\"{}\">",
            escape_xml_attr(&prog.id),
            escape_xml_attr(&prog.name),
            escape_xml_attr(&prog.language),
            format_ns_timecode(prog.start_ns),
            format_ns_timecode(prog.end_ns),
        ));
        if let Some(loudness) = &prog.loudness {
            xml.push_str(&format!(
                "<loudnessMetadata><integratedLoudness>{:.2}</integratedLoudness></loudnessMetadata>",
                loudness.integrated_lufs
            ));
        }
        for cid in &prog.content_ids {
            xml.push_str(&format!(
                "<audioContentIDRef>{}</audioContentIDRef>",
                escape_xml_attr(cid)
            ));
        }
        xml.push_str("</audioProgramme>");
    }

    for content in doc.contents.values() {
        xml.push_str(&format!(
            "<audioContent audioContentID=\"{}\" audioContentName=\"{}\" audioContentLanguage=\"{}\">",
            escape_xml_attr(&content.id),
            escape_xml_attr(&content.name),
            escape_xml_attr(&content.language),
        ));
        for oid in &content.object_ids {
            xml.push_str(&format!(
                "<audioObjectIDRef>{}</audioObjectIDRef>",
                escape_xml_attr(oid)
            ));
        }
        xml.push_str("</audioContent>");
    }

    for obj in doc.objects.values() {
        xml.push_str(&format!(
            "<audioObject audioObjectID=\"{}\" audioObjectName=\"{}\" start=\"{}\" mute=\"{}\" interact=\"{}\">",
            escape_xml_attr(&obj.id),
            escape_xml_attr(&obj.name),
            format_ns_timecode(obj.start_ns),
            if obj.mute { 1 } else { 0 },
            if obj.interact { 1 } else { 0 },
        ));
        for pid in &obj.pack_format_ids {
            xml.push_str(&format!(
                "<audioPackFormatIDRef>{}</audioPackFormatIDRef>",
                escape_xml_attr(pid)
            ));
        }
        for uid in &obj.track_uid_ids {
            xml.push_str(&format!(
                "<audioTrackUIDRef>{}</audioTrackUIDRef>",
                escape_xml_attr(uid)
            ));
        }
        xml.push_str("</audioObject>");
    }

    for pack in doc.pack_formats.values() {
        xml.push_str(&format!(
            "<audioPackFormat audioPackFormatID=\"{}\" audioPackFormatName=\"{}\" typeLabel=\"{:04x}\" typeDefinition=\"{}\">",
            escape_xml_attr(&pack.id),
            escape_xml_attr(&pack.name),
            pack.type_definition.type_code(),
            pack.type_definition.type_label(),
        ));
        for ch_id in &pack.channel_format_ids {
            xml.push_str(&format!(
                "<audioChannelFormatIDRef>{}</audioChannelFormatIDRef>",
                escape_xml_attr(ch_id)
            ));
        }
        xml.push_str("</audioPackFormat>");
    }

    let mut total_block_formats = 0usize;
    for ch in doc.channel_formats.values() {
        total_block_formats += ch.blocks.len();
        xml.push_str(&format!(
            "<audioChannelFormat audioChannelFormatID=\"{}\" audioChannelFormatName=\"{}\" typeLabel=\"{:04x}\" typeDefinition=\"{}\">",
            escape_xml_attr(&ch.id),
            escape_xml_attr(&ch.name),
            ch.type_definition.type_code(),
            ch.type_definition.type_label(),
        ));
        for block in &ch.blocks {
            xml.push_str(&format!(
                "<audioBlockFormat audioBlockFormatID=\"{}\" rtime=\"{}\" duration=\"{}\" jumpPosition=\"{}\">",
                escape_xml_attr(&block.id),
                format_ns_timecode(block.rtime_ns),
                format_ns_timecode(block.duration_ns),
                if block.jump_position { 1 } else { 0 },
            ));
            match block.position {
                BlockPosition::Polar(p) => {
                    xml.push_str(&format!(
                        "<position coordinate=\"azimuth\">{:.3}</position><position coordinate=\"elevation\">{:.3}</position><position coordinate=\"distance\">{:.3}</position>",
                        p.azimuth_deg, p.elevation_deg, p.distance
                    ));
                }
                BlockPosition::Cartesian(c) => {
                    xml.push_str(&format!(
                        "<cartesian>1</cartesian><position coordinate=\"X\">{:.3}</position><position coordinate=\"Y\">{:.3}</position><position coordinate=\"Z\">{:.3}</position>",
                        c.x, c.y, c.z
                    ));
                }
            }
            xml.push_str("</audioBlockFormat>");
        }
        xml.push_str("</audioChannelFormat>");
    }

    for stream in doc.stream_formats.values() {
        xml.push_str(&format!(
            "<audioStreamFormat audioStreamFormatID=\"{}\" audioStreamFormatName=\"{}\" formatLabel=\"{}\"/>",
            escape_xml_attr(&stream.id),
            escape_xml_attr(&stream.name),
            escape_xml_attr(&stream.format_label),
        ));
    }

    for track in doc.track_formats.values() {
        xml.push_str(&format!(
            "<audioTrackFormat audioTrackFormatID=\"{}\" audioTrackFormatName=\"{}\" formatLabel=\"{}\"><audioStreamFormatIDRef>{}</audioStreamFormatIDRef></audioTrackFormat>",
            escape_xml_attr(&track.id),
            escape_xml_attr(&track.name),
            escape_xml_attr(&track.format_label),
            escape_xml_attr(&track.stream_format_id),
        ));
    }

    for uid in doc.track_uids.values() {
        xml.push_str(&format!(
            "<audioTrackUID UID=\"{}\" sampleRate=\"{}\" bitDepth=\"{}\"><audioTrackFormatIDRef>{}</audioTrackFormatIDRef><audioPackFormatIDRef>{}</audioPackFormatIDRef></audioTrackUID>",
            escape_xml_attr(&uid.id),
            uid.sample_rate_hz,
            uid.bit_depth,
            escape_xml_attr(&uid.track_format_id),
            escape_xml_attr(&uid.pack_format_id),
        ));
    }

    xml.push_str("</audioFormatExtended></format></coreMetadata></ebuCoreMain>");
    let fnv1a_64_hex = compute_fnv1a_64_hex(xml.as_bytes());

    Ok(AxmlCanonicalSummary {
        programme_count: doc.programmes.len(),
        content_count: doc.contents.len(),
        object_count: doc.objects.len(),
        pack_format_count: doc.pack_formats.len(),
        channel_format_count: doc.channel_formats.len(),
        stream_format_count: doc.stream_formats.len(),
        track_format_count: doc.track_formats.len(),
        track_uid_count: doc.track_uids.len(),
        total_block_formats,
        canonical_axml: xml,
        fnv1a_64_hex,
    })
}

pub fn validate_adm_bwf_package(
    doc: &AdmDocument,
    chna: &ChnaChunk,
    profile: LoudnessDeliveryProfile,
) -> Result<AdmBwfValidationReport, AdmBwfSpecError> {
    validate_adm_hierarchy(doc)?;
    validate_chna_against_adm(chna, doc)?;

    let mut timeline_audits = Vec::with_capacity(doc.channel_formats.len());
    for channel in doc.channel_formats.values() {
        timeline_audits.push(validate_channel_timeline(channel)?);
    }

    let channel_budget = validate_routing_and_channel_budget(doc, MAX_ADM_TRACKS_LIMIT)?;
    let loudness_audit = validate_loudness_consistency(doc, profile)?;
    let axml_summary = build_canonical_axml_summary(doc)?;

    Ok(AdmBwfValidationReport {
        channel_budget,
        loudness_audit,
        timeline_audits,
        axml_summary,
    })
}
