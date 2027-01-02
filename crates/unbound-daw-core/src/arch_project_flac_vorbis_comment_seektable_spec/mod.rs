use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FLAC_STREAM_MARKER: [u8; 4] = *b"fLaC";
const STREAMINFO_BYTE_LEN: usize = 34;
const SEEKPOINT_BYTE_LEN: usize = 18;
const SEEKPOINT_PLACEHOLDER_SAMPLE: u64 = 0xFFFF_FFFF_FFFF_FFFF;
const MIN_BLOCK_SIZE_LIMIT: u16 = 16;
const MAX_FRAME_SIZE_U24: u32 = 0x00FF_FFFF;
const MAX_SAMPLE_RATE_HZ: u32 = 655_350;
const MIN_CHANNELS: u8 = 1;
const MAX_CHANNELS: u8 = 8;
const MIN_BITS_PER_SAMPLE: u8 = 4;
const MAX_BITS_PER_SAMPLE: u8 = 32;
const MAX_TOTAL_SAMPLES_U36: u64 = 0x000F_FFFF_FFFF;

pub fn flac_stream_marker() -> [u8; 4] {
    FLAC_STREAM_MARKER
}

pub fn seekpoint_placeholder_sample() -> u64 {
    SEEKPOINT_PLACEHOLDER_SAMPLE
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MetadataBlockType {
    StreamInfo,
    Padding,
    Application,
    SeekTable,
    VorbisComment,
    CueSheet,
    Picture,
    Reserved(u8),
}

impl MetadataBlockType {
    pub fn from_code(code: u8) -> Result<Self, FlacSpecError> {
        match code {
            0 => Ok(Self::StreamInfo),
            1 => Ok(Self::Padding),
            2 => Ok(Self::Application),
            3 => Ok(Self::SeekTable),
            4 => Ok(Self::VorbisComment),
            5 => Ok(Self::CueSheet),
            6 => Ok(Self::Picture),
            7..=126 => Ok(Self::Reserved(code)),
            _ => Err(FlacSpecError::InvalidMetadataBlockType { code }),
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::StreamInfo => 0,
            Self::Padding => 1,
            Self::Application => 2,
            Self::SeekTable => 3,
            Self::VorbisComment => 4,
            Self::CueSheet => 5,
            Self::Picture => 6,
            Self::Reserved(v) => v,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StreamInfo => "流信息块（STREAMINFO）",
            Self::Padding => "填充块（PADDING）",
            Self::Application => "应用块（APPLICATION）",
            Self::SeekTable => "跳转索引表（SEEKTABLE）",
            Self::VorbisComment => "Vorbis 注释块（VORBIS_COMMENT）",
            Self::CueSheet => "分轨表（CUESHEET）",
            Self::Picture => "内嵌图像块（PICTURE）",
            Self::Reserved(_) => "保留元数据块",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MetadataBlockHeader {
    pub is_last: bool,
    pub block_type: MetadataBlockType,
    pub payload_length: u32,
}

impl MetadataBlockHeader {
    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() < 4 {
            return Err(FlacSpecError::TruncatedMetadataHeader {
                actual_bytes: bytes.len(),
            });
        }
        let is_last = (bytes[0] & 0x80) != 0;
        let type_code = bytes[0] & 0x7F;
        let block_type = MetadataBlockType::from_code(type_code)?;
        let payload_length =
            ((bytes[1] as u32) << 16) | ((bytes[2] as u32) << 8) | (bytes[3] as u32);
        Ok(Self {
            is_last,
            block_type,
            payload_length,
        })
    }

    pub fn encode_bytes(self) -> Result<[u8; 4], FlacSpecError> {
        if self.payload_length > MAX_FRAME_SIZE_U24 {
            return Err(FlacSpecError::MetadataBlockLengthOverflow {
                length: self.payload_length,
            });
        }
        let flag = if self.is_last { 0x80 } else { 0x00 };
        let b0 = flag | (self.block_type.code() & 0x7F);
        let b1 = ((self.payload_length >> 16) & 0xFF) as u8;
        let b2 = ((self.payload_length >> 8) & 0xFF) as u8;
        let b3 = (self.payload_length & 0xFF) as u8;
        Ok([b0, b1, b2, b3])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FlacStreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub min_frame_size: u32,
    pub max_frame_size: u32,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
    pub md5_signature: [u8; 16],
}

impl FlacStreamInfo {
    pub fn validate(&self) -> Result<(), FlacSpecError> {
        if self.min_block_size < MIN_BLOCK_SIZE_LIMIT {
            return Err(FlacSpecError::StreamInfoBlockSizeTooSmall {
                field_label: "最小块大小",
                actual: self.min_block_size,
            });
        }
        if self.max_block_size < MIN_BLOCK_SIZE_LIMIT {
            return Err(FlacSpecError::StreamInfoBlockSizeTooSmall {
                field_label: "最大块大小",
                actual: self.max_block_size,
            });
        }
        if self.min_block_size > self.max_block_size {
            return Err(FlacSpecError::StreamInfoBlockSizeOrderInvalid {
                min_block_size: self.min_block_size,
                max_block_size: self.max_block_size,
            });
        }
        if self.min_frame_size > MAX_FRAME_SIZE_U24 {
            return Err(FlacSpecError::StreamInfoFrameSizeOverflow {
                field_label: "最小帧大小",
                actual: self.min_frame_size,
            });
        }
        if self.max_frame_size > MAX_FRAME_SIZE_U24 {
            return Err(FlacSpecError::StreamInfoFrameSizeOverflow {
                field_label: "最大帧大小",
                actual: self.max_frame_size,
            });
        }
        if self.min_frame_size > 0
            && self.max_frame_size > 0
            && self.min_frame_size > self.max_frame_size
        {
            return Err(FlacSpecError::StreamInfoFrameSizeOrderInvalid {
                min_frame_size: self.min_frame_size,
                max_frame_size: self.max_frame_size,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(FlacSpecError::StreamInfoInvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels < MIN_CHANNELS || self.channels > MAX_CHANNELS {
            return Err(FlacSpecError::StreamInfoInvalidChannels {
                channels: self.channels,
            });
        }
        if self.bits_per_sample < MIN_BITS_PER_SAMPLE || self.bits_per_sample > MAX_BITS_PER_SAMPLE
        {
            return Err(FlacSpecError::StreamInfoInvalidBitsPerSample {
                bits_per_sample: self.bits_per_sample,
            });
        }
        if self.total_samples > MAX_TOTAL_SAMPLES_U36 {
            return Err(FlacSpecError::StreamInfoTotalSamplesOverflow {
                total_samples: self.total_samples,
            });
        }
        Ok(())
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() != STREAMINFO_BYTE_LEN {
            return Err(FlacSpecError::StreamInfoInvalidLength {
                actual_bytes: bytes.len(),
            });
        }
        let min_block_size = u16::from_be_bytes([bytes[0], bytes[1]]);
        let max_block_size = u16::from_be_bytes([bytes[2], bytes[3]]);
        let min_frame_size =
            ((bytes[4] as u32) << 16) | ((bytes[5] as u32) << 8) | (bytes[6] as u32);
        let max_frame_size =
            ((bytes[7] as u32) << 16) | ((bytes[8] as u32) << 8) | (bytes[9] as u32);
        let packed = u64::from_be_bytes([
            bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17],
        ]);
        let sample_rate_hz = ((packed >> 44) & 0xF_FFFF) as u32;
        let channels = (((packed >> 41) & 0x7) as u8) + 1;
        let bits_per_sample = (((packed >> 36) & 0x1F) as u8) + 1;
        let total_samples = packed & MAX_TOTAL_SAMPLES_U36;
        let mut md5_signature = [0u8; 16];
        md5_signature.copy_from_slice(&bytes[18..34]);
        let info = Self {
            min_block_size,
            max_block_size,
            min_frame_size,
            max_frame_size,
            sample_rate_hz,
            channels,
            bits_per_sample,
            total_samples,
            md5_signature,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn encode_bytes(&self) -> Result<[u8; 34], FlacSpecError> {
        self.validate()?;
        let mut out = [0u8; 34];
        let min_bs = self.min_block_size.to_be_bytes();
        let max_bs = self.max_block_size.to_be_bytes();
        out[0] = min_bs[0];
        out[1] = min_bs[1];
        out[2] = max_bs[0];
        out[3] = max_bs[1];
        out[4] = ((self.min_frame_size >> 16) & 0xFF) as u8;
        out[5] = ((self.min_frame_size >> 8) & 0xFF) as u8;
        out[6] = (self.min_frame_size & 0xFF) as u8;
        out[7] = ((self.max_frame_size >> 16) & 0xFF) as u8;
        out[8] = ((self.max_frame_size >> 8) & 0xFF) as u8;
        out[9] = (self.max_frame_size & 0xFF) as u8;
        let packed = ((self.sample_rate_hz as u64) << 44)
            | (((self.channels - 1) as u64) << 41)
            | (((self.bits_per_sample - 1) as u64) << 36)
            | (self.total_samples & MAX_TOTAL_SAMPLES_U36);
        let packed_bytes = packed.to_be_bytes();
        out[10..18].copy_from_slice(&packed_bytes);
        out[18..34].copy_from_slice(&self.md5_signature);
        Ok(out)
    }

    pub fn is_fixed_block_size(&self) -> bool {
        self.min_block_size == self.max_block_size
    }

    pub fn has_md5_signature(&self) -> bool {
        self.md5_signature.iter().any(|&b| b != 0)
    }

    pub fn md5_hex(&self) -> String {
        format_md5_hex(&self.md5_signature)
    }

    pub fn duration_ms(&self) -> Option<u64> {
        if self.total_samples == 0 || self.sample_rate_hz == 0 {
            return None;
        }
        let numerator = (self.total_samples as u128).saturating_mul(1000);
        Some((numerator / (self.sample_rate_hz as u128)) as u64)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SeekPoint {
    pub sample_number: u64,
    pub stream_offset: u64,
    pub frame_samples: u16,
}

impl SeekPoint {
    pub fn placeholder() -> Self {
        Self {
            sample_number: SEEKPOINT_PLACEHOLDER_SAMPLE,
            stream_offset: 0,
            frame_samples: 0,
        }
    }

    pub fn is_placeholder(self) -> bool {
        self.sample_number == SEEKPOINT_PLACEHOLDER_SAMPLE
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if bytes.len() != SEEKPOINT_BYTE_LEN {
            return Err(FlacSpecError::SeekTableInvalidByteLength {
                actual_bytes: bytes.len(),
            });
        }
        let sample_number = u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]);
        let stream_offset = u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]);
        let frame_samples = u16::from_be_bytes([bytes[16], bytes[17]]);
        Ok(Self {
            sample_number,
            stream_offset,
            frame_samples,
        })
    }

    pub fn encode_bytes(self) -> [u8; 18] {
        let mut out = [0u8; 18];
        out[0..8].copy_from_slice(&self.sample_number.to_be_bytes());
        out[8..16].copy_from_slice(&self.stream_offset.to_be_bytes());
        out[16..18].copy_from_slice(&self.frame_samples.to_be_bytes());
        out
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeekLookupResult {
    EmptyTable,
    BeforeFirstSeekPoint {
        first_point: SeekPoint,
    },
    ExactMatch {
        index: usize,
        point: SeekPoint,
    },
    PrecedingPoint {
        index: usize,
        point: SeekPoint,
        delta_samples: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeekTable {
    pub points: Vec<SeekPoint>,
    valid_point_count: usize,
    placeholder_count: usize,
}

impl SeekTable {
    pub fn from_points(points: Vec<SeekPoint>) -> Result<Self, FlacSpecError> {
        let mut seen_placeholder = false;
        let mut valid_point_count = 0usize;
        let mut placeholder_count = 0usize;
        let mut prev_valid: Option<SeekPoint> = None;

        for (index, &point) in points.iter().enumerate() {
            if point.is_placeholder() {
                seen_placeholder = true;
                placeholder_count += 1;
                continue;
            }
            if seen_placeholder {
                return Err(FlacSpecError::SeekPointAfterPlaceholder {
                    index,
                    sample_number: point.sample_number,
                });
            }
            if point.frame_samples == 0 {
                return Err(FlacSpecError::SeekPointZeroFrameSamples {
                    index,
                    sample_number: point.sample_number,
                });
            }
            if let Some(prev) = prev_valid {
                if point.sample_number <= prev.sample_number {
                    return Err(FlacSpecError::SeekTableNotStrictlyIncreasing {
                        index,
                        previous_sample: prev.sample_number,
                        current_sample: point.sample_number,
                    });
                }
                if point.stream_offset < prev.stream_offset {
                    return Err(FlacSpecError::SeekTableOffsetRegression {
                        index,
                        previous_offset: prev.stream_offset,
                        current_offset: point.stream_offset,
                    });
                }
            }
            prev_valid = Some(point);
            valid_point_count += 1;
        }

        Ok(Self {
            points,
            valid_point_count,
            placeholder_count,
        })
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        if !bytes.len().is_multiple_of(SEEKPOINT_BYTE_LEN) {
            return Err(FlacSpecError::SeekTableInvalidByteLength {
                actual_bytes: bytes.len(),
            });
        }
        let count = bytes.len() / SEEKPOINT_BYTE_LEN;
        let mut points = Vec::with_capacity(count);
        for chunk in bytes.chunks_exact(SEEKPOINT_BYTE_LEN) {
            points.push(SeekPoint::parse_bytes(chunk)?);
        }
        Self::from_points(points)
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.points.len() * SEEKPOINT_BYTE_LEN);
        for &point in &self.points {
            out.extend_from_slice(&point.encode_bytes());
        }
        out
    }

    pub fn valid_points(&self) -> &[SeekPoint] {
        &self.points[..self.valid_point_count]
    }

    pub fn valid_count(&self) -> usize {
        self.valid_point_count
    }

    pub fn placeholder_count(&self) -> usize {
        self.placeholder_count
    }

    pub fn validate_against_streaminfo(
        &self,
        stream_info: &FlacStreamInfo,
    ) -> Result<(), FlacSpecError> {
        stream_info.validate()?;
        for (index, &point) in self.valid_points().iter().enumerate() {
            if point.frame_samples > stream_info.max_block_size {
                return Err(FlacSpecError::SeekPointExceedsMaxBlockSize {
                    index,
                    frame_samples: point.frame_samples,
                    max_block_size: stream_info.max_block_size,
                });
            }
            if stream_info.total_samples > 0 && point.sample_number >= stream_info.total_samples {
                return Err(FlacSpecError::SeekPointOutOfStreamRange {
                    index,
                    sample_number: point.sample_number,
                    total_samples: stream_info.total_samples,
                });
            }
        }
        Ok(())
    }

    pub fn locate_sample(&self, target_sample: u64) -> SeekLookupResult {
        let valid = self.valid_points();
        if valid.is_empty() {
            return SeekLookupResult::EmptyTable;
        }
        let pos = valid.partition_point(|p| p.sample_number <= target_sample);
        if pos == 0 {
            return SeekLookupResult::BeforeFirstSeekPoint {
                first_point: valid[0],
            };
        }
        let idx = pos - 1;
        let point = valid[idx];
        if point.sample_number == target_sample {
            SeekLookupResult::ExactMatch { index: idx, point }
        } else {
            SeekLookupResult::PrecedingPoint {
                index: idx,
                point,
                delta_samples: target_sample - point.sample_number,
            }
        }
    }

    pub fn compact_without_placeholders(&self) -> Self {
        let valid = self.valid_points().to_vec();
        let valid_point_count = valid.len();
        Self {
            points: valid,
            valid_point_count,
            placeholder_count: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VorbisCommentEntry {
    pub raw_key: String,
    pub normalized_key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplayGainTags {
    pub track_gain_db: Option<f64>,
    pub track_peak: Option<f64>,
    pub album_gain_db: Option<f64>,
    pub album_peak: Option<f64>,
    pub reference_loudness_db: Option<f64>,
}

impl ReplayGainTags {
    pub fn is_empty(&self) -> bool {
        self.track_gain_db.is_none()
            && self.track_peak.is_none()
            && self.album_gain_db.is_none()
            && self.album_peak.is_none()
            && self.reference_loudness_db.is_none()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct IsrcCode {
    canonical: String,
}

impl IsrcCode {
    pub fn parse(raw: &str) -> Result<Self, FlacSpecError> {
        let trimmed = raw.trim();
        let mut cleaned = String::with_capacity(12);
        for ch in trimmed.chars() {
            if ch == '-' {
                continue;
            }
            if !ch.is_ascii() {
                return Err(FlacSpecError::InvalidIsrcCode {
                    raw: raw.to_string(),
                    detail: "包含非 ASCII 字符".to_string(),
                });
            }
            cleaned.push(ch.to_ascii_uppercase());
        }
        let bytes = cleaned.as_bytes();
        if bytes.len() != 12 {
            return Err(FlacSpecError::InvalidIsrcCode {
                raw: raw.to_string(),
                detail: format!("去除连字符后长度必须为 12 位，当前为 {} 位", bytes.len()),
            });
        }
        if !bytes[0..2].iter().all(u8::is_ascii_uppercase) {
            return Err(FlacSpecError::InvalidIsrcCode {
                raw: raw.to_string(),
                detail: "前 2 位国家代码必须为英文字母".to_string(),
            });
        }
        if !bytes[2..5].iter().all(u8::is_ascii_alphanumeric) {
            return Err(FlacSpecError::InvalidIsrcCode {
                raw: raw.to_string(),
                detail: "第 3 至 5 位注册者代码必须为字母或数字".to_string(),
            });
        }
        if !bytes[5..7].iter().all(u8::is_ascii_digit) {
            return Err(FlacSpecError::InvalidIsrcCode {
                raw: raw.to_string(),
                detail: "第 6 至 7 位年份代码必须为数字".to_string(),
            });
        }
        if !bytes[7..12].iter().all(u8::is_ascii_digit) {
            return Err(FlacSpecError::InvalidIsrcCode {
                raw: raw.to_string(),
                detail: "后 5 位指定代码必须为数字".to_string(),
            });
        }
        Ok(Self { canonical: cleaned })
    }

    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    pub fn formatted_hyphenated(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            &self.canonical[0..2],
            &self.canonical[2..5],
            &self.canonical[5..7],
            &self.canonical[7..12]
        )
    }
}

impl fmt::Display for IsrcCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VorbisCommentBlock {
    pub vendor: String,
    pub entries: Vec<VorbisCommentEntry>,
    pub fields: BTreeMap<String, Vec<String>>,
}

impl VorbisCommentBlock {
    pub fn new(vendor: impl Into<String>) -> Self {
        Self {
            vendor: vendor.into(),
            entries: Vec::new(),
            fields: BTreeMap::new(),
        }
    }

    pub fn add_tag(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), FlacSpecError> {
        let raw_key = key.into();
        validate_vorbis_field_name(&raw_key)?;
        let normalized_key = raw_key.to_ascii_uppercase();
        let value = value.into();
        self.fields
            .entry(normalized_key.clone())
            .or_default()
            .push(value.clone());
        self.entries.push(VorbisCommentEntry {
            raw_key,
            normalized_key,
            value,
        });
        Ok(())
    }

    pub fn get_first(&self, key: &str) -> Option<&str> {
        let normalized = key.to_ascii_uppercase();
        self.fields
            .get(&normalized)
            .and_then(|vals| vals.first())
            .map(String::as_str)
    }

    pub fn get_all(&self, key: &str) -> &[String] {
        let normalized = key.to_ascii_uppercase();
        match self.fields.get(&normalized) {
            Some(vals) => vals.as_slice(),
            None => &[],
        }
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, FlacSpecError> {
        let mut cursor = 0usize;
        let vendor_len = read_u32_le(bytes, &mut cursor, "厂商字符串长度")? as usize;
        let vendor_bytes = read_slice(bytes, &mut cursor, vendor_len, "厂商字符串内容")?;
        let vendor = String::from_utf8(vendor_bytes.to_vec()).map_err(|_| {
            FlacSpecError::VorbisInvalidUtf8 {
                context: "厂商字符串".to_string(),
            }
        })?;

        let count = read_u32_le(bytes, &mut cursor, "注释条目数量")? as usize;
        let mut block = Self::new(vendor);

        for index in 0..count {
            let entry_len = read_u32_le(bytes, &mut cursor, "注释条目长度")? as usize;
            let entry_bytes = read_slice(bytes, &mut cursor, entry_len, "注释条目内容")?;
            let entry_text = String::from_utf8(entry_bytes.to_vec()).map_err(|_| {
                FlacSpecError::VorbisInvalidUtf8 {
                    context: format!("第 {} 条注释", index),
                }
            })?;
            let eq_pos =
                entry_text
                    .find('=')
                    .ok_or_else(|| FlacSpecError::VorbisMissingDelimiter {
                        index,
                        raw_entry: entry_text.clone(),
                    })?;
            let raw_key = &entry_text[..eq_pos];
            let value = &entry_text[eq_pos + 1..];
            block.add_tag(raw_key.to_string(), value.to_string())?;
        }

        if cursor != bytes.len() {
            return Err(FlacSpecError::VorbisTrailingBytes {
                remaining_bytes: bytes.len() - cursor,
            });
        }

        Ok(block)
    }

    pub fn encode_bytes(&self) -> Result<Vec<u8>, FlacSpecError> {
        let mut out = Vec::new();
        let vendor_bytes = self.vendor.as_bytes();
        let vendor_len =
            u32::try_from(vendor_bytes.len()).map_err(|_| FlacSpecError::VorbisEncodeOverflow)?;
        out.extend_from_slice(&vendor_len.to_le_bytes());
        out.extend_from_slice(vendor_bytes);

        let entry_count =
            u32::try_from(self.entries.len()).map_err(|_| FlacSpecError::VorbisEncodeOverflow)?;
        out.extend_from_slice(&entry_count.to_le_bytes());

        for entry in &self.entries {
            validate_vorbis_field_name(&entry.raw_key)?;
            let pair = format!("{}={}", entry.raw_key, entry.value);
            let pair_bytes = pair.as_bytes();
            let pair_len =
                u32::try_from(pair_bytes.len()).map_err(|_| FlacSpecError::VorbisEncodeOverflow)?;
            out.extend_from_slice(&pair_len.to_le_bytes());
            out.extend_from_slice(pair_bytes);
        }

        Ok(out)
    }

    pub fn extract_replay_gain(&self) -> Result<ReplayGainTags, FlacSpecError> {
        let track_gain_db = match self.get_first("REPLAYGAIN_TRACK_GAIN") {
            Some(raw) => Some(parse_replay_gain_db("REPLAYGAIN_TRACK_GAIN", raw)?),
            None => None,
        };
        let track_peak = match self.get_first("REPLAYGAIN_TRACK_PEAK") {
            Some(raw) => Some(parse_replay_gain_peak("REPLAYGAIN_TRACK_PEAK", raw)?),
            None => None,
        };
        let album_gain_db = match self.get_first("REPLAYGAIN_ALBUM_GAIN") {
            Some(raw) => Some(parse_replay_gain_db("REPLAYGAIN_ALBUM_GAIN", raw)?),
            None => None,
        };
        let album_peak = match self.get_first("REPLAYGAIN_ALBUM_PEAK") {
            Some(raw) => Some(parse_replay_gain_peak("REPLAYGAIN_ALBUM_PEAK", raw)?),
            None => None,
        };
        let reference_loudness_db = match self.get_first("REPLAYGAIN_REFERENCE_LOUDNESS") {
            Some(raw) => Some(parse_replay_gain_db("REPLAYGAIN_REFERENCE_LOUDNESS", raw)?),
            None => None,
        };
        Ok(ReplayGainTags {
            track_gain_db,
            track_peak,
            album_gain_db,
            album_peak,
            reference_loudness_db,
        })
    }

    pub fn extract_isrc_tags(&self) -> Result<Vec<IsrcCode>, FlacSpecError> {
        let mut codes = Vec::new();
        for raw in self.get_all("ISRC") {
            codes.push(IsrcCode::parse(raw)?);
        }
        Ok(codes)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Md5IntegrityStatus {
    Verified,
    SignatureUnset,
    Mismatch {
        recorded_hex: String,
        computed_hex: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Md5VerificationReport {
    pub recorded_hex: String,
    pub computed_hex: String,
    pub status: Md5IntegrityStatus,
}

impl Md5VerificationReport {
    pub fn is_valid(&self, require_nonzero_signature: bool) -> bool {
        match self.status {
            Md5IntegrityStatus::Verified => true,
            Md5IntegrityStatus::SignatureUnset => !require_nonzero_signature,
            Md5IntegrityStatus::Mismatch { .. } => false,
        }
    }
}

pub fn verify_md5_digest(
    stream_info: &FlacStreamInfo,
    computed_md5: [u8; 16],
) -> Md5VerificationReport {
    let recorded_hex = format_md5_hex(&stream_info.md5_signature);
    let computed_hex = format_md5_hex(&computed_md5);
    let status = if !stream_info.has_md5_signature() {
        Md5IntegrityStatus::SignatureUnset
    } else if stream_info.md5_signature == computed_md5 {
        Md5IntegrityStatus::Verified
    } else {
        Md5IntegrityStatus::Mismatch {
            recorded_hex: recorded_hex.clone(),
            computed_hex: computed_hex.clone(),
        }
    };
    Md5VerificationReport {
        recorded_hex,
        computed_hex,
        status,
    }
}

pub fn verify_md5_integrity(
    stream_info: &FlacStreamInfo,
    unencoded_pcm_le_bytes: &[u8],
) -> Md5VerificationReport {
    let computed = compute_md5(unencoded_pcm_le_bytes);
    verify_md5_digest(stream_info, computed)
}

pub fn format_md5_hex(digest: &[u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for &byte in digest {
        out.push(nibble_to_lower_hex((byte >> 4) & 0x0F));
        out.push(nibble_to_lower_hex(byte & 0x0F));
    }
    out
}

pub fn parse_md5_hex(raw: &str) -> Result<[u8; 16], FlacSpecError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 32 {
        return Err(FlacSpecError::InvalidMd5Hex {
            raw: raw.to_string(),
            detail: format!("MD5 十六进制长度必须为 32 位，当前为 {} 位", bytes.len()),
        });
    }
    let mut out = [0u8; 16];
    for i in 0..16 {
        let hi = hex_digit_value(bytes[i * 2]).ok_or_else(|| FlacSpecError::InvalidMd5Hex {
            raw: raw.to_string(),
            detail: "包含非法十六进制字符".to_string(),
        })?;
        let lo = hex_digit_value(bytes[i * 2 + 1]).ok_or_else(|| FlacSpecError::InvalidMd5Hex {
            raw: raw.to_string(),
            detail: "包含非法十六进制字符".to_string(),
        })?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

pub fn compute_md5(data: &[u8]) -> [u8; 16] {
    let k: [u32; 64] = [
        0xd76a_a478,
        0xe8c7_b756,
        0x2420_70db,
        0xc1bd_ceee,
        0xf57c_0faf,
        0x4787_c62a,
        0xa830_4613,
        0xfd46_9501,
        0x6980_98d8,
        0x8b44_f7af,
        0xffff_5bb1,
        0x895c_d7be,
        0x6b90_1122,
        0xfd98_7193,
        0xa679_438e,
        0x49b4_0821,
        0xf61e_2562,
        0xc040_b340,
        0x265e_5a51,
        0xe9b6_c7aa,
        0xd62f_105d,
        0x0244_1453,
        0xd8a1_e681,
        0xe7d3_fbc8,
        0x21e1_cde6,
        0xc337_07d6,
        0xf4d5_0d87,
        0x455a_14ed,
        0xa9e3_e905,
        0xfcef_a3f8,
        0x676f_02d9,
        0x8d2a_4c8a,
        0xfffa_3942,
        0x8771_f681,
        0x6d9d_6122,
        0xfde5_380c,
        0xa4be_ea44,
        0x4bde_cfa9,
        0xf6bb_4b60,
        0xbebf_bc70,
        0x289b_7ec6,
        0xeaa1_27fa,
        0xd4ef_3085,
        0x0488_1d05,
        0xd9d4_d039,
        0xe6db_99e5,
        0x1fa2_7cf8,
        0xc4ac_5665,
        0xf429_2244,
        0x432a_ff97,
        0xab94_23a7,
        0xfc93_a039,
        0x655b_59c3,
        0x8f0c_cc92,
        0xffef_f47d,
        0x8584_5dd1,
        0x6fa8_7e4f,
        0xfe2c_e6e0,
        0xa301_4314,
        0x4e08_11a1,
        0xf753_7e82,
        0xbd3a_f235,
        0x2ad7_d2bb,
        0xeb86_d391,
    ];
    let shifts: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    for chunk in padded.chunks_exact(64) {
        let mut words = [0u32; 16];
        for i in 0..16 {
            let base = i * 4;
            words[i] = u32::from_le_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }

        let mut a = a0;
        let mut b = b0;
        let mut c = c0;
        let mut d = d0;

        for i in 0..64 {
            let (f, word_idx) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = a
                .wrapping_add(f)
                .wrapping_add(k[i])
                .wrapping_add(words[word_idx]);
            let rotated = temp.rotate_left(shifts[i]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(rotated);
        }

        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    digest
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedFlacMetadata {
    pub stream_info: FlacStreamInfo,
    pub seek_table: Option<SeekTable>,
    pub vorbis_comment: Option<VorbisCommentBlock>,
    pub audio_frames_offset: usize,
    pub block_order: Vec<MetadataBlockType>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlacAssetAuditReport {
    pub stream_info: FlacStreamInfo,
    pub seek_point_count: usize,
    pub placeholder_count: usize,
    pub replay_gain: Option<ReplayGainTags>,
    pub isrc_codes: Vec<IsrcCode>,
    pub tag_keys: BTreeSet<String>,
    pub md5_report: Option<Md5VerificationReport>,
    pub summary_text: String,
}

pub fn parse_flac_metadata_stream(bytes: &[u8]) -> Result<ParsedFlacMetadata, FlacSpecError> {
    if bytes.len() < 4 || bytes[0..4] != FLAC_STREAM_MARKER {
        return Err(FlacSpecError::InvalidStreamMarker);
    }

    let mut cursor = 4usize;
    let mut stream_info: Option<FlacStreamInfo> = None;
    let mut seek_table: Option<SeekTable> = None;
    let mut vorbis_comment: Option<VorbisCommentBlock> = None;
    let mut block_order = Vec::new();
    let mut saw_last = false;

    while cursor < bytes.len() {
        let header = MetadataBlockHeader::parse_bytes(&bytes[cursor..])?;
        cursor += 4;
        let payload_len = header.payload_length as usize;
        if cursor + payload_len > bytes.len() {
            return Err(FlacSpecError::TruncatedMetadataPayload {
                block_label: header.block_type.label_zh(),
                declared_bytes: payload_len,
                available_bytes: bytes.len() - cursor,
            });
        }
        let payload = &bytes[cursor..cursor + payload_len];
        cursor += payload_len;

        if block_order.is_empty() && header.block_type != MetadataBlockType::StreamInfo {
            return Err(FlacSpecError::FirstBlockNotStreamInfo {
                actual: header.block_type,
            });
        }
        block_order.push(header.block_type);

        match header.block_type {
            MetadataBlockType::StreamInfo => {
                if stream_info.is_some() {
                    return Err(FlacSpecError::DuplicateSingletonBlock {
                        block_type: MetadataBlockType::StreamInfo,
                    });
                }
                stream_info = Some(FlacStreamInfo::parse_bytes(payload)?);
            }
            MetadataBlockType::SeekTable => {
                if seek_table.is_some() {
                    return Err(FlacSpecError::DuplicateSingletonBlock {
                        block_type: MetadataBlockType::SeekTable,
                    });
                }
                seek_table = Some(SeekTable::parse_bytes(payload)?);
            }
            MetadataBlockType::VorbisComment => {
                if vorbis_comment.is_some() {
                    return Err(FlacSpecError::DuplicateSingletonBlock {
                        block_type: MetadataBlockType::VorbisComment,
                    });
                }
                vorbis_comment = Some(VorbisCommentBlock::parse_bytes(payload)?);
            }
            MetadataBlockType::Padding
            | MetadataBlockType::Application
            | MetadataBlockType::CueSheet
            | MetadataBlockType::Picture
            | MetadataBlockType::Reserved(_) => {}
        }

        if header.is_last {
            saw_last = true;
            break;
        }
    }

    if !saw_last {
        return Err(FlacSpecError::MissingLastMetadataFlag);
    }

    let info = stream_info.ok_or(FlacSpecError::MissingStreamInfoBlock)?;
    if let Some(ref table) = seek_table {
        table.validate_against_streaminfo(&info)?;
    }

    Ok(ParsedFlacMetadata {
        stream_info: info,
        seek_table,
        vorbis_comment,
        audio_frames_offset: cursor,
        block_order,
    })
}

pub fn audit_flac_asset(
    metadata: &ParsedFlacMetadata,
    unencoded_pcm_le_bytes: Option<&[u8]>,
    require_nonzero_md5: bool,
) -> Result<FlacAssetAuditReport, FlacSpecError> {
    metadata.stream_info.validate()?;
    if let Some(ref table) = metadata.seek_table {
        table.validate_against_streaminfo(&metadata.stream_info)?;
    }

    let (replay_gain, isrc_codes, tag_keys) = match &metadata.vorbis_comment {
        Some(vc) => {
            let rg = vc.extract_replay_gain()?;
            let isrcs = vc.extract_isrc_tags()?;
            let keys: BTreeSet<String> = vc.fields.keys().cloned().collect();
            (if rg.is_empty() { None } else { Some(rg) }, isrcs, keys)
        }
        None => (None, Vec::new(), BTreeSet::new()),
    };

    let md5_report = match unencoded_pcm_le_bytes {
        Some(pcm) => {
            let report = verify_md5_integrity(&metadata.stream_info, pcm);
            if !report.is_valid(require_nonzero_md5) {
                return Err(FlacSpecError::Md5IntegrityFailed {
                    recorded_hex: report.recorded_hex,
                    computed_hex: report.computed_hex,
                    signature_unset: matches!(report.status, Md5IntegrityStatus::SignatureUnset),
                });
            }
            Some(report)
        }
        None => {
            if require_nonzero_md5 && !metadata.stream_info.has_md5_signature() {
                return Err(FlacSpecError::Md5SignatureUnset);
            }
            None
        }
    };

    let (seek_point_count, placeholder_count) = match &metadata.seek_table {
        Some(table) => (table.valid_count(), table.placeholder_count()),
        None => (0, 0),
    };

    let summary_text = format!(
        "FLAC 校验通过：{}Hz / {}声道 / {}bit，总采样 {}，有效跳转点 {}（占位符 {}），ISRC {} 条，标签键 {} 个。",
        metadata.stream_info.sample_rate_hz,
        metadata.stream_info.channels,
        metadata.stream_info.bits_per_sample,
        metadata.stream_info.total_samples,
        seek_point_count,
        placeholder_count,
        isrc_codes.len(),
        tag_keys.len()
    );

    Ok(FlacAssetAuditReport {
        stream_info: metadata.stream_info,
        seek_point_count,
        placeholder_count,
        replay_gain,
        isrc_codes,
        tag_keys,
        md5_report,
        summary_text,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FlacSpecError {
    InvalidStreamMarker,
    TruncatedMetadataHeader {
        actual_bytes: usize,
    },
    InvalidMetadataBlockType {
        code: u8,
    },
    MetadataBlockLengthOverflow {
        length: u32,
    },
    TruncatedMetadataPayload {
        block_label: &'static str,
        declared_bytes: usize,
        available_bytes: usize,
    },
    FirstBlockNotStreamInfo {
        actual: MetadataBlockType,
    },
    DuplicateSingletonBlock {
        block_type: MetadataBlockType,
    },
    MissingLastMetadataFlag,
    MissingStreamInfoBlock,
    StreamInfoInvalidLength {
        actual_bytes: usize,
    },
    StreamInfoBlockSizeTooSmall {
        field_label: &'static str,
        actual: u16,
    },
    StreamInfoBlockSizeOrderInvalid {
        min_block_size: u16,
        max_block_size: u16,
    },
    StreamInfoFrameSizeOverflow {
        field_label: &'static str,
        actual: u32,
    },
    StreamInfoFrameSizeOrderInvalid {
        min_frame_size: u32,
        max_frame_size: u32,
    },
    StreamInfoInvalidSampleRate {
        sample_rate_hz: u32,
    },
    StreamInfoInvalidChannels {
        channels: u8,
    },
    StreamInfoInvalidBitsPerSample {
        bits_per_sample: u8,
    },
    StreamInfoTotalSamplesOverflow {
        total_samples: u64,
    },
    SeekTableInvalidByteLength {
        actual_bytes: usize,
    },
    SeekPointAfterPlaceholder {
        index: usize,
        sample_number: u64,
    },
    SeekPointZeroFrameSamples {
        index: usize,
        sample_number: u64,
    },
    SeekTableNotStrictlyIncreasing {
        index: usize,
        previous_sample: u64,
        current_sample: u64,
    },
    SeekTableOffsetRegression {
        index: usize,
        previous_offset: u64,
        current_offset: u64,
    },
    SeekPointExceedsMaxBlockSize {
        index: usize,
        frame_samples: u16,
        max_block_size: u16,
    },
    SeekPointOutOfStreamRange {
        index: usize,
        sample_number: u64,
        total_samples: u64,
    },
    VorbisTruncatedField {
        field_label: &'static str,
    },
    VorbisInvalidUtf8 {
        context: String,
    },
    VorbisMissingDelimiter {
        index: usize,
        raw_entry: String,
    },
    VorbisInvalidFieldName {
        field_name: String,
        detail: String,
    },
    VorbisTrailingBytes {
        remaining_bytes: usize,
    },
    VorbisEncodeOverflow,
    InvalidReplayGainValue {
        tag_name: &'static str,
        raw_value: String,
        detail: String,
    },
    InvalidIsrcCode {
        raw: String,
        detail: String,
    },
    InvalidMd5Hex {
        raw: String,
        detail: String,
    },
    Md5SignatureUnset,
    Md5IntegrityFailed {
        recorded_hex: String,
        computed_hex: String,
        signature_unset: bool,
    },
}

impl fmt::Display for FlacSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStreamMarker => {
                write!(f, "无效的 FLAC 文件头标识，缺少标准 fLaC 魔数")
            }
            Self::TruncatedMetadataHeader { actual_bytes } => {
                write!(
                    f,
                    "元数据块头部字节不足：需要 4 字节，实际仅 {} 字节",
                    actual_bytes
                )
            }
            Self::InvalidMetadataBlockType { code } => {
                write!(f, "无效的 FLAC 元数据块类型编码：{}", code)
            }
            Self::MetadataBlockLengthOverflow { length } => {
                write!(f, "元数据块负载长度超出 24 位无符号整数上限：{}", length)
            }
            Self::TruncatedMetadataPayload {
                block_label,
                declared_bytes,
                available_bytes,
            } => write!(
                f,
                "{}负载数据被截断：声明 {} 字节，实际剩余 {} 字节",
                block_label, declared_bytes, available_bytes
            ),
            Self::FirstBlockNotStreamInfo { actual } => write!(
                f,
                "FLAC 首个元数据块必须为流信息块（STREAMINFO），实际为{}",
                actual.label_zh()
            ),
            Self::DuplicateSingletonBlock { block_type } => {
                write!(f, "检测到重复的唯一元数据块：{}", block_type.label_zh())
            }
            Self::MissingLastMetadataFlag => {
                write!(f, "元数据块序列缺少末尾标志位（is_last）")
            }
            Self::MissingStreamInfoBlock => {
                write!(f, "FLAC 流缺少必需的 STREAMINFO 元数据块")
            }
            Self::StreamInfoInvalidLength { actual_bytes } => write!(
                f,
                "STREAMINFO 负载长度必须为 34 字节，实际为 {} 字节",
                actual_bytes
            ),
            Self::StreamInfoBlockSizeTooSmall {
                field_label,
                actual,
            } => write!(
                f,
                "STREAMINFO {}不能小于 16，当前为 {}",
                field_label, actual
            ),
            Self::StreamInfoBlockSizeOrderInvalid {
                min_block_size,
                max_block_size,
            } => write!(
                f,
                "STREAMINFO 最小块大小（{}）不能大于最大块大小（{}）",
                min_block_size, max_block_size
            ),
            Self::StreamInfoFrameSizeOverflow {
                field_label,
                actual,
            } => write!(
                f,
                "STREAMINFO {}超出 24 位上限（16777215），当前为 {}",
                field_label, actual
            ),
            Self::StreamInfoFrameSizeOrderInvalid {
                min_frame_size,
                max_frame_size,
            } => write!(
                f,
                "STREAMINFO 最小帧大小（{}）不能大于最大帧大小（{}）",
                min_frame_size, max_frame_size
            ),
            Self::StreamInfoInvalidSampleRate { sample_rate_hz } => write!(
                f,
                "STREAMINFO 采样率非法：{} Hz（有效范围 1 至 655350 Hz）",
                sample_rate_hz
            ),
            Self::StreamInfoInvalidChannels { channels } => {
                write!(f, "STREAMINFO 声道数非法：{}（有效范围 1 至 8）", channels)
            }
            Self::StreamInfoInvalidBitsPerSample { bits_per_sample } => write!(
                f,
                "STREAMINFO 采样位深非法：{} bit（有效范围 4 至 32 bit）",
                bits_per_sample
            ),
            Self::StreamInfoTotalSamplesOverflow { total_samples } => {
                write!(
                    f,
                    "STREAMINFO 总采样数超出 36 位整数上限：{}",
                    total_samples
                )
            }
            Self::SeekTableInvalidByteLength { actual_bytes } => write!(
                f,
                "SEEKTABLE 字节长度必须为 18 的整数倍，实际为 {} 字节",
                actual_bytes
            ),
            Self::SeekPointAfterPlaceholder {
                index,
                sample_number,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项在占位符之后出现有效跳转点（采样点 {}），违反规范",
                index, sample_number
            ),
            Self::SeekPointZeroFrameSamples {
                index,
                sample_number,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项（采样点 {}）的目标帧采样数不能为零",
                index, sample_number
            ),
            Self::SeekTableNotStrictlyIncreasing {
                index,
                previous_sample,
                current_sample,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项采样点未严格递增：前项 {}，当前项 {}",
                index, previous_sample, current_sample
            ),
            Self::SeekTableOffsetRegression {
                index,
                previous_offset,
                current_offset,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项字节偏移发生倒退：前项 {}，当前项 {}",
                index, previous_offset, current_offset
            ),
            Self::SeekPointExceedsMaxBlockSize {
                index,
                frame_samples,
                max_block_size,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项帧采样数（{}）超过 STREAMINFO 最大块大小（{}）",
                index, frame_samples, max_block_size
            ),
            Self::SeekPointOutOfStreamRange {
                index,
                sample_number,
                total_samples,
            } => write!(
                f,
                "SEEKTABLE 第 {} 项采样点（{}）超出总采样范围（{}）",
                index, sample_number, total_samples
            ),
            Self::VorbisTruncatedField { field_label } => {
                write!(f, "Vorbis Comment 块在读取{}时发生数据截断", field_label)
            }
            Self::VorbisInvalidUtf8 { context } => {
                write!(f, "Vorbis Comment {}不是有效的 UTF-8 编码", context)
            }
            Self::VorbisMissingDelimiter { index, raw_entry } => write!(
                f,
                "Vorbis Comment 第 {} 条注释缺少键值分隔符 '='：{}",
                index, raw_entry
            ),
            Self::VorbisInvalidFieldName { field_name, detail } => {
                write!(f, "Vorbis Comment 键名非法（{}）：{}", field_name, detail)
            }
            Self::VorbisTrailingBytes { remaining_bytes } => write!(
                f,
                "Vorbis Comment 块末尾存在未解析的多余字节：{} 字节",
                remaining_bytes
            ),
            Self::VorbisEncodeOverflow => {
                write!(f, "Vorbis Comment 编码长度超出 32 位无符号整数上限")
            }
            Self::InvalidReplayGainValue {
                tag_name,
                raw_value,
                detail,
            } => write!(
                f,
                "ReplayGain 标签 {} 数值无效（{}）：{}",
                tag_name, raw_value, detail
            ),
            Self::InvalidIsrcCode { raw, detail } => {
                write!(f, "ISRC 编码无效（{}）：{}", raw, detail)
            }
            Self::InvalidMd5Hex { raw, detail } => {
                write!(f, "MD5 十六进制摘要无效（{}）：{}", raw, detail)
            }
            Self::Md5SignatureUnset => {
                write!(f, "STREAMINFO 未设置有效的非零 MD5 完整性签名")
            }
            Self::Md5IntegrityFailed {
                recorded_hex,
                computed_hex,
                signature_unset,
            } => {
                if *signature_unset {
                    write!(
                        f,
                        "FLAC MD5 校验失败：STREAMINFO 签名为全零未设置（实际计算值为 {}）",
                        computed_hex
                    )
                } else {
                    write!(
                        f,
                        "FLAC MD5 完整性校验不匹配：头部记录 {}，实际计算 {}",
                        recorded_hex, computed_hex
                    )
                }
            }
        }
    }
}

impl Error for FlacSpecError {}

fn validate_vorbis_field_name(field_name: &str) -> Result<(), FlacSpecError> {
    if field_name.is_empty() {
        return Err(FlacSpecError::VorbisInvalidFieldName {
            field_name: field_name.to_string(),
            detail: "键名不能为空".to_string(),
        });
    }
    for b in field_name.bytes() {
        if !(0x20..=0x7D).contains(&b) || b == b'=' {
            return Err(FlacSpecError::VorbisInvalidFieldName {
                field_name: field_name.to_string(),
                detail: "仅允许 ASCII 0x20 至 0x7D 范围字符且不能包含 '='".to_string(),
            });
        }
    }
    Ok(())
}

fn read_u32_le(
    bytes: &[u8],
    cursor: &mut usize,
    field_label: &'static str,
) -> Result<u32, FlacSpecError> {
    let slice = read_slice(bytes, cursor, 4, field_label)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_slice<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    len: usize,
    field_label: &'static str,
) -> Result<&'a [u8], FlacSpecError> {
    let end = cursor
        .checked_add(len)
        .ok_or(FlacSpecError::VorbisTruncatedField { field_label })?;
    if end > bytes.len() {
        return Err(FlacSpecError::VorbisTruncatedField { field_label });
    }
    let slice = &bytes[*cursor..end];
    *cursor = end;
    Ok(slice)
}

fn parse_replay_gain_db(tag_name: &'static str, raw: &str) -> Result<f64, FlacSpecError> {
    let trimmed = raw.trim();
    let numeric_part =
        if trimmed.len() >= 2 && trimmed[trimmed.len() - 2..].eq_ignore_ascii_case("db") {
            trimmed[..trimmed.len() - 2].trim()
        } else {
            trimmed
        };
    if numeric_part.is_empty() {
        return Err(FlacSpecError::InvalidReplayGainValue {
            tag_name,
            raw_value: raw.to_string(),
            detail: "缺少有效分贝数值".to_string(),
        });
    }
    let parsed =
        numeric_part
            .parse::<f64>()
            .map_err(|_| FlacSpecError::InvalidReplayGainValue {
                tag_name,
                raw_value: raw.to_string(),
                detail: "无法解析为浮点数分贝值".to_string(),
            })?;
    if !parsed.is_finite() {
        return Err(FlacSpecError::InvalidReplayGainValue {
            tag_name,
            raw_value: raw.to_string(),
            detail: "分贝值必须为有限实数".to_string(),
        });
    }
    Ok(parsed)
}

fn parse_replay_gain_peak(tag_name: &'static str, raw: &str) -> Result<f64, FlacSpecError> {
    let trimmed = raw.trim();
    let parsed = trimmed
        .parse::<f64>()
        .map_err(|_| FlacSpecError::InvalidReplayGainValue {
            tag_name,
            raw_value: raw.to_string(),
            detail: "无法解析为浮点数峰值".to_string(),
        })?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(FlacSpecError::InvalidReplayGainValue {
            tag_name,
            raw_value: raw.to_string(),
            detail: "峰值必须为非负有限实数".to_string(),
        });
    }
    Ok(parsed)
}

fn nibble_to_lower_hex(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn hex_digit_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
