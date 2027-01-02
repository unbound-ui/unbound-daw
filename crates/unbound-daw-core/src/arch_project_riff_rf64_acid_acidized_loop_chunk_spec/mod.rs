use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FOURCC_RIFF: [u8; 4] = *b"RIFF";
const FOURCC_RF64: [u8; 4] = *b"RF64";
const FOURCC_WAVE: [u8; 4] = *b"WAVE";
const FOURCC_ACID: [u8; 4] = *b"acid";
const FOURCC_STRC: [u8; 4] = *b"strc";
const FOURCC_DS64: [u8; 4] = *b"ds64";
const FOURCC_DATA: [u8; 4] = *b"data";

const ACID_PAYLOAD_SIZE: usize = 24;
const STRC_HEADER_SIZE: usize = 28;
const STRC_ENTRY_SIZE: usize = 32;
const DS64_MIN_SIZE: usize = 24;
const MAX_SLICE_COUNT: usize = 65_536;

const FLAG_ONE_SHOT: u32 = 0x01;
const FLAG_ROOT_NOTE_SET: u32 = 0x02;
const FLAG_STRETCH_ON: u32 = 0x04;
const FLAG_DISK_BASED: u32 = 0x08;
const FLAG_ACIDIZER_HIGH_BIT: u32 = 0x10;

const SLICE_FLAG_TRANSIENT: u32 = 0x01;
const SLICE_FLAG_ALTERNATE: u32 = 0x02;

const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

#[derive(Debug, Clone, PartialEq)]
pub enum AcidParseError {
    ContainerTooShort {
        actual: usize,
        min_required: usize,
    },
    UnsupportedContainer {
        fourcc: [u8; 4],
    },
    InvalidFormType {
        fourcc: [u8; 4],
    },
    InvalidChunkLength {
        fourcc: [u8; 4],
        actual: usize,
        expected: usize,
    },
    InvalidRootNote {
        raw_value: u16,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidTempoBpm {
        bits: u32,
    },
    SliceCountTooLarge {
        count: u32,
        max_allowed: usize,
    },
    SliceTableTruncated {
        actual: usize,
        required: usize,
    },
    InvalidSliceStretchRatio {
        index: usize,
        bits: u32,
    },
    SliceOrderViolation {
        index: usize,
        prev_pos: u64,
        curr_pos: u64,
    },
    ChunkOverflow {
        fourcc: [u8; 4],
        offset: usize,
        size: u64,
        total: usize,
    },
    SizeArithmeticOverflow,
}

impl fmt::Display for AcidParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ContainerTooShort {
                actual,
                min_required,
            } => write!(
                f,
                "容器数据长度不足：实际 {actual} 字节，至少需要 {min_required} 字节"
            ),
            Self::UnsupportedContainer { fourcc } => {
                write!(f, "不支持的容器标识：{}", format_fourcc(*fourcc))
            }
            Self::InvalidFormType { fourcc } => {
                write!(f, "无效的波形表单类型：{}", format_fourcc(*fourcc))
            }
            Self::InvalidChunkLength {
                fourcc,
                actual,
                expected,
            } => write!(
                f,
                "数据块 {} 长度异常：实际 {actual} 字节，预期 {expected} 字节",
                format_fourcc(*fourcc)
            ),
            Self::InvalidRootNote { raw_value } => {
                write!(f, "根音 MIDI 编号超出范围（0..=127）：{raw_value}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号配置无效：分子 {numerator}，分母 {denominator}"),
            Self::InvalidTempoBpm { bits } => {
                write!(f, "速度 BPM 数值非法（非有限或为负）：位模式 0x{bits:08x}")
            }
            Self::SliceCountTooLarge { count, max_allowed } => {
                write!(f, "切片数量 {count} 超过安全上限 {max_allowed}")
            }
            Self::SliceTableTruncated { actual, required } => {
                write!(
                    f,
                    "切片表数据被截断：实际 {actual} 字节，至少需要 {required} 字节"
                )
            }
            Self::InvalidSliceStretchRatio { index, bits } => {
                write!(
                    f,
                    "切片索引 {index} 的伸缩比例非法（非有限或为负）：位模式 0x{bits:08x}"
                )
            }
            Self::SliceOrderViolation {
                index,
                prev_pos,
                curr_pos,
            } => write!(
                f,
                "切片位置未按单调非递减顺序排列：索引 {index}，前值 {prev_pos}，当前值 {curr_pos}"
            ),
            Self::ChunkOverflow {
                fourcc,
                offset,
                size,
                total,
            } => write!(
                f,
                "数据块 {} 越界：偏移 {offset}，长度 {size}，总长度 {total}",
                format_fourcc(*fourcc)
            ),
            Self::SizeArithmeticOverflow => write!(f, "数据块长度计算发生整数溢出"),
        }
    }
}

