use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BEXT_FIXED_HEADER_BYTES: usize = 602;
const BEXT_DESCRIPTION_LEN: usize = 256;
const BEXT_ORIGINATOR_LEN: usize = 32;
const BEXT_ORIGINATOR_REF_LEN: usize = 32;
const BEXT_DATE_LEN: usize = 10;
const BEXT_TIME_LEN: usize = 8;
const BEXT_UMID_LEN: usize = 64;
const BEXT_RESERVED_LEN: usize = 180;
const BEXT_LOUDNESS_UNMEASURED: i16 = 0x7FFF;

const CHNA_HEADER_BYTES: usize = 4;
const CHNA_ENTRY_BYTES: usize = 40;
const CHNA_UID_LEN: usize = 12;
const CHNA_TRACK_FORMAT_LEN: usize = 14;
const CHNA_PACK_FORMAT_LEN: usize = 11;

const DS64_FIXED_BYTES: usize = 28;
const DS64_TABLE_ENTRY_BYTES: usize = 12;
const RIFF_U32_SENTINEL: u32 = u32::MAX;
const RIFF_U32_MAX_U64: u64 = u32::MAX as u64;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmBwfError {
    InvalidFieldLength {
        field: &'static str,
        max_len: usize,
        actual_len: usize,
    },
    NonAsciiField {
        field: &'static str,
    },
    InvalidOriginationDate {
        value: String,
    },
    InvalidOriginationTime {
        value: String,
    },
    UnsupportedBextVersion {
        version: u16,
    },
    InvalidBextLoudnessRange {
        field: &'static str,
        value: i16,
    },
    BextLoudnessNotAllowedForVersion {
        version: u16,
    },
    BextUmidNotAllowedForV0,
    BufferTooShort {
        chunk: &'static str,
        min_bytes: usize,
        actual_bytes: usize,
    },
    InvalidChnaLayout {
        detail: String,
    },
    InvalidAdmIdentifier {
        kind: &'static str,
        value: String,
    },
    InvalidDs64Layout {
        detail: String,
    },
    InvalidContainerHeader {
        detail: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimecode {
        detail: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    InvalidAudioFormat {
        detail: String,
    },
}

impl fmt::Display for AdmBwfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFieldLength {
                field,
                max_len,
                actual_len,
            } => write!(
                f,
                "字段 {} 长度超限：最大允许 {} 字节，实际为 {} 字节",
                field, max_len, actual_len
            ),
            Self::NonAsciiField { field } => {
                write!(f, "字段 {} 包含非 ASCII 字符，不符合 BWF 规范", field)
            }
            Self::InvalidOriginationDate { value } => {
                write!(
                    f,
                    "无效的创作日期格式（需为 YYYY-MM-DD 且为合法公历日期）：{}",
                    value
                )
            }
            Self::InvalidOriginationTime { value } => {
                write!(
                    f,
                    "无效的创作时间格式（需为 HH:MM:SS 且在合法范围内）：{}",
                    value
                )
            }
            Self::UnsupportedBextVersion { version } => {
                write!(f, "不支持的 bext 版本号：{}（仅支持 0、1、2）", version)
            }
            Self::InvalidBextLoudnessRange { field, value } => {
                write!(f, "响度参数 {} 数值越界：{}", field, value)
            }
            Self::BextLoudnessNotAllowedForVersion { version } => {
                write!(f, "bext 版本 {} 不允许写入 v2 响度参数", version)
            }
            Self::BextUmidNotAllowedForV0 => {
                write!(f, "bext 版本 0 不允许携带非零 UMID")
            }
            Self::BufferTooShort {
                chunk,
                min_bytes,
                actual_bytes,
            } => write!(
                f,
                "{} 块字节长度不足：至少需要 {} 字节，实际仅有 {} 字节",
                chunk, min_bytes, actual_bytes
            ),
            Self::InvalidChnaLayout { detail } => {
                write!(f, "chna 块结构非法：{}", detail)
            }
            Self::InvalidAdmIdentifier { kind, value } => {
                write!(f, "无效的 ADM {} 标识符：{}", kind, value)
            }
            Self::InvalidDs64Layout { detail } => {
                write!(f, "ds64 块结构非法：{}", detail)
            }
            Self::InvalidContainerHeader { detail } => {
                write!(f, "容器头尺寸配置非法：{}", detail)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{} Hz（必须大于 0）", sample_rate_hz)
            }
            Self::InvalidTimecode { detail } => {
                write!(f, "无效的 SMPTE 时间码：{}", detail)
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算发生溢出：{}", context)
            }
            Self::InvalidAudioFormat { detail } => {
                write!(f, "无效的音频流参数：{}", detail)
            }
        }
    }
}

impl std::error::Error for AdmBwfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BextVersion {
    V0,
    V1,
    V2,
}

impl BextVersion {
    pub fn as_u16(self) -> u16 {
        match self {
            Self::V0 => 0,
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    pub fn from_u16(raw: u16) -> Result<Self, AdmBwfError> {
        match raw {
            0 => Ok(Self::V0),
            1 => Ok(Self::V1),
            2 => Ok(Self::V2),
            other => Err(AdmBwfError::UnsupportedBextVersion { version: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BextLoudnessParams {
    pub loudness_value_lufs_x100: Option<i16>,
    pub loudness_range_lu_x100: Option<i16>,
    pub max_true_peak_dbtp_x100: Option<i16>,
    pub max_momentary_lufs_x100: Option<i16>,
    pub max_short_term_lufs_x100: Option<i16>,
}

impl BextLoudnessParams {
    pub fn is_empty(&self) -> bool {
        self.loudness_value_lufs_x100.is_none()
            && self.loudness_range_lu_x100.is_none()
            && self.max_true_peak_dbtp_x100.is_none()
            && self.max_momentary_lufs_x100.is_none()
            && self.max_short_term_lufs_x100.is_none()
    }

    pub fn validate(&self) -> Result<(), AdmBwfError> {
        if let Some(v) = self.loudness_value_lufs_x100 {
            if !(-9999..=0).contains(&v) {
                return Err(AdmBwfError::InvalidBextLoudnessRange {
                    field: "loudness_value_lufs_x100",
                    value: v,
                });
            }
        }
        if let Some(v) = self.loudness_range_lu_x100 {
            if !(0..=9999).contains(&v) {
                return Err(AdmBwfError::InvalidBextLoudnessRange {
                    field: "loudness_range_lu_x100",
                    value: v,
                });
            }
        }
        if let Some(v) = self.max_true_peak_dbtp_x100 {
            if !(-9999..=1200).contains(&v) {
                return Err(AdmBwfError::InvalidBextLoudnessRange {
                    field: "max_true_peak_dbtp_x100",
                    value: v,
                });
            }
        }
        if let Some(v) = self.max_momentary_lufs_x100 {
            if !(-9999..=0).contains(&v) {
                return Err(AdmBwfError::InvalidBextLoudnessRange {
                    field: "max_momentary_lufs_x100",
                    value: v,
                });
            }
        }
        if let Some(v) = self.max_short_term_lufs_x100 {
            if !(-9999..=0).contains(&v) {
                return Err(AdmBwfError::InvalidBextLoudnessRange {
                    field: "max_short_term_lufs_x100",
                    value: v,
                });
            }
        }
        Ok(())
    }

    fn encode_opt(val: Option<i16>) -> [u8; 2] {
        match val {
            Some(v) => v,
            None => BEXT_LOUDNESS_UNMEASURED,
        }
        .to_le_bytes()
    }

    fn decode_opt(bytes: [u8; 2]) -> Option<i16> {
        let raw = i16::from_le_bytes(bytes);
        if raw == BEXT_LOUDNESS_UNMEASURED {
            None
        } else {
            Some(raw)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BextChunk {
    pub description: String,
    pub originator: String,
    pub originator_reference: String,
    pub origination_date: String,
    pub origination_time: String,
    pub time_reference: u64,
    pub version: BextVersion,
    pub umid: [u8; 64],
    pub loudness: BextLoudnessParams,
    pub coding_history: String,
}

impl BextChunk {
    pub fn time_reference_low(&self) -> u32 {
        (self.time_reference & 0xFFFF_FFFF) as u32
    }

    pub fn time_reference_high(&self) -> u32 {
        (self.time_reference >> 32) as u32
    }

    pub fn validate(&self) -> Result<(), AdmBwfError> {
        validate_ascii_field("description", &self.description, BEXT_DESCRIPTION_LEN)?;
        validate_ascii_field("originator", &self.originator, BEXT_ORIGINATOR_LEN)?;
        validate_ascii_field(
            "originator_reference",
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        )?;
        validate_origination_date(&self.origination_date)?;
        validate_origination_time(&self.origination_time)?;
        if !self.coding_history.is_ascii() {
            return Err(AdmBwfError::NonAsciiField {
                field: "coding_history",
            });
        }
        let has_nonzero_umid = self.umid.iter().any(|&b| b != 0);
        match self.version {
            BextVersion::V0 => {
                if has_nonzero_umid {
                    return Err(AdmBwfError::BextUmidNotAllowedForV0);
                }
                if !self.loudness.is_empty() {
                    return Err(AdmBwfError::BextLoudnessNotAllowedForVersion { version: 0 });
                }
            }
            BextVersion::V1 => {
                if !self.loudness.is_empty() {
                    return Err(AdmBwfError::BextLoudnessNotAllowedForVersion { version: 1 });
                }
            }
            BextVersion::V2 => {
                self.loudness.validate()?;
            }
        }
        Ok(())
    }

    pub fn encode_bext_payload(&self) -> Result<Vec<u8>, AdmBwfError> {
        self.validate()?;
        let mut out = Vec::with_capacity(BEXT_FIXED_HEADER_BYTES + self.coding_history.len());
        push_padded_ascii(&mut out, &self.description, BEXT_DESCRIPTION_LEN);
        push_padded_ascii(&mut out, &self.originator, BEXT_ORIGINATOR_LEN);
        push_padded_ascii(
            &mut out,
            &self.originator_reference,
            BEXT_ORIGINATOR_REF_LEN,
        );
        push_padded_ascii(&mut out, &self.origination_date, BEXT_DATE_LEN);
        push_padded_ascii(&mut out, &self.origination_time, BEXT_TIME_LEN);
        out.extend_from_slice(&self.time_reference_low().to_le_bytes());
        out.extend_from_slice(&self.time_reference_high().to_le_bytes());
        out.extend_from_slice(&self.version.as_u16().to_le_bytes());
        out.extend_from_slice(&self.umid);
        if self.version == BextVersion::V2 {
            out.extend_from_slice(&BextLoudnessParams::encode_opt(
                self.loudness.loudness_value_lufs_x100,
            ));
            out.extend_from_slice(&BextLoudnessParams::encode_opt(
                self.loudness.loudness_range_lu_x100,
            ));
            out.extend_from_slice(&BextLoudnessParams::encode_opt(
                self.loudness.max_true_peak_dbtp_x100,
            ));
            out.extend_from_slice(&BextLoudnessParams::encode_opt(
                self.loudness.max_momentary_lufs_x100,
            ));
            out.extend_from_slice(&BextLoudnessParams::encode_opt(
                self.loudness.max_short_term_lufs_x100,
            ));
        } else {
            out.extend_from_slice(&[0u8; 10]);
        }
        out.extend_from_slice(&[0u8; BEXT_RESERVED_LEN]);
        out.extend_from_slice(self.coding_history.as_bytes());
        Ok(out)
    }

    pub fn decode_bext_payload(bytes: &[u8]) -> Result<Self, AdmBwfError> {
        if bytes.len() < BEXT_FIXED_HEADER_BYTES {
            return Err(AdmBwfError::BufferTooShort {
                chunk: "bext",
                min_bytes: BEXT_FIXED_HEADER_BYTES,
                actual_bytes: bytes.len(),
            });
        }
        let description = read_trimmed_ascii(&bytes[0..256], "description")?;
        let originator = read_trimmed_ascii(&bytes[256..288], "originator")?;
        let originator_reference = read_trimmed_ascii(&bytes[288..320], "originator_reference")?;
        let origination_date = read_trimmed_ascii(&bytes[320..330], "origination_date")?;
        let origination_time = read_trimmed_ascii(&bytes[330..338], "origination_time")?;
        let low = u32::from_le_bytes([bytes[338], bytes[339], bytes[340], bytes[341]]);
        let high = u32::from_le_bytes([bytes[342], bytes[343], bytes[344], bytes[345]]);
        let time_reference = ((high as u64) << 32) | (low as u64);
        let version_raw = u16::from_le_bytes([bytes[346], bytes[347]]);
        let version = BextVersion::from_u16(version_raw)?;
        let mut umid = [0u8; BEXT_UMID_LEN];
        umid.copy_from_slice(&bytes[348..412]);
        let loudness = if version == BextVersion::V2 {
            BextLoudnessParams {
                loudness_value_lufs_x100: BextLoudnessParams::decode_opt([bytes[412], bytes[413]]),
                loudness_range_lu_x100: BextLoudnessParams::decode_opt([bytes[414], bytes[415]]),
                max_true_peak_dbtp_x100: BextLoudnessParams::decode_opt([bytes[416], bytes[417]]),
                max_momentary_lufs_x100: BextLoudnessParams::decode_opt([bytes[418], bytes[419]]),
                max_short_term_lufs_x100: BextLoudnessParams::decode_opt([bytes[420], bytes[421]]),
            }
        } else {
            BextLoudnessParams::default()
        };
        let coding_history =
            read_trimmed_ascii(&bytes[BEXT_FIXED_HEADER_BYTES..], "coding_history")?;
        let chunk = Self {
            description,
            originator,
            originator_reference,
            origination_date,
            origination_time,
            time_reference,
            version,
            umid,
            loudness,
            coding_history,
        };
        chunk.validate()?;
        Ok(chunk)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChnaAudioIdEntry {
    pub track_index: u16,
    pub track_uid: String,
    pub track_format_id: String,
    pub pack_format_id: String,
}

impl ChnaAudioIdEntry {
    pub fn validate(&self) -> Result<(), AdmBwfError> {
        if self.track_index == 0 {
            return Err(AdmBwfError::InvalidChnaLayout {
                detail: String::from("track_index 必须从 1 开始计数，不能为 0"),
            });
        }
        validate_adm_track_uid(&self.track_uid)?;
        validate_adm_track_format_id(&self.track_format_id)?;
        validate_adm_pack_format_id(&self.pack_format_id)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChnaChunk {
    pub num_tracks: u16,
    pub num_uids: u16,
    pub entries: Vec<ChnaAudioIdEntry>,
}

impl ChnaChunk {
    pub fn encode_chna_payload(&self) -> Result<Vec<u8>, AdmBwfError> {
        if self.entries.len() != self.num_uids as usize {
            return Err(AdmBwfError::InvalidChnaLayout {
                detail: format!(
                    "num_uids 声明为 {}，但实际条目数为 {}",
                    self.num_uids,
                    self.entries.len()
                ),
            });
        }
        let mut out = Vec::with_capacity(CHNA_HEADER_BYTES + self.entries.len() * CHNA_ENTRY_BYTES);
        out.extend_from_slice(&self.num_tracks.to_le_bytes());
        out.extend_from_slice(&self.num_uids.to_le_bytes());
        for entry in &self.entries {
            entry.validate()?;
            out.extend_from_slice(&entry.track_index.to_le_bytes());
            push_padded_ascii(&mut out, &entry.track_uid, CHNA_UID_LEN);
            push_padded_ascii(&mut out, &entry.track_format_id, CHNA_TRACK_FORMAT_LEN);
            push_padded_ascii(&mut out, &entry.pack_format_id, CHNA_PACK_FORMAT_LEN);
            out.push(0u8);
        }
        Ok(out)
    }

    pub fn decode_chna_payload(bytes: &[u8]) -> Result<Self, AdmBwfError> {
        if bytes.len() < CHNA_HEADER_BYTES {
            return Err(AdmBwfError::BufferTooShort {
                chunk: "chna",
                min_bytes: CHNA_HEADER_BYTES,
                actual_bytes: bytes.len(),
            });
        }
        let num_tracks = u16::from_le_bytes([bytes[0], bytes[1]]);
        let num_uids = u16::from_le_bytes([bytes[2], bytes[3]]);
        let needed_bytes = CHNA_HEADER_BYTES
            .checked_add((num_uids as usize).saturating_mul(CHNA_ENTRY_BYTES))
            .ok_or(AdmBwfError::ArithmeticOverflow {
                context: "计算 chna 块长度",
            })?;
        if bytes.len() < needed_bytes {
            return Err(AdmBwfError::BufferTooShort {
                chunk: "chna",
                min_bytes: needed_bytes,
                actual_bytes: bytes.len(),
            });
        }
        let mut entries = Vec::with_capacity(num_uids as usize);
        let mut offset = CHNA_HEADER_BYTES;
        for _ in 0..num_uids {
            let track_index = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
            let track_uid = read_trimmed_ascii(&bytes[offset + 2..offset + 14], "track_uid")?;
            let track_format_id =
                read_trimmed_ascii(&bytes[offset + 14..offset + 28], "track_format_id")?;
            let pack_format_id =
                read_trimmed_ascii(&bytes[offset + 28..offset + 39], "pack_format_id")?;
            let entry = ChnaAudioIdEntry {
                track_index,
                track_uid,
                track_format_id,
                pack_format_id,
            };
            entry.validate()?;
            entries.push(entry);
            offset += CHNA_ENTRY_BYTES;
        }
        Ok(Self {
            num_tracks,
            num_uids,
            entries,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AxmlReferenceTable {
    pub programme_ids: BTreeSet<String>,
    pub object_ids: BTreeSet<String>,
    pub pack_format_ids: BTreeSet<String>,
    pub track_format_ids: BTreeSet<String>,
    pub track_uid_to_track_format: BTreeMap<String, String>,
    pub track_uid_to_pack_format: BTreeMap<String, String>,
    pub object_to_track_uids: BTreeMap<String, BTreeSet<String>>,
    pub object_to_pack_formats: BTreeMap<String, BTreeSet<String>>,
}

impl AxmlReferenceTable {
    pub fn parse_axml_snippet(xml: &str) -> Result<Self, AdmBwfError> {
        let mut table = Self::default();
        let mut current_uid: Option<String> = None;
        let mut current_object: Option<String> = None;

        for raw_line in xml.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with("<audioProgramme") {
                if let Some(id) = extract_xml_attr(line, "audioProgrammeID") {
                    table.programme_ids.insert(id);
                }
            } else if line.starts_with("<audioObject") && !line.starts_with("<audioObjectIDRef") {
                if let Some(id) = extract_xml_attr(line, "audioObjectID") {
                    table.object_ids.insert(id.clone());
                    table.object_to_track_uids.entry(id.clone()).or_default();
                    table.object_to_pack_formats.entry(id.clone()).or_default();
                    current_object = Some(id);
                }
            } else if line.starts_with("</audioObject>") {
                current_object = None;
            } else if line.starts_with("<audioPackFormat")
                && !line.starts_with("<audioPackFormatIDRef")
            {
                if let Some(id) = extract_xml_attr(line, "audioPackFormatID") {
                    validate_adm_pack_format_id(&id)?;
                    table.pack_format_ids.insert(id);
                }
            } else if line.starts_with("<audioTrackFormat")
                && !line.starts_with("<audioTrackFormatIDRef")
            {
                if let Some(id) = extract_xml_attr(line, "audioTrackFormatID") {
                    validate_adm_track_format_id(&id)?;
                    table.track_format_ids.insert(id);
                }
            } else if line.starts_with("<audioTrackUID") && !line.starts_with("<audioTrackUIDRef") {
                if let Some(uid) = extract_xml_attr(line, "UID") {
                    validate_adm_track_uid(&uid)?;
                    current_uid = Some(uid);
                }
            } else if line.starts_with("</audioTrackUID>") {
                current_uid = None;
            } else if line.starts_with("<audioTrackFormatIDRef>") {
                if let (Some(uid), Some(tf_id)) = (
                    &current_uid,
                    extract_xml_inner_text(line, "audioTrackFormatIDRef"),
                ) {
                    validate_adm_track_format_id(&tf_id)?;
                    table.track_uid_to_track_format.insert(uid.clone(), tf_id);
                }
            } else if line.starts_with("<audioPackFormatIDRef>") {
                if let Some(pf_id) = extract_xml_inner_text(line, "audioPackFormatIDRef") {
                    validate_adm_pack_format_id(&pf_id)?;
                    if let Some(uid) = &current_uid {
                        table
                            .track_uid_to_pack_format
                            .insert(uid.clone(), pf_id.clone());
                    }
                    if let Some(obj) = &current_object {
                        table
                            .object_to_pack_formats
                            .entry(obj.clone())
                            .or_default()
                            .insert(pf_id);
                    }
                }
            } else if line.starts_with("<audioTrackUIDRef>") {
                if let (Some(obj), Some(uid_ref)) = (
                    &current_object,
                    extract_xml_inner_text(line, "audioTrackUIDRef"),
                ) {
                    validate_adm_track_uid(&uid_ref)?;
                    table
                        .object_to_track_uids
                        .entry(obj.clone())
                        .or_default()
                        .insert(uid_ref);
                }
            }
        }
        Ok(table)
    }

    pub fn defined_track_uids(&self) -> BTreeSet<String> {
        let mut all = BTreeSet::new();
        for uid in self.track_uid_to_track_format.keys() {
            all.insert(uid.clone());
        }
        for uid in self.track_uid_to_pack_format.keys() {
            all.insert(uid.clone());
        }
        all
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DanglingReferenceKind {
    MissingTrackUidInAxml,
    MissingTrackFormatInAxml,
    MissingPackFormatInAxml,
    TrackUidMappingMismatch,
    OrphanTrackUidInAxml,
    TrackIndexOutOfBounds,
    DuplicateTrackUidBinding,
    ObjectReferencesMissingTrackUid,
    ObjectReferencesMissingPackFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DanglingReferenceFinding {
    pub kind: DanglingReferenceKind,
    pub subject_id: String,
    pub target_id: String,
    pub detail: String,
}

pub fn detect_dangling_adm_references(
    chna: &ChnaChunk,
    axml: &AxmlReferenceTable,
    channel_count: u16,
) -> Vec<DanglingReferenceFinding> {
    let mut findings = Vec::new();
    let axml_uids = axml.defined_track_uids();
    let mut chna_seen_uids: BTreeMap<String, (u16, String, String)> = BTreeMap::new();
    let mut chna_referenced_uids: BTreeSet<String> = BTreeSet::new();

    for entry in &chna.entries {
        if entry.track_index == 0
            || entry.track_index > chna.num_tracks
            || (channel_count > 0 && entry.track_index > channel_count)
        {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::TrackIndexOutOfBounds,
                subject_id: entry.track_uid.clone(),
                target_id: entry.track_index.to_string(),
                detail: format!(
                    "chna 条目 {} 的轨号 {} 超出有效声道范围（num_tracks={}，channel_count={}）",
                    entry.track_uid, entry.track_index, chna.num_tracks, channel_count
                ),
            });
        }

        if let Some((prev_track, prev_tf, prev_pf)) = chna_seen_uids.get(&entry.track_uid) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::DuplicateTrackUidBinding,
                subject_id: entry.track_uid.clone(),
                target_id: format!("track:{}", entry.track_index),
                detail: format!(
                    "chna 中重复绑定 TrackUID {}（先前为轨 {}:{}/{}, 当前为轨 {}:{}/{}）",
                    entry.track_uid,
                    prev_track,
                    prev_tf,
                    prev_pf,
                    entry.track_index,
                    entry.track_format_id,
                    entry.pack_format_id
                ),
            });
        } else {
            chna_seen_uids.insert(
                entry.track_uid.clone(),
                (
                    entry.track_index,
                    entry.track_format_id.clone(),
                    entry.pack_format_id.clone(),
                ),
            );
        }

        chna_referenced_uids.insert(entry.track_uid.clone());

        if !axml_uids.contains(&entry.track_uid) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::MissingTrackUidInAxml,
                subject_id: entry.track_uid.clone(),
                target_id: String::from("axml"),
                detail: format!("chna 引用的 TrackUID {} 在 axml 中未定义", entry.track_uid),
            });
        } else {
            if let Some(axml_tf) = axml.track_uid_to_track_format.get(&entry.track_uid) {
                if axml_tf != &entry.track_format_id {
                    findings.push(DanglingReferenceFinding {
                        kind: DanglingReferenceKind::TrackUidMappingMismatch,
                        subject_id: entry.track_uid.clone(),
                        target_id: entry.track_format_id.clone(),
                        detail: format!(
                            "TrackUID {} 的 TrackFormatID 映射不一致：chna 为 {}，axml 为 {}",
                            entry.track_uid, entry.track_format_id, axml_tf
                        ),
                    });
                }
            }
            if let Some(axml_pf) = axml.track_uid_to_pack_format.get(&entry.track_uid) {
                if axml_pf != &entry.pack_format_id {
                    findings.push(DanglingReferenceFinding {
                        kind: DanglingReferenceKind::TrackUidMappingMismatch,
                        subject_id: entry.track_uid.clone(),
                        target_id: entry.pack_format_id.clone(),
                        detail: format!(
                            "TrackUID {} 的 PackFormatID 映射不一致：chna 为 {}，axml 为 {}",
                            entry.track_uid, entry.pack_format_id, axml_pf
                        ),
                    });
                }
            }
        }

        if !axml.track_format_ids.contains(&entry.track_format_id) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::MissingTrackFormatInAxml,
                subject_id: entry.track_uid.clone(),
                target_id: entry.track_format_id.clone(),
                detail: format!(
                    "chna 引用的 AudioTrackFormatID {} 在 axml 中不存在",
                    entry.track_format_id
                ),
            });
        }

        if !axml.pack_format_ids.contains(&entry.pack_format_id) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::MissingPackFormatInAxml,
                subject_id: entry.track_uid.clone(),
                target_id: entry.pack_format_id.clone(),
                detail: format!(
                    "chna 引用的 AudioPackFormatID {} 在 axml 中不存在",
                    entry.pack_format_id
                ),
            });
        }
    }

    for (uid, tf_id) in &axml.track_uid_to_track_format {
        if !axml.track_format_ids.contains(tf_id) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::MissingTrackFormatInAxml,
                subject_id: uid.clone(),
                target_id: tf_id.clone(),
                detail: format!(
                    "axml 中 TrackUID {} 引用了未定义的 AudioTrackFormatID {}",
                    uid, tf_id
                ),
            });
        }
    }

    for (uid, pf_id) in &axml.track_uid_to_pack_format {
        if !axml.pack_format_ids.contains(pf_id) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::MissingPackFormatInAxml,
                subject_id: uid.clone(),
                target_id: pf_id.clone(),
                detail: format!(
                    "axml 中 TrackUID {} 引用了未定义的 AudioPackFormatID {}",
                    uid, pf_id
                ),
            });
        }
    }