impl std::error::Error for AcidParseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcidPlaybackKind {
    Loop,
    OneShot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcidStretchMode {
    Disabled,
    OneShotBypass,
    Beatmapped,
    LoopStretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidChunkFlags {
    pub raw_flags: u32,
    pub one_shot: bool,
    pub root_note_set: bool,
    pub stretch_enabled: bool,
    pub disk_based: bool,
    pub acidizer_high_bit: bool,
}

impl AcidChunkFlags {
    pub fn from_raw(raw_flags: u32) -> Self {
        Self {
            raw_flags,
            one_shot: (raw_flags & FLAG_ONE_SHOT) != 0,
            root_note_set: (raw_flags & FLAG_ROOT_NOTE_SET) != 0,
            stretch_enabled: (raw_flags & FLAG_STRETCH_ON) != 0,
            disk_based: (raw_flags & FLAG_DISK_BASED) != 0,
            acidizer_high_bit: (raw_flags & FLAG_ACIDIZER_HIGH_BIT) != 0,
        }
    }

    pub fn playback_kind(&self) -> AcidPlaybackKind {
        if self.one_shot {
            AcidPlaybackKind::OneShot
        } else {
            AcidPlaybackKind::Loop
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidRootNote {
    pub midi_note: u8,
}

impl AcidRootNote {
    pub fn from_midi(midi_note: u8) -> Result<Self, AcidParseError> {
        if midi_note > 127 {
            return Err(AcidParseError::InvalidRootNote {
                raw_value: u16::from(midi_note),
            });
        }
        Ok(Self { midi_note })
    }

    pub fn pitch_class_name(&self) -> &'static str {
        PITCH_NAMES[usize::from(self.midi_note % 12)]
    }

    pub fn octave(&self) -> i8 {
        (self.midi_note / 12) as i8 - 1
    }

    pub fn label(&self) -> String {
        format!("{}{}", self.pitch_class_name(), self.octave())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcidTimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl AcidTimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, AcidParseError> {
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() {
            return Err(AcidParseError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(&self) -> u16 {
        self.numerator
    }

    pub fn is_compound(&self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcidMetadata {
    pub flags: AcidChunkFlags,
    pub raw_root_note: u16,
    pub root_note: Option<AcidRootNote>,
    pub reserved1: u16,
    pub reserved2: f32,
    pub num_beats: u32,
    pub time_signature: Option<AcidTimeSignature>,
    pub raw_meter_denominator: u16,
    pub raw_meter_numerator: u16,
    pub tempo_bpm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcidSliceEntry {
    pub slice_flags: u32,
    pub slice_id: u32,
    pub sample_position: u64,
    pub data_position: u64,
    pub stretch_ratio: f32,
    pub entry_flags: u32,
}

impl AcidSliceEntry {
    pub fn is_transient(&self) -> bool {
        (self.slice_flags & SLICE_FLAG_TRANSIENT) != 0
    }

    pub fn is_alternate(&self) -> bool {
        (self.slice_flags & SLICE_FLAG_ALTERNATE) != 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcidSliceTable {
    pub header_flags: u32,
    pub version_or_pad: u32,
    pub sample_position_mode: u32,
    pub header_bytes: u32,
    pub data_offset: u32,
    pub reserved_d: u32,
    pub entries: Vec<AcidSliceEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcidizedLoopSpec {
    pub container_kind: String,
    pub acid: Option<AcidMetadata>,
    pub strc: Option<AcidSliceTable>,
    pub stretch_mode: Option<AcidStretchMode>,
    pub chunk_order: Vec<String>,
    pub warnings: Vec<String>,
    pub diagnostics: BTreeMap<String, String>,
}

fn format_fourcc(fourcc: [u8; 4]) -> String {
    let mut out = String::with_capacity(4);
    for b in fourcc {
        if b.is_ascii_graphic() || b == b' ' {
            out.push(char::from(b));
        } else {
            out.push('.');
        }
    }
    out
}

fn read_u16_le(buf: &[u8], offset: usize) -> Result<u16, AcidParseError> {
    let end = offset
        .checked_add(2)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    let slice = buf
        .get(offset..end)
        .ok_or(AcidParseError::ContainerTooShort {
            actual: buf.len(),
            min_required: end,
        })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], offset: usize) -> Result<u32, AcidParseError> {
    let end = offset
        .checked_add(4)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    let slice = buf
        .get(offset..end)
        .ok_or(AcidParseError::ContainerTooShort {
            actual: buf.len(),
            min_required: end,
        })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(buf: &[u8], offset: usize) -> Result<u64, AcidParseError> {
    let end = offset
        .checked_add(8)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    let slice = buf
        .get(offset..end)
        .ok_or(AcidParseError::ContainerTooShort {
            actual: buf.len(),
            min_required: end,
        })?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32_le(buf: &[u8], offset: usize) -> Result<f32, AcidParseError> {
    let bits = read_u32_le(buf, offset)?;
    Ok(f32::from_bits(bits))
}

fn read_fourcc(buf: &[u8], offset: usize) -> Result<[u8; 4], AcidParseError> {
    let end = offset
        .checked_add(4)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    let slice = buf
        .get(offset..end)
        .ok_or(AcidParseError::ContainerTooShort {
            actual: buf.len(),
            min_required: end,
        })?;
    Ok([slice[0], slice[1], slice[2], slice[3]])
}

pub fn parse_acid_chunk(payload: &[u8]) -> Result<AcidMetadata, AcidParseError> {
    if payload.len() != ACID_PAYLOAD_SIZE {
        return Err(AcidParseError::InvalidChunkLength {
            fourcc: FOURCC_ACID,
            actual: payload.len(),
            expected: ACID_PAYLOAD_SIZE,
        });
    }

    let raw_flags = read_u32_le(payload, 0)?;
    let flags = AcidChunkFlags::from_raw(raw_flags);
    let raw_root_note = read_u16_le(payload, 4)?;
    let reserved1 = read_u16_le(payload, 6)?;
    let reserved2 = read_f32_le(payload, 8)?;
    let num_beats = read_u32_le(payload, 12)?;
    let raw_meter_denominator = read_u16_le(payload, 16)?;
    let raw_meter_numerator = read_u16_le(payload, 18)?;
    let tempo_bpm = read_f32_le(payload, 20)?;

    let root_note = if flags.root_note_set {
        if raw_root_note > 127 {
            return Err(AcidParseError::InvalidRootNote {
                raw_value: raw_root_note,
            });
        }
        Some(AcidRootNote::from_midi(raw_root_note as u8)?)
    } else if raw_root_note <= 127 && raw_root_note > 0 {
        Some(AcidRootNote::from_midi(raw_root_note as u8)?)
    } else {
        None
    };

    if !tempo_bpm.is_finite() || tempo_bpm < 0.0 {
        return Err(AcidParseError::InvalidTempoBpm {
            bits: tempo_bpm.to_bits(),
        });
    }

    let time_signature = if raw_meter_numerator == 0 && raw_meter_denominator == 0 {
        None
    } else {
        Some(AcidTimeSignature::new(
            raw_meter_numerator,
            raw_meter_denominator,
        )?)
    };

    Ok(AcidMetadata {
        flags,
        raw_root_note,
        root_note,
        reserved1,
        reserved2,
        num_beats,
        time_signature,
        raw_meter_denominator,
        raw_meter_numerator,
        tempo_bpm,
    })
}

pub fn encode_acid_chunk(meta: &AcidMetadata) -> [u8; ACID_PAYLOAD_SIZE] {
    let mut out = [0u8; ACID_PAYLOAD_SIZE];
    out[0..4].copy_from_slice(&meta.flags.raw_flags.to_le_bytes());
    out[4..6].copy_from_slice(&meta.raw_root_note.to_le_bytes());
    out[6..8].copy_from_slice(&meta.reserved1.to_le_bytes());
    out[8..12].copy_from_slice(&meta.reserved2.to_le_bytes());
    out[12..16].copy_from_slice(&meta.num_beats.to_le_bytes());
    out[16..18].copy_from_slice(&meta.raw_meter_denominator.to_le_bytes());
    out[18..20].copy_from_slice(&meta.raw_meter_numerator.to_le_bytes());
    out[20..24].copy_from_slice(&meta.tempo_bpm.to_le_bytes());
    out
}

pub fn parse_strc_chunk(payload: &[u8]) -> Result<AcidSliceTable, AcidParseError> {
    if payload.len() < STRC_HEADER_SIZE {
        return Err(AcidParseError::SliceTableTruncated {
            actual: payload.len(),
            required: STRC_HEADER_SIZE,
        });
    }

    let header_flags = read_u32_le(payload, 0)?;
    let num_slices = read_u32_le(payload, 4)?;
    let version_or_pad = read_u32_le(payload, 8)?;
    let sample_position_mode = read_u32_le(payload, 12)?;
    let header_bytes = read_u32_le(payload, 16)?;
    let data_offset = read_u32_le(payload, 20)?;
    let reserved_d = read_u32_le(payload, 24)?;

    let count = usize::try_from(num_slices).map_err(|_| AcidParseError::SliceCountTooLarge {
        count: num_slices,
        max_allowed: MAX_SLICE_COUNT,
    })?;
    if count > MAX_SLICE_COUNT {
        return Err(AcidParseError::SliceCountTooLarge {
            count: num_slices,
            max_allowed: MAX_SLICE_COUNT,
        });
    }

    let entries_bytes = count
        .checked_mul(STRC_ENTRY_SIZE)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    let required = STRC_HEADER_SIZE
        .checked_add(entries_bytes)
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;

    if payload.len() < required {
        return Err(AcidParseError::SliceTableTruncated {
            actual: payload.len(),
            required,
        });
    }

    let mut entries = Vec::with_capacity(count);
    for idx in 0..count {
        let base = STRC_HEADER_SIZE
            .checked_add(
                idx.checked_mul(STRC_ENTRY_SIZE)
                    .ok_or(AcidParseError::SizeArithmeticOverflow)?,
            )
            .ok_or(AcidParseError::SizeArithmeticOverflow)?;

        let slice_flags = read_u32_le(payload, base)?;
        let slice_id = read_u32_le(payload, base + 4)?;
        let sample_position = read_u64_le(payload, base + 8)?;
        let data_position = read_u64_le(payload, base + 16)?;
        let stretch_ratio = read_f32_le(payload, base + 24)?;
        let entry_flags = read_u32_le(payload, base + 28)?;

        if !stretch_ratio.is_finite() || stretch_ratio < 0.0 {
            return Err(AcidParseError::InvalidSliceStretchRatio {
                index: idx,
                bits: stretch_ratio.to_bits(),
            });
        }

        entries.push(AcidSliceEntry {
            slice_flags,
            slice_id,
            sample_position,
            data_position,
            stretch_ratio,
            entry_flags,
        });
    }

    Ok(AcidSliceTable {
        header_flags,
        version_or_pad,
        sample_position_mode,
        header_bytes,
        data_offset,
        reserved_d,
        entries,
    })
}

pub fn encode_strc_chunk(table: &AcidSliceTable) -> Result<Vec<u8>, AcidParseError> {
    let count = table.entries.len();
    if count > MAX_SLICE_COUNT {
        let count_u32 = u32::try_from(count).unwrap_or(u32::MAX);
        return Err(AcidParseError::SliceCountTooLarge {
            count: count_u32,
            max_allowed: MAX_SLICE_COUNT,
        });
    }
    let count_u32 = u32::try_from(count).map_err(|_| AcidParseError::SizeArithmeticOverflow)?;
    let total = STRC_HEADER_SIZE
        .checked_add(
            count
                .checked_mul(STRC_ENTRY_SIZE)
                .ok_or(AcidParseError::SizeArithmeticOverflow)?,
        )
        .ok_or(AcidParseError::SizeArithmeticOverflow)?;

    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&table.header_flags.to_le_bytes());
    out.extend_from_slice(&count_u32.to_le_bytes());
    out.extend_from_slice(&table.version_or_pad.to_le_bytes());
    out.extend_from_slice(&table.sample_position_mode.to_le_bytes());
    out.extend_from_slice(&table.header_bytes.to_le_bytes());
    out.extend_from_slice(&table.data_offset.to_le_bytes());
    out.extend_from_slice(&table.reserved_d.to_le_bytes());

    for entry in &table.entries {
        out.extend_from_slice(&entry.slice_flags.to_le_bytes());
        out.extend_from_slice(&entry.slice_id.to_le_bytes());
        out.extend_from_slice(&entry.sample_position.to_le_bytes());
        out.extend_from_slice(&entry.data_position.to_le_bytes());
        out.extend_from_slice(&entry.stretch_ratio.to_le_bytes());
        out.extend_from_slice(&entry.entry_flags.to_le_bytes());
    }

    Ok(out)
}

pub fn validate_slice_monotonic_order(table: &AcidSliceTable) -> Result<(), AcidParseError> {
    let mut prev: Option<u64> = None;
    for (idx, entry) in table.entries.iter().enumerate() {
        if let Some(prev_pos) = prev
            && entry.sample_position < prev_pos
        {
            return Err(AcidParseError::SliceOrderViolation {
                index: idx,
                prev_pos,
                curr_pos: entry.sample_position,
            });
        }
        prev = Some(entry.sample_position);
    }
    Ok(())
}

pub fn collect_slice_positions(table: &AcidSliceTable) -> BTreeSet<u64> {
    let mut set = BTreeSet::new();
    for entry in &table.entries {
        set.insert(entry.sample_position);
    }
    set
}

pub fn derive_stretch_mode(meta: &AcidMetadata, has_slices: bool) -> AcidStretchMode {
    if meta.flags.one_shot {
        AcidStretchMode::OneShotBypass
    } else if !meta.flags.stretch_enabled {
        AcidStretchMode::Disabled
    } else if has_slices {
        AcidStretchMode::Beatmapped
    } else {
        AcidStretchMode::LoopStretch
    }
}

pub fn estimate_duration_seconds(meta: &AcidMetadata) -> Option<f64> {
    if meta.num_beats == 0 || meta.tempo_bpm <= 0.0 || !meta.tempo_bpm.is_finite() {
        return None;
    }
    Some(f64::from(meta.num_beats) * 60.0 / f64::from(meta.tempo_bpm))
}

pub fn estimate_samples_per_beat(meta: &AcidMetadata, sample_rate_hz: u32) -> Option<f64> {
    if sample_rate_hz == 0 || meta.tempo_bpm <= 0.0 || !meta.tempo_bpm.is_finite() {
        return None;
    }
    Some(f64::from(sample_rate_hz) * 60.0 / f64::from(meta.tempo_bpm))
}

pub fn parse_riff_acidized_metadata(bytes: &[u8]) -> Result<AcidizedLoopSpec, AcidParseError> {
    if bytes.len() < 12 {
        return Err(AcidParseError::ContainerTooShort {
            actual: bytes.len(),
            min_required: 12,
        });
    }

    let container = read_fourcc(bytes, 0)?;
    if container != FOURCC_RIFF && container != FOURCC_RF64 {
        return Err(AcidParseError::UnsupportedContainer { fourcc: container });
    }
    let form_type = read_fourcc(bytes, 8)?;
    if form_type != FOURCC_WAVE {
        return Err(AcidParseError::InvalidFormType { fourcc: form_type });
    }

    let mut offset: usize = 12;
    let mut ds64_data_size: Option<u64> = None;
    let mut acid: Option<AcidMetadata> = None;
    let mut strc: Option<AcidSliceTable> = None;
    let mut chunk_order = Vec::new();
    let mut warnings = Vec::new();

    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < 8 {
            warnings.push(format!(
                "容器末尾存在不足 8 字节的尾随填充数据（{remaining} 字节），已忽略"
            ));
            break;
        }

        let chunk_id = read_fourcc(bytes, offset)?;
        let raw_size = read_u32_le(bytes, offset + 4)?;
        let payload_start = offset
            .checked_add(8)
            .ok_or(AcidParseError::SizeArithmeticOverflow)?;

        let effective_size: u64 = if container == FOURCC_RF64
            && chunk_id == FOURCC_DATA
            && raw_size == u32::MAX
            && let Some(sz) = ds64_data_size
        {
            sz
        } else {
            u64::from(raw_size)
        };

        let size_usize =
            usize::try_from(effective_size).map_err(|_| AcidParseError::ChunkOverflow {
                fourcc: chunk_id,
                offset: payload_start,
                size: effective_size,
                total: bytes.len(),
            })?;
        let payload_end =
            payload_start
                .checked_add(size_usize)
                .ok_or(AcidParseError::ChunkOverflow {
                    fourcc: chunk_id,
                    offset: payload_start,
                    size: effective_size,
                    total: bytes.len(),
                })?;

        if payload_end > bytes.len() {
            return Err(AcidParseError::ChunkOverflow {
                fourcc: chunk_id,
                offset: payload_start,
                size: effective_size,
                total: bytes.len(),
            });
        }

        let payload = &bytes[payload_start..payload_end];
        chunk_order.push(format_fourcc(chunk_id));

        if chunk_id == FOURCC_DS64 && payload.len() >= DS64_MIN_SIZE {
            ds64_data_size = Some(read_u64_le(payload, 8)?);
        } else if chunk_id == FOURCC_ACID {
            let parsed = parse_acid_chunk(payload)?;
            if acid.is_some() {
                warnings.push("检测到重复的 acid 数据块，已采用最后出现的定义".to_string());
            }
            acid = Some(parsed);
        } else if chunk_id == FOURCC_STRC {
            let parsed = parse_strc_chunk(payload)?;
            if strc.is_some() {
                warnings.push("检测到重复的 strc 数据块，已采用最后出现的定义".to_string());
            }
            strc = Some(parsed);
        }

        let pad = if size_usize % 2 == 1 { 1 } else { 0 };
        offset = payload_end
            .checked_add(pad)
            .ok_or(AcidParseError::SizeArithmeticOverflow)?;
    }

    let has_slices = strc.as_ref().is_some_and(|t| !t.entries.is_empty());
    let stretch_mode = acid.as_ref().map(|m| derive_stretch_mode(m, has_slices));

    let mut spec = AcidizedLoopSpec {
        container_kind: format_fourcc(container),
        acid,
        strc,
        stretch_mode,
        chunk_order,
        warnings,
        diagnostics: BTreeMap::new(),
    };
    spec.diagnostics = summarize_acid_spec(&spec);

    Ok(spec)
}

pub fn summarize_acid_spec(spec: &AcidizedLoopSpec) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("container".to_string(), spec.container_kind.clone());
    map.insert(
        "chunk_count".to_string(),
        spec.chunk_order.len().to_string(),
    );

    if let Some(meta) = &spec.acid {
        let kind_label = match meta.flags.playback_kind() {
            AcidPlaybackKind::Loop => "loop",
            AcidPlaybackKind::OneShot => "one_shot",
        };
        map.insert("playback_kind".to_string(), kind_label.to_string());
        map.insert("num_beats".to_string(), meta.num_beats.to_string());
        map.insert("tempo_bpm".to_string(), format!("{:.2}", meta.tempo_bpm));
        if let Some(note) = &meta.root_note {
            map.insert("root_note".to_string(), note.label());
        }
        if let Some(sig) = &meta.time_signature {
            map.insert(
                "time_signature".to_string(),
                format!("{}/{}", sig.numerator, sig.denominator),
            );
        }
    }

    if let Some(table) = &spec.strc {
        map.insert("slice_count".to_string(), table.entries.len().to_string());
    }

    if let Some(mode) = spec.stretch_mode {
        let label = match mode {
            AcidStretchMode::Disabled => "disabled",
            AcidStretchMode::OneShotBypass => "one_shot_bypass",
            AcidStretchMode::Beatmapped => "beatmapped",
            AcidStretchMode::LoopStretch => "loop_stretch",
        };
        map.insert("stretch_mode".to_string(), label.to_string());
    }

    map
}

#[cfg(test)]
mod tests;