    for (obj_id, uids) in &axml.object_to_track_uids {
        for uid in uids {
            if !axml_uids.contains(uid) {
                findings.push(DanglingReferenceFinding {
                    kind: DanglingReferenceKind::ObjectReferencesMissingTrackUid,
                    subject_id: obj_id.clone(),
                    target_id: uid.clone(),
                    detail: format!("AudioObject {} 引用了未定义的 TrackUID {}", obj_id, uid),
                });
            }
        }
    }

    for (obj_id, pfs) in &axml.object_to_pack_formats {
        for pf in pfs {
            if !axml.pack_format_ids.contains(pf) {
                findings.push(DanglingReferenceFinding {
                    kind: DanglingReferenceKind::ObjectReferencesMissingPackFormat,
                    subject_id: obj_id.clone(),
                    target_id: pf.clone(),
                    detail: format!(
                        "AudioObject {} 引用了未定义的 AudioPackFormatID {}",
                        obj_id, pf
                    ),
                });
            }
        }
    }

    for uid in &axml_uids {
        if !chna_referenced_uids.contains(uid) {
            findings.push(DanglingReferenceFinding {
                kind: DanglingReferenceKind::OrphanTrackUidInAxml,
                subject_id: uid.clone(),
                target_id: String::from("chna"),
                detail: format!("axml 定义的 TrackUID {} 未被 chna 块引用", uid),
            });
        }
    }

    findings.sort();
    findings.dedup();
    findings
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContainerForm {
    Riff,
    Rf64,
    Bw64,
}

impl ContainerForm {
    pub fn fourcc(self) -> [u8; 4] {
        match self {
            Self::Riff => *b"RIFF",
            Self::Rf64 => *b"RF64",
            Self::Bw64 => *b"BW64",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChunkSizeOverride {
    pub chunk_id: [u8; 4],
    pub chunk_size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ds64Chunk {
    pub riff_size: u64,
    pub data_size: u64,
    pub sample_count: u64,
    pub table: Vec<ChunkSizeOverride>,
}

impl Ds64Chunk {
    pub fn encode_ds64_payload(&self) -> Result<Vec<u8>, AdmBwfError> {
        let table_len =
            u32::try_from(self.table.len()).map_err(|_| AdmBwfError::InvalidDs64Layout {
                detail: String::from("ds64 尺寸覆写表条目数超出 u32 上限"),
            })?;
        let mut out =
            Vec::with_capacity(DS64_FIXED_BYTES + self.table.len() * DS64_TABLE_ENTRY_BYTES);
        out.extend_from_slice(&self.riff_size.to_le_bytes());
        out.extend_from_slice(&self.data_size.to_le_bytes());
        out.extend_from_slice(&self.sample_count.to_le_bytes());
        out.extend_from_slice(&table_len.to_le_bytes());
        for entry in &self.table {
            out.extend_from_slice(&entry.chunk_id);
            out.extend_from_slice(&entry.chunk_size.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode_ds64_payload(bytes: &[u8]) -> Result<Self, AdmBwfError> {
        if bytes.len() < DS64_FIXED_BYTES {
            return Err(AdmBwfError::BufferTooShort {
                chunk: "ds64",
                min_bytes: DS64_FIXED_BYTES,
                actual_bytes: bytes.len(),
            });
        }
        let riff_size = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let data_size = u64::from_le_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let sample_count = u64::from_le_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]);
        let table_len = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
        let needed = DS64_FIXED_BYTES
            .checked_add(table_len.saturating_mul(DS64_TABLE_ENTRY_BYTES))
            .ok_or(AdmBwfError::ArithmeticOverflow {
                context: "计算 ds64 扩展表长度",
            })?;
        if bytes.len() < needed {
            return Err(AdmBwfError::BufferTooShort {
                chunk: "ds64",
                min_bytes: needed,
                actual_bytes: bytes.len(),
            });
        }
        let mut table = Vec::with_capacity(table_len);
        let mut offset = DS64_FIXED_BYTES;
        for _ in 0..table_len {
            let chunk_id = [
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ];
            let chunk_size = u64::from_le_bytes([
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
                bytes[offset + 8],
                bytes[offset + 9],
                bytes[offset + 10],
                bytes[offset + 11],
            ]);
            table.push(ChunkSizeOverride {
                chunk_id,
                chunk_size,
            });
            offset += DS64_TABLE_ENTRY_BYTES;
        }
        Ok(Self {
            riff_size,
            data_size,
            sample_count,
            table,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiffContainerHeader {
    pub form: ContainerForm,
    pub header_riff_size_u32: u32,
    pub header_data_size_u32: u32,
    pub ds64: Option<Ds64Chunk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SizeDowngradeDecision {
    pub effective_riff_size: u64,
    pub effective_data_size: u64,
    pub requires_rf64: bool,
    pub can_downgrade_to_riff: bool,
    pub recommended_form: ContainerForm,
    pub sentinel_consistent: bool,
}

pub fn evaluate_ds64_downgrade(
    header: &RiffContainerHeader,
) -> Result<SizeDowngradeDecision, AdmBwfError> {
    match header.form {
        ContainerForm::Riff => {
            if header.header_riff_size_u32 == RIFF_U32_SENTINEL
                || header.header_data_size_u32 == RIFF_U32_SENTINEL
            {
                return Err(AdmBwfError::InvalidContainerHeader {
                    detail: String::from(
                        "RIFF 容器头出现 0xFFFFFFFF 哨兵值，必须升级为 RF64/BW64 并携带 ds64 块",
                    ),
                });
            }
            let effective_riff_size = header.header_riff_size_u32 as u64;
            let effective_data_size = header.header_data_size_u32 as u64;
            Ok(SizeDowngradeDecision {
                effective_riff_size,
                effective_data_size,
                requires_rf64: false,
                can_downgrade_to_riff: true,
                recommended_form: ContainerForm::Riff,
                sentinel_consistent: header.ds64.is_none(),
            })
        }
        ContainerForm::Rf64 | ContainerForm::Bw64 => {
            let Some(ds64) = &header.ds64 else {
                return Err(AdmBwfError::InvalidContainerHeader {
                    detail: String::from("RF64/BW64 容器缺少必需的 ds64 尺寸块"),
                });
            };
            let effective_riff_size = if header.header_riff_size_u32 == RIFF_U32_SENTINEL {
                ds64.riff_size
            } else {
                header.header_riff_size_u32 as u64
            };
            let effective_data_size = if header.header_data_size_u32 == RIFF_U32_SENTINEL {
                ds64.data_size
            } else {
                header.header_data_size_u32 as u64
            };
            let any_table_oversized = ds64.table.iter().any(|e| e.chunk_size > RIFF_U32_MAX_U64);
            let riff_oversized = ds64.riff_size > RIFF_U32_MAX_U64;
            let data_oversized = ds64.data_size > RIFF_U32_MAX_U64;
            let requires_rf64 = riff_oversized || data_oversized || any_table_oversized;
            let sentinel_consistent = (!riff_oversized
                || header.header_riff_size_u32 == RIFF_U32_SENTINEL)
                && (!data_oversized || header.header_data_size_u32 == RIFF_U32_SENTINEL)
                && (header.header_riff_size_u32 == RIFF_U32_SENTINEL
                    || header.header_riff_size_u32 as u64 == ds64.riff_size)
                && (header.header_data_size_u32 == RIFF_U32_SENTINEL
                    || header.header_data_size_u32 as u64 == ds64.data_size);
            let can_downgrade_to_riff = !requires_rf64;
            let recommended_form = if requires_rf64 {
                header.form
            } else {
                ContainerForm::Riff
            };
            Ok(SizeDowngradeDecision {
                effective_riff_size,
                effective_data_size,
                requires_rf64,
                can_downgrade_to_riff,
                recommended_form,
                sentinel_consistent,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Ndf,
    Fps29_97Df,
    Fps30,
    Fps50,
    Fps59_94Ndf,
    Fps59_94Df,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn rational_fps(self) -> (u64, u64) {
        match self {
            Self::Fps23_976 => (24000, 1001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97Ndf | Self::Fps29_97Df => (30000, 1001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps59_94Ndf | Self::Fps59_94Df => (60000, 1001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23_976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Ndf | Self::Fps29_97Df | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps59_94Ndf | Self::Fps59_94Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Df | Self::Fps59_94Df)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps29_97Df => 2,
            Self::Fps59_94Df => 4,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub frame_rate: TimecodeFrameRate,
}

impl SmpteTimecode {
    pub fn validate(&self) -> Result<(), AdmBwfError> {
        if self.minutes >= 60 || self.seconds >= 60 {
            return Err(AdmBwfError::InvalidTimecode {
                detail: format!(
                    "分钟或秒数超出 0..=59 范围：{:02}:{:02}:{:02}",
                    self.hours, self.minutes, self.seconds
                ),
            });
        }
        let nominal = self.frame_rate.nominal_fps();
        if self.frames >= nominal {
            return Err(AdmBwfError::InvalidTimecode {
                detail: format!("帧号 {} 超出标称帧率上限 {}", self.frames, nominal),
            });
        }
        let drop_cnt = self.frame_rate.drop_frames_per_minute() as u8;
        if drop_cnt > 0 && self.seconds == 0 && self.minutes % 10 != 0 && self.frames < drop_cnt {
            return Err(AdmBwfError::InvalidTimecode {
                detail: format!(
                    "丢帧时间码在非整十分钟的 00 秒处不允许出现帧号 {}",
                    self.frames
                ),
            });
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, AdmBwfError> {
        self.validate()?;
        let nominal = self.frame_rate.nominal_fps() as u64;
        let total_minutes = (self.hours as u64) * 60 + (self.minutes as u64);
        let base_frames =
            ((total_minutes * 60) + (self.seconds as u64)) * nominal + (self.frames as u64);
        let drop_cnt = self.frame_rate.drop_frames_per_minute();
        if drop_cnt > 0 {
            let dropped = drop_cnt * (total_minutes - total_minutes / 10);
            Ok(base_frames.saturating_sub(dropped))
        } else {
            Ok(base_frames)
        }
    }

    pub fn from_total_frames(
        total_frames: u64,
        frame_rate: TimecodeFrameRate,
    ) -> Result<Self, AdmBwfError> {
        let nominal = frame_rate.nominal_fps() as u64;
        let drop_cnt = frame_rate.drop_frames_per_minute();
        let display_frames = if drop_cnt > 0 {
            let frames_per_min = nominal * 60 - drop_cnt;
            let frames_per_10min = nominal * 600 - drop_cnt * 9;
            let ten_min_blocks = total_frames / frames_per_10min;
            let rem_after_10min = total_frames % frames_per_10min;
            let extra_minutes = if rem_after_10min < drop_cnt {
                0
            } else {
                (rem_after_10min - drop_cnt) / frames_per_min
            };
            total_frames
                .checked_add(drop_cnt * 9 * ten_min_blocks + drop_cnt * extra_minutes)
                .ok_or(AdmBwfError::ArithmeticOverflow {
                    context: "丢帧时间码反算",
                })?
        } else {
            total_frames
        };

        let frames = (display_frames % nominal) as u8;
        let total_seconds = display_frames / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours_u64 = total_minutes / 60;
        let hours = u8::try_from(hours_u64).map_err(|_| AdmBwfError::InvalidTimecode {
            detail: format!("小时数 {} 超出 u8 表示范围", hours_u64),
        })?;
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            frame_rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn format_display(&self) -> String {
        let sep = if self.frame_rate.is_drop_frame() {
            ';'
        } else {
            ':'
        };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeAlignmentResult {
    pub original_time_reference: u64,
    pub aligned_time_reference: u64,
    pub subframe_offset_samples: i64,
    pub is_frame_aligned: bool,
    pub smpte: SmpteTimecode,
}

pub fn time_reference_to_smpte(
    time_reference: u64,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
) -> Result<SmpteTimecode, AdmBwfError> {
    if sample_rate_hz == 0 {
        return Err(AdmBwfError::InvalidSampleRate { sample_rate_hz });
    }
    let (fps_num, fps_den) = frame_rate.rational_fps();
    let num = (time_reference as u128)
        .checked_mul(fps_num as u128)
        .ok_or(AdmBwfError::ArithmeticOverflow {
            context: "采样位置转时间码分子计算",
        })?;
    let den = (sample_rate_hz as u128)
        .checked_mul(fps_den as u128)
        .ok_or(AdmBwfError::ArithmeticOverflow {
            context: "采样位置转时间码分母计算",
        })?;
    let total_frames_u128 = (num + den / 2) / den;
    let total_frames =
        u64::try_from(total_frames_u128).map_err(|_| AdmBwfError::ArithmeticOverflow {
            context: "时间码总帧数超出 u64",
        })?;
    SmpteTimecode::from_total_frames(total_frames, frame_rate)
}

pub fn smpte_to_time_reference(
    tc: &SmpteTimecode,
    sample_rate_hz: u32,
) -> Result<u64, AdmBwfError> {
    if sample_rate_hz == 0 {
        return Err(AdmBwfError::InvalidSampleRate { sample_rate_hz });
    }
    let total_frames = tc.to_total_frames()?;
    let (fps_num, fps_den) = tc.frame_rate.rational_fps();
    let num = (total_frames as u128)
        .checked_mul(sample_rate_hz as u128)
        .and_then(|v| v.checked_mul(fps_den as u128))
        .ok_or(AdmBwfError::ArithmeticOverflow {
            context: "时间码转采样位置分子计算",
        })?;
    let den = fps_num as u128;
    let samples_u128 = (num + den / 2) / den;
    u64::try_from(samples_u128).map_err(|_| AdmBwfError::ArithmeticOverflow {
        context: "时间码采样位置超出 u64",
    })
}

pub fn convert_time_reference_sample_rate(
    time_reference: u64,
    from_sample_rate_hz: u32,
    to_sample_rate_hz: u32,
) -> Result<u64, AdmBwfError> {
    if from_sample_rate_hz == 0 {
        return Err(AdmBwfError::InvalidSampleRate {
            sample_rate_hz: from_sample_rate_hz,
        });
    }
    if to_sample_rate_hz == 0 {
        return Err(AdmBwfError::InvalidSampleRate {
            sample_rate_hz: to_sample_rate_hz,
        });
    }
    if from_sample_rate_hz == to_sample_rate_hz {
        return Ok(time_reference);
    }
    let num = (time_reference as u128)
        .checked_mul(to_sample_rate_hz as u128)
        .ok_or(AdmBwfError::ArithmeticOverflow {
            context: "跨采样率时间参考换算",
        })?;
    let den = from_sample_rate_hz as u128;
    let converted = (num + den / 2) / den;
    u64::try_from(converted).map_err(|_| AdmBwfError::ArithmeticOverflow {
        context: "跨采样率时间参考结果超出 u64",
    })
}

pub fn compute_timecode_alignment_delta(
    time_reference: u64,
    sample_rate_hz: u32,
    frame_rate: TimecodeFrameRate,
) -> Result<TimecodeAlignmentResult, AdmBwfError> {
    let smpte = time_reference_to_smpte(time_reference, sample_rate_hz, frame_rate)?;
    let aligned_time_reference = smpte_to_time_reference(&smpte, sample_rate_hz)?;
    let delta_i128 = (time_reference as i128) - (aligned_time_reference as i128);
    let subframe_offset_samples =
        i64::try_from(delta_i128).map_err(|_| AdmBwfError::ArithmeticOverflow {
            context: "时间码子帧偏移超出 i64",
        })?;
    Ok(TimecodeAlignmentResult {
        original_time_reference: time_reference,
        aligned_time_reference,
        subframe_offset_samples,
        is_frame_aligned: subframe_offset_samples == 0,
        smpte,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditFindingCode {
    BextMissingForBroadcast,
    BextValidationError,
    Ds64SentinelMismatch,
    Ds64DowngradeAvailable,
    SampleCountDataSizeMismatch,
    AdmChunkIncompletePair,
    AdmDanglingReference,
    AdmOrphanTrackUid,
    TimecodeSubframeDrift,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: AuditFindingCode,
    pub chunk_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBwfAuditInput {
    pub container: RiffContainerHeader,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub bits_per_sample: u16,
    pub target_frame_rate: TimecodeFrameRate,
    pub bext: Option<BextChunk>,
    pub chna: Option<ChnaChunk>,
    pub axml: Option<AxmlReferenceTable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmBwfIntegrityAuditReport {
    pub container_form: ContainerForm,
    pub effective_riff_size: u64,
    pub effective_data_size: u64,
    pub requires_rf64: bool,
    pub can_downgrade_to_riff: bool,
    pub aligned_timecode: Option<TimecodeAlignmentResult>,
    pub dangling_references: Vec<DanglingReferenceFinding>,
    pub findings: Vec<AuditFinding>,
    pub severity_counts: BTreeMap<AuditSeverity, usize>,
    pub is_compliant: bool,
    pub fingerprint_hex: String,
}

pub fn run_adm_bwf_integrity_audit(
    input: &AdmBwfAuditInput,
) -> Result<AdmBwfIntegrityAuditReport, AdmBwfError> {
    if input.sample_rate_hz == 0 {
        return Err(AdmBwfError::InvalidSampleRate {
            sample_rate_hz: input.sample_rate_hz,
        });
    }
    if input.channel_count == 0 || input.bits_per_sample == 0 || input.bits_per_sample % 8 != 0 {
        return Err(AdmBwfError::InvalidAudioFormat {
            detail: format!(
                "声道数({})须大于 0，位深({})须为 8 的正整数倍",
                input.channel_count, input.bits_per_sample
            ),
        });
    }

    let size_decision = evaluate_ds64_downgrade(&input.container)?;
    let mut findings = Vec::new();

    if !size_decision.sentinel_consistent {
        findings.push(AuditFinding {
            severity: AuditSeverity::Error,
            code: AuditFindingCode::Ds64SentinelMismatch,
            chunk_id: String::from("ds64"),
            detail: String::from("容器 32 位尺寸字段与 ds64 块中的 64 位尺寸哨兵规则不一致"),
        });
    }

    if input.container.form != ContainerForm::Riff && size_decision.can_downgrade_to_riff {
        findings.push(AuditFinding {
            severity: AuditSeverity::Info,
            code: AuditFindingCode::Ds64DowngradeAvailable,
            chunk_id: String::from("ds64"),
            detail: String::from("当前文件总尺寸未超过 4GB，可安全降级为标准 RIFF 容器"),
        });
    }

    if let Some(ds64) = &input.container.ds64 {
        let bytes_per_frame = (input.channel_count as u64) * ((input.bits_per_sample / 8) as u64);
        let computed_data_size = ds64.sample_count.checked_mul(bytes_per_frame).ok_or(
            AdmBwfError::ArithmeticOverflow {
                context: "校验 ds64 sample_count 与 data_size 一致性",
            },
        )?;
        if computed_data_size != size_decision.effective_data_size {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: AuditFindingCode::SampleCountDataSizeMismatch,
                chunk_id: String::from("ds64"),
                detail: format!(
                    "ds64 声明的采样帧数对应 {} 字节，但有效 data 块尺寸为 {} 字节",
                    computed_data_size, size_decision.effective_data_size
                ),
            });
        }
    }

    let mut aligned_timecode = None;
    match &input.bext {
        None => {
            findings.push(AuditFinding {
                severity: AuditSeverity::Warning,
                code: AuditFindingCode::BextMissingForBroadcast,
                chunk_id: String::from("bext"),
                detail: String::from("缺少 Broadcast Wave 规范要求的 bext 元数据块"),
            });
        }
        Some(bext) => {
            if let Err(err) = bext.validate() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: AuditFindingCode::BextValidationError,
                    chunk_id: String::from("bext"),
                    detail: err.to_string(),
                });
            }
            let alignment = compute_timecode_alignment_delta(
                bext.time_reference,
                input.sample_rate_hz,
                input.target_frame_rate,
            )?;
            if !alignment.is_frame_aligned {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    code: AuditFindingCode::TimecodeSubframeDrift,
                    chunk_id: String::from("bext"),
                    detail: format!(
                        "bext TimeReference({}) 与目标时间码 {} 存在 {} 采样点子帧偏移",
                        bext.time_reference,
                        alignment.smpte.format_display(),
                        alignment.subframe_offset_samples
                    ),
                });
            }
            aligned_timecode = Some(alignment);
        }
    }

    let mut dangling_references = Vec::new();
    match (&input.chna, &input.axml) {
        (Some(chna), Some(axml)) => {
            dangling_references = detect_dangling_adm_references(chna, axml, input.channel_count);
            for item in &dangling_references {
                let (severity, code) = match item.kind {
                    DanglingReferenceKind::OrphanTrackUidInAxml => {
                        (AuditSeverity::Warning, AuditFindingCode::AdmOrphanTrackUid)
                    }
                    _ => (AuditSeverity::Error, AuditFindingCode::AdmDanglingReference),
                };
                findings.push(AuditFinding {
                    severity,
                    code,
                    chunk_id: String::from("chna/axml"),
                    detail: item.detail.clone(),
                });
            }
        }
        (Some(_), None) | (None, Some(_)) => {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: AuditFindingCode::AdmChunkIncompletePair,
                chunk_id: String::from("chna/axml"),
                detail: String::from("ADM 资产必须成对提供 chna 与 axml 块，当前缺少其中之一"),
            });
        }
        (None, None) => {}
    }

    findings.sort();

    let mut severity_counts = BTreeMap::new();
    for f in &findings {
        *severity_counts.entry(f.severity).or_insert(0usize) += 1;
    }
    let error_count = match severity_counts.get(&AuditSeverity::Error) {
        Some(&count) => count,
        None => 0,
    };
    let is_compliant = error_count == 0;

    let fingerprint_hex = compute_report_fingerprint(
        input.container.form,
        size_decision.effective_riff_size,
        size_decision.effective_data_size,
        &aligned_timecode,
        &findings,
    );

    Ok(AdmBwfIntegrityAuditReport {
        container_form: input.container.form,
        effective_riff_size: size_decision.effective_riff_size,
        effective_data_size: size_decision.effective_data_size,
        requires_rf64: size_decision.requires_rf64,
        can_downgrade_to_riff: size_decision.can_downgrade_to_riff,
        aligned_timecode,
        dangling_references,
        findings,
        severity_counts,
        is_compliant,
        fingerprint_hex,
    })
}

fn validate_ascii_field(
    field: &'static str,
    value: &str,
    max_len: usize,
) -> Result<(), AdmBwfError> {
    if !value.is_ascii() {
        return Err(AdmBwfError::NonAsciiField { field });
    }
    if value.len() > max_len {
        return Err(AdmBwfError::InvalidFieldLength {
            field,
            max_len,
            actual_len: value.len(),
        });
    }
    Ok(())
}

fn validate_origination_date(value: &str) -> Result<(), AdmBwfError> {
    let bytes = value.as_bytes();
    if bytes.len() != BEXT_DATE_LEN || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    let year =
        parse_u32_digits(&value[0..4]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        })?;
    let month =
        parse_u32_digits(&value[5..7]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        })?;
    let day =
        parse_u32_digits(&value[8..10]).ok_or_else(|| AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        })?;
    if !(1..=12).contains(&month) {
        return Err(AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if is_leap { 29 } else { 28 }
        }
        _ => 0,
    };
    if !(1..=max_day).contains(&day) {
        return Err(AdmBwfError::InvalidOriginationDate {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_origination_time(value: &str) -> Result<(), AdmBwfError> {
    let bytes = value.as_bytes();
    if bytes.len() != BEXT_TIME_LEN || bytes[2] != b':' || bytes[5] != b':' {
        return Err(AdmBwfError::InvalidOriginationTime {
            value: value.to_string(),
        });
    }
    let hour =
        parse_u32_digits(&value[0..2]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
            value: value.to_string(),
        })?;
    let minute =
        parse_u32_digits(&value[3..5]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
            value: value.to_string(),
        })?;
    let second =
        parse_u32_digits(&value[6..8]).ok_or_else(|| AdmBwfError::InvalidOriginationTime {
            value: value.to_string(),
        })?;
    if hour > 23 || minute > 59 || second > 59 {
        return Err(AdmBwfError::InvalidOriginationTime {
            value: value.to_string(),
        });
    }
    Ok(())
}

fn parse_u32_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

fn push_padded_ascii(out: &mut Vec<u8>, value: &str, width: usize) {
    let bytes = value.as_bytes();
    let take = bytes.len().min(width);
    out.extend_from_slice(&bytes[..take]);
    for _ in take..width {
        out.push(0u8);
    }
}

fn read_trimmed_ascii(slice: &[u8], field: &'static str) -> Result<String, AdmBwfError> {
    let end = match slice.iter().position(|&b| b == 0) {
        Some(pos) => pos,
        None => slice.len(),
    };
    let trimmed = &slice[..end];
    if !trimmed.is_ascii() {
        return Err(AdmBwfError::NonAsciiField { field });
    }
    let text = std::str::from_utf8(trimmed).map_err(|_| AdmBwfError::NonAsciiField { field })?;
    Ok(text.to_string())
}

fn validate_adm_track_uid(value: &str) -> Result<(), AdmBwfError> {
    if value.len() != CHNA_UID_LEN
        || !value.starts_with("ATU_")
        || !value[4..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(AdmBwfError::InvalidAdmIdentifier {
            kind: "AudioTrackUID",
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_adm_track_format_id(value: &str) -> Result<(), AdmBwfError> {
    let bytes = value.as_bytes();
    if bytes.len() != CHNA_TRACK_FORMAT_LEN
        || !value.starts_with("AT_")
        || bytes[11] != b'_'
        || !value[3..11].bytes().all(|b| b.is_ascii_hexdigit())
        || !value[12..14].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(AdmBwfError::InvalidAdmIdentifier {
            kind: "AudioTrackFormatID",
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_adm_pack_format_id(value: &str) -> Result<(), AdmBwfError> {
    if value.len() != CHNA_PACK_FORMAT_LEN
        || !value.starts_with("AP_")
        || !value[3..].bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(AdmBwfError::InvalidAdmIdentifier {
            kind: "AudioPackFormatID",
            value: value.to_string(),
        });
    }
    Ok(())
}

fn extract_xml_attr(line: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{}=\"", attr_name);
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_xml_inner_text(line: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = line.find(&open)? + open.len();
    let rest = &line[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].trim().to_string())
}

fn fnv1a_update(mut hash: u64, data: &[u8]) -> u64 {
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn compute_report_fingerprint(
    form: ContainerForm,
    riff_size: u64,
    data_size: u64,
    aligned_tc: &Option<TimecodeAlignmentResult>,
    findings: &[AuditFinding],
) -> String {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update(h, &form.fourcc());
    h = fnv1a_update(h, &riff_size.to_le_bytes());
    h = fnv1a_update(h, &data_size.to_le_bytes());
    if let Some(tc) = aligned_tc {
        h = fnv1a_update(h, &tc.original_time_reference.to_le_bytes());
        h = fnv1a_update(h, &tc.aligned_time_reference.to_le_bytes());
        h = fnv1a_update(h, &tc.subframe_offset_samples.to_le_bytes());
        h = fnv1a_update(h, tc.smpte.format_display().as_bytes());
    }
    for item in findings {
        let sev_byte = match item.severity {
            AuditSeverity::Error => b'E',
            AuditSeverity::Warning => b'W',
            AuditSeverity::Info => b'I',
        };
        h = fnv1a_update(h, &[sev_byte]);
        h = fnv1a_update(h, item.chunk_id.as_bytes());
        h = fnv1a_update(h, item.detail.as_bytes());
    }
    format!("{:016x}", h)
}

#[cfg(test)]
mod tests;
