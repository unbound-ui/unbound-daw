use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CUE_CHUNK_ID: [u8; 4] = *b"cue ";
const SMPL_CHUNK_ID: [u8; 4] = *b"smpl";
const DATA_CHUNK_ID: [u8; 4] = *b"data";
const RIFF_HEADER_LEN: usize = 8;
const CUE_HEADER_LEN: usize = 4;
const CUE_POINT_RECORD_LEN: usize = 24;
const SMPL_HEADER_LEN: usize = 36;
const SAMPLE_LOOP_RECORD_LEN: usize = 24;
const MAX_MIDI_NOTE: u8 = 127;
const PITCH_FRACTION_SCALE: f64 = 4_294_967_296.0;
const NANOS_PER_SECOND: u64 = 1_000_000_000;

#[derive(Debug, Clone, PartialEq)]
pub enum WavCueSmplError {
    InvalidChunkId {
        expected: [u8; 4],
        actual: [u8; 4],
    },
    TruncatedBuffer {
        expected_min: usize,
        actual: usize,
    },
    DeclaredSizeMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidPaddingByte {
        byte: u8,
    },
    TrailingBytesRemaining {
        remaining: usize,
    },
    DuplicateCueId {
        id: u32,
    },
    CuePointNotFound {
        id: u32,
    },
    CueSampleOffsetOutOfBounds {
        id: u32,
        offset: u32,
        total_frames: u32,
    },
    CuePositionMismatch {
        id: u32,
        position: u32,
        sample_offset: u32,
    },
    CueChunkIdInvalid {
        id: u32,
        fcc_chunk: [u8; 4],
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidSamplePeriod {
        sample_period_ns: u32,
    },
    InvalidMidiUnityNote {
        note: u8,
    },
    InvalidPitchFractionCents {
        cents: f64,
    },
    InvalidSmpteFormat {
        raw: u32,
    },
    InvalidSmpteOffset {
        hours: i8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        max_frames: u8,
    },
    UnsupportedLoopType {
        raw: u32,
    },
    DuplicateLoopId {
        id: u32,
    },
    LoopNotFound {
        id: u32,
    },
    InvalidLoopRange {
        id: u32,
        start_frame: u32,
        end_frame: u32,
    },
    LoopOutOfBounds {
        id: u32,
        start_frame: u32,
        end_frame: u32,
        total_frames: u32,
    },
    LoopCueReferenceMissing {
        loop_id: u32,
    },
    LengthOverflow {
        actual: usize,
    },
}

impl fmt::Display for WavCueSmplError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChunkId { expected, actual } => {
                write!(f, "无效的块标识：期望 {:?}，实际为 {:?}", expected, actual)
            }
            Self::TruncatedBuffer {
                expected_min,
                actual,
            } => write!(
                f,
                "缓冲区长度不足：至少需要 {} 字节，实际仅 {} 字节",
                expected_min, actual
            ),
            Self::DeclaredSizeMismatch { declared, actual } => write!(
                f,
                "声明的块长度与实际载荷不符：声明 {} 字节，实际 {} 字节",
                declared, actual
            ),
            Self::InvalidPaddingByte { byte } => {
                write!(f, "偶数对齐填充字节必须为零，实际为 0x{:02X}", byte)
            }
            Self::TrailingBytesRemaining { remaining } => {
                write!(f, "解码完成后仍存在 {} 字节多余尾随数据", remaining)
            }
            Self::DuplicateCueId { id } => write!(f, "提示点编号 {} 已存在，不允许重复", id),
            Self::CuePointNotFound { id } => write!(f, "未找到编号为 {} 的提示点", id),
            Self::CueSampleOffsetOutOfBounds {
                id,
                offset,
                total_frames,
            } => write!(
                f,
                "提示点 {} 的采样偏移 {} 超出总帧数 {} 的有效范围",
                id, offset, total_frames
            ),
            Self::CuePositionMismatch {
                id,
                position,
                sample_offset,
            } => write!(
                f,
                "提示点 {} 的播放位置 {} 与采样偏移 {} 不一致",
                id, position, sample_offset
            ),
            Self::CueChunkIdInvalid { id, fcc_chunk } => write!(
                f,
                "提示点 {} 的关联数据块标识 {:?} 包含非可打印字符",
                id, fcc_chunk
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{} 赫兹，必须大于零", sample_rate_hz)
            }
            Self::InvalidSamplePeriod { sample_period_ns } => {
                write!(f, "无效的采样周期：{} 纳秒，必须大于零", sample_period_ns)
            }
            Self::InvalidMidiUnityNote { note } => {
                write!(f, "无效的主音高编号：{}，允许范围为 0 到 127", note)
            }
            Self::InvalidPitchFractionCents { cents } => write!(
                f,
                "无效的音分微调值：{}，必须为有限数且处于 [0.0, 100.0) 区间",
                cents
            ),
            Self::InvalidSmpteFormat { raw } => {
                write!(f, "不支持的时间码格式值：{}，仅支持 0、24、25、29、30", raw)
            }
            Self::InvalidSmpteOffset {
                hours,
                minutes,
                seconds,
                frames,
                max_frames,
            } => write!(
                f,
                "无效的时间码偏移：{}:{}:{}:{}（当前格式最大帧序号为 {}）",
                hours, minutes, seconds, frames, max_frames
            ),
            Self::UnsupportedLoopType { raw } => {
                write!(f, "不支持的循环方向类型值：{}，仅支持 0、1、2", raw)
            }
            Self::DuplicateLoopId { id } => write!(f, "循环区间编号 {} 已存在，不允许重复", id),
            Self::LoopNotFound { id } => write!(f, "未找到编号为 {} 的循环区间", id),
            Self::InvalidLoopRange {
                id,
                start_frame,
                end_frame,
            } => write!(
                f,
                "循环区间 {} 的起止范围无效：起始帧 {} 必须小于结束帧 {}",
                id, start_frame, end_frame
            ),
            Self::LoopOutOfBounds {
                id,
                start_frame,
                end_frame,
                total_frames,
            } => write!(
                f,
                "循环区间 {} 的范围 [{}..={}] 超出总帧数 {} 的边界",
                id, start_frame, end_frame, total_frames
            ),
            Self::LoopCueReferenceMissing { loop_id } => {
                write!(f, "循环区间 {} 未在提示点表中找到对应的标记点编号", loop_id)
            }
            Self::LengthOverflow { actual } => {
                write!(f, "数据长度 {} 超出 32 位无符号整数上限", actual)
            }
        }
    }
}

impl Error for WavCueSmplError {}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, WavCueSmplError> {
    let end = offset.saturating_add(4);
    if end > bytes.len() {
        return Err(WavCueSmplError::TruncatedBuffer {
            expected_min: end,
            actual: bytes.len(),
        });
    }
    let arr = [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ];
    Ok(u32::from_le_bytes(arr))
}

fn read_fourcc(bytes: &[u8], offset: usize) -> Result<[u8; 4], WavCueSmplError> {
    let end = offset.saturating_add(4);
    if end > bytes.len() {
        return Err(WavCueSmplError::TruncatedBuffer {
            expected_min: end,
            actual: bytes.len(),
        });
    }
    Ok([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

fn checked_u32_len(len: usize) -> Result<u32, WavCueSmplError> {
    u32::try_from(len).map_err(|_| WavCueSmplError::LengthOverflow { actual: len })
}

fn is_printable_fourcc(fcc: [u8; 4]) -> bool {
    fcc.iter().all(|b| (0x20..=0x7E).contains(b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiffChunkFrame {
    pub id: [u8; 4],
    pub payload: Vec<u8>,
}

impl RiffChunkFrame {
    pub fn new(id: [u8; 4], payload: Vec<u8>) -> Self {
        Self { id, payload }
    }

    pub fn needs_padding(&self) -> bool {
        self.payload.len() % 2 == 1
    }

    pub fn encoded_len(&self) -> usize {
        RIFF_HEADER_LEN + self.payload.len() + usize::from(self.needs_padding())
    }

    pub fn encode(&self) -> Result<Vec<u8>, WavCueSmplError> {
        let size = checked_u32_len(self.payload.len())?;
        let mut out = Vec::with_capacity(self.encoded_len());
        out.extend_from_slice(&self.id);
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&self.payload);
        if self.needs_padding() {
            out.push(0);
        }
        Ok(out)
    }

    pub fn decode_one(bytes: &[u8]) -> Result<(Self, usize), WavCueSmplError> {
        if bytes.len() < RIFF_HEADER_LEN {
            return Err(WavCueSmplError::TruncatedBuffer {
                expected_min: RIFF_HEADER_LEN,
                actual: bytes.len(),
            });
        }
        let id = read_fourcc(bytes, 0)?;
        let declared = read_u32_le(bytes, 4)? as usize;
        let payload_end = RIFF_HEADER_LEN.saturating_add(declared);
        let pad_len = declared % 2;
        let total_needed = payload_end.saturating_add(pad_len);
        if bytes.len() < total_needed {
            return Err(WavCueSmplError::TruncatedBuffer {
                expected_min: total_needed,
                actual: bytes.len(),
            });
        }
        if pad_len == 1 && bytes[payload_end] != 0 {
            return Err(WavCueSmplError::InvalidPaddingByte {
                byte: bytes[payload_end],
            });
        }
        let payload = bytes[RIFF_HEADER_LEN..payload_end].to_vec();
        Ok((Self { id, payload }, total_needed))
    }

    pub fn encode_sequence(frames: &[Self]) -> Result<Vec<u8>, WavCueSmplError> {
        let total_cap: usize = frames.iter().map(Self::encoded_len).sum();
        let mut out = Vec::with_capacity(total_cap);
        for frame in frames {
            out.extend_from_slice(&frame.encode()?);
        }
        Ok(out)
    }

    pub fn decode_sequence(bytes: &[u8]) -> Result<Vec<Self>, WavCueSmplError> {
        let mut frames = Vec::new();
        let mut cursor = 0usize;
        while cursor < bytes.len() {
            let (frame, consumed) = Self::decode_one(&bytes[cursor..])?;
            frames.push(frame);
            cursor += consumed;
        }
        Ok(frames)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuePoint {
    pub id: u32,
    pub position: u32,
    pub fcc_chunk: [u8; 4],
    pub chunk_start: u32,
    pub block_start: u32,
    pub sample_offset: u32,
}

impl CuePoint {
    pub fn new_pcm(id: u32, sample_offset: u32) -> Self {
        Self {
            id,
            position: sample_offset,
            fcc_chunk: DATA_CHUNK_ID,
            chunk_start: 0,
            block_start: 0,
            sample_offset,
        }
    }

    pub fn validate_against_frames(
        &self,
        total_frames: u32,
        require_position_match: bool,
    ) -> Result<(), WavCueSmplError> {
        if !is_printable_fourcc(self.fcc_chunk) {
            return Err(WavCueSmplError::CueChunkIdInvalid {
                id: self.id,
                fcc_chunk: self.fcc_chunk,
            });
        }
        if self.sample_offset >= total_frames {
            return Err(WavCueSmplError::CueSampleOffsetOutOfBounds {
                id: self.id,
                offset: self.sample_offset,
                total_frames,
            });
        }
        if require_position_match && self.position != self.sample_offset {
            return Err(WavCueSmplError::CuePositionMismatch {
                id: self.id,
                position: self.position,
                sample_offset: self.sample_offset,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CueChunk {
    points: BTreeMap<u32, CuePoint>,
}

impl CueChunk {
    pub fn new() -> Self {
        Self {
            points: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn get(&self, id: u32) -> Option<&CuePoint> {
        self.points.get(&id)
    }

    pub fn ids(&self) -> BTreeSet<u32> {
        self.points.keys().copied().collect()
    }

    pub fn insert(&mut self, point: CuePoint) -> Result<(), WavCueSmplError> {
        if self.points.contains_key(&point.id) {
            return Err(WavCueSmplError::DuplicateCueId { id: point.id });
        }
        self.points.insert(point.id, point);
        Ok(())
    }

    pub fn upsert(&mut self, point: CuePoint) -> Option<CuePoint> {
        self.points.insert(point.id, point)
    }

    pub fn update_offset(
        &mut self,
        id: u32,
        new_offset: u32,
        sync_position: bool,
    ) -> Result<(), WavCueSmplError> {
        let Some(point) = self.points.get_mut(&id) else {
            return Err(WavCueSmplError::CuePointNotFound { id });
        };
        point.sample_offset = new_offset;
        if sync_position {
            point.position = new_offset;
        }
        Ok(())
    }

    pub fn remove(&mut self, id: u32) -> Result<CuePoint, WavCueSmplError> {
        self.points
            .remove(&id)
            .ok_or(WavCueSmplError::CuePointNotFound { id })
    }

    pub fn ordered_by_sample_offset(&self) -> Vec<&CuePoint> {
        let mut items: Vec<&CuePoint> = self.points.values().collect();
        items.sort_by_key(|p| (p.sample_offset, p.id));
        items
    }

    pub fn validate_all(
        &self,
        total_frames: u32,
        require_position_match: bool,
    ) -> Result<(), WavCueSmplError> {
        for point in self.points.values() {
            point.validate_against_frames(total_frames, require_position_match)?;
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, WavCueSmplError> {
        let count = checked_u32_len(self.points.len())?;
        let mut out = Vec::with_capacity(CUE_HEADER_LEN + self.points.len() * CUE_POINT_RECORD_LEN);
        out.extend_from_slice(&count.to_le_bytes());
        for point in self.points.values() {
            out.extend_from_slice(&point.id.to_le_bytes());
            out.extend_from_slice(&point.position.to_le_bytes());
            out.extend_from_slice(&point.fcc_chunk);
            out.extend_from_slice(&point.chunk_start.to_le_bytes());
            out.extend_from_slice(&point.block_start.to_le_bytes());
            out.extend_from_slice(&point.sample_offset.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, WavCueSmplError> {
        if payload.len() < CUE_HEADER_LEN {
            return Err(WavCueSmplError::TruncatedBuffer {
                expected_min: CUE_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let count = read_u32_le(payload, 0)? as usize;
        let expected_len =
            CUE_HEADER_LEN.saturating_add(count.saturating_mul(CUE_POINT_RECORD_LEN));
        if payload.len() != expected_len {
            return Err(WavCueSmplError::DeclaredSizeMismatch {
                declared: expected_len,
                actual: payload.len(),
            });
        }
        let mut chunk = Self::new();
        let mut offset = CUE_HEADER_LEN;
        for _ in 0..count {
            let id = read_u32_le(payload, offset)?;
            let position = read_u32_le(payload, offset + 4)?;
            let fcc_chunk = read_fourcc(payload, offset + 8)?;
            let chunk_start = read_u32_le(payload, offset + 12)?;
            let block_start = read_u32_le(payload, offset + 16)?;
            let sample_offset = read_u32_le(payload, offset + 20)?;
            chunk.insert(CuePoint {
                id,
                position,
                fcc_chunk,
                chunk_start,
                block_start,
                sample_offset,
            })?;
            offset += CUE_POINT_RECORD_LEN;
        }
        Ok(chunk)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, WavCueSmplError> {
        RiffChunkFrame::new(CUE_CHUNK_ID, self.encode_payload()?).encode()
    }

    pub fn decode_riff_chunk(bytes: &[u8]) -> Result<Self, WavCueSmplError> {
        let (frame, consumed) = RiffChunkFrame::decode_one(bytes)?;
        if consumed != bytes.len() {
            return Err(WavCueSmplError::TrailingBytesRemaining {
                remaining: bytes.len() - consumed,
            });
        }
        if frame.id != CUE_CHUNK_ID {
            return Err(WavCueSmplError::InvalidChunkId {
                expected: CUE_CHUNK_ID,
                actual: frame.id,
            });
        }
        Self::decode_payload(&frame.payload)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFormat {
    None,
    Fps24,
    Fps25,
    Fps30Drop,
    Fps30,
}

impl SmpteFormat {
    pub fn from_raw(raw: u32) -> Result<Self, WavCueSmplError> {
        match raw {
            0 => Ok(Self::None),
            24 => Ok(Self::Fps24),
            25 => Ok(Self::Fps25),
            29 => Ok(Self::Fps30Drop),
            30 => Ok(Self::Fps30),
            _ => Err(WavCueSmplError::InvalidSmpteFormat { raw }),
        }
    }

    pub fn to_raw(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30Drop => 29,
            Self::Fps30 => 30,
        }
    }

    pub fn max_frame_index(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Fps24 => 23,
            Self::Fps25 => 24,
            Self::Fps30Drop | Self::Fps30 => 29,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteOffset {
    pub hours: i8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl SmpteOffset {
    pub fn zero() -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
        }
    }

    pub fn new(
        hours: i8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        format: SmpteFormat,
    ) -> Result<Self, WavCueSmplError> {
        let offset = Self {
            hours,
            minutes,
            seconds,
            frames,
        };
        offset.validate(format)?;
        Ok(offset)
    }

    pub fn validate(&self, format: SmpteFormat) -> Result<(), WavCueSmplError> {
        let max_frames = format.max_frame_index();
        let valid_hours = (-23..=23).contains(&self.hours);
        let valid_minutes = self.minutes <= 59;
        let valid_seconds = self.seconds <= 59;
        let valid_frames = self.frames <= max_frames;
        let none_must_be_zero = format != SmpteFormat::None
            || (self.hours == 0 && self.minutes == 0 && self.seconds == 0 && self.frames == 0);
        if !(valid_hours && valid_minutes && valid_seconds && valid_frames && none_must_be_zero) {
            return Err(WavCueSmplError::InvalidSmpteOffset {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
                max_frames,
            });
        }
        Ok(())
    }

    pub fn to_raw_u32(self) -> u32 {
        u32::from_le_bytes([self.hours as u8, self.minutes, self.seconds, self.frames])
    }

    pub fn from_raw_u32(raw: u32, format: SmpteFormat) -> Result<Self, WavCueSmplError> {
        let bytes = raw.to_le_bytes();
        Self::new(bytes[0] as i8, bytes[1], bytes[2], bytes[3], format)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopDirection {
    Forward,
    PingPong,
    Backward,
}

impl LoopDirection {
    pub fn from_raw(raw: u32) -> Result<Self, WavCueSmplError> {
        match raw {
            0 => Ok(Self::Forward),
            1 => Ok(Self::PingPong),
            2 => Ok(Self::Backward),
            _ => Err(WavCueSmplError::UnsupportedLoopType { raw }),
        }
    }

    pub fn to_raw(self) -> u32 {
        match self {
            Self::Forward => 0,
            Self::PingPong => 1,
            Self::Backward => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleLoop {
    pub id: u32,
    pub direction: LoopDirection,
    pub start_frame: u32,
    pub end_frame: u32,
    pub fraction: u32,
    pub play_count: u32,
}

impl SampleLoop {
    pub fn new(
        id: u32,
        direction: LoopDirection,
        start_frame: u32,
        end_frame: u32,
        play_count: u32,
    ) -> Result<Self, WavCueSmplError> {
        let item = Self {
            id,
            direction,
            start_frame,
            end_frame,
            fraction: 0,
            play_count,
        };
        item.validate_range()?;
        Ok(item)
    }

    pub fn validate_range(&self) -> Result<(), WavCueSmplError> {
        if self.start_frame >= self.end_frame {
            return Err(WavCueSmplError::InvalidLoopRange {
                id: self.id,
                start_frame: self.start_frame,
                end_frame: self.end_frame,
            });
        }
        Ok(())
    }

    pub fn validate_bounds(&self, total_frames: u32) -> Result<(), WavCueSmplError> {
        self.validate_range()?;
        if self.end_frame >= total_frames {
            return Err(WavCueSmplError::LoopOutOfBounds {
                id: self.id,
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                total_frames,
            });
        }
        Ok(())
    }

    pub fn frame_length(&self) -> u32 {
        self.end_frame - self.start_frame + 1
    }

    pub fn is_infinite(&self) -> bool {
        self.play_count == 0
    }
}

pub fn sample_rate_to_period_ns(sample_rate_hz: u32) -> Result<u32, WavCueSmplError> {
    if sample_rate_hz == 0 {
        return Err(WavCueSmplError::InvalidSampleRate { sample_rate_hz });
    }
    let period = (NANOS_PER_SECOND / u64::from(sample_rate_hz)).max(1);
    u32::try_from(period).map_err(|_| WavCueSmplError::InvalidSampleRate { sample_rate_hz })
}

pub fn period_ns_to_sample_rate_hz(sample_period_ns: u32) -> Result<f64, WavCueSmplError> {
    if sample_period_ns == 0 {
        return Err(WavCueSmplError::InvalidSamplePeriod { sample_period_ns });
    }
    Ok(NANOS_PER_SECOND as f64 / f64::from(sample_period_ns))
}

pub fn cents_to_midi_pitch_fraction(cents: f64) -> Result<u32, WavCueSmplError> {
    if !cents.is_finite() || !(0.0..100.0).contains(&cents) {
        return Err(WavCueSmplError::InvalidPitchFractionCents { cents });
    }
    let scaled = (cents / 100.0) * PITCH_FRACTION_SCALE;
    let rounded = scaled.round();
    if rounded <= 0.0 {
        Ok(0)
    } else if rounded >= u32::MAX as f64 {
        Ok(u32::MAX)
    } else {
        Ok(rounded as u32)
    }
}

pub fn midi_pitch_fraction_to_cents(fraction: u32) -> f64 {
    (f64::from(fraction) / PITCH_FRACTION_SCALE) * 100.0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmplChunk {
    pub manufacturer: u32,
    pub product: u32,
    pub sample_period_ns: u32,
    pub midi_unity_note: u8,
    pub midi_pitch_fraction: u32,
    pub smpte_format: SmpteFormat,
    pub smpte_offset: SmpteOffset,
    loops: BTreeMap<u32, SampleLoop>,
    pub sampler_data: Vec<u8>,
}

impl SmplChunk {
    pub fn new(sample_rate_hz: u32, midi_unity_note: u8) -> Result<Self, WavCueSmplError> {
        if midi_unity_note > MAX_MIDI_NOTE {
            return Err(WavCueSmplError::InvalidMidiUnityNote {
                note: midi_unity_note,
            });
        }
        let sample_period_ns = sample_rate_to_period_ns(sample_rate_hz)?;
        Ok(Self {
            manufacturer: 0,
            product: 0,
            sample_period_ns,
            midi_unity_note,
            midi_pitch_fraction: 0,
            smpte_format: SmpteFormat::None,
            smpte_offset: SmpteOffset::zero(),
            loops: BTreeMap::new(),
            sampler_data: Vec::new(),
        })
    }

    pub fn set_midi_unity_note(&mut self, note: u8) -> Result<(), WavCueSmplError> {
        if note > MAX_MIDI_NOTE {
            return Err(WavCueSmplError::InvalidMidiUnityNote { note });
        }
        self.midi_unity_note = note;
        Ok(())
    }

    pub fn set_pitch_detune_cents(&mut self, cents: f64) -> Result<(), WavCueSmplError> {
        self.midi_pitch_fraction = cents_to_midi_pitch_fraction(cents)?;
        Ok(())
    }

    pub fn pitch_detune_cents(&self) -> f64 {
        midi_pitch_fraction_to_cents(self.midi_pitch_fraction)
    }

    pub fn set_smpte(
        &mut self,
        format: SmpteFormat,
        offset: SmpteOffset,
    ) -> Result<(), WavCueSmplError> {
        offset.validate(format)?;
        self.smpte_format = format;
        self.smpte_offset = offset;
        Ok(())
    }

    pub fn loop_count(&self) -> usize {
        self.loops.len()
    }

    pub fn get_loop(&self, id: u32) -> Option<&SampleLoop> {
        self.loops.get(&id)
    }

    pub fn list_loops(&self) -> Vec<&SampleLoop> {
        self.loops.values().collect()
    }

    pub fn loops_by_direction(&self, direction: LoopDirection) -> Vec<&SampleLoop> {
        self.loops
            .values()
            .filter(|item| item.direction == direction)
            .collect()
    }

    pub fn add_loop(
        &mut self,
        sample_loop: SampleLoop,
        total_frames: Option<u32>,
    ) -> Result<(), WavCueSmplError> {
        if self.loops.contains_key(&sample_loop.id) {
            return Err(WavCueSmplError::DuplicateLoopId { id: sample_loop.id });
        }
        match total_frames {
            Some(limit) => sample_loop.validate_bounds(limit)?,
            None => sample_loop.validate_range()?,
        }
        self.loops.insert(sample_loop.id, sample_loop);
        Ok(())
    }

    pub fn update_loop(
        &mut self,
        sample_loop: SampleLoop,
        total_frames: Option<u32>,
    ) -> Result<SampleLoop, WavCueSmplError> {
        if !self.loops.contains_key(&sample_loop.id) {
            return Err(WavCueSmplError::LoopNotFound { id: sample_loop.id });
        }
        match total_frames {
            Some(limit) => sample_loop.validate_bounds(limit)?,
            None => sample_loop.validate_range()?,
        }
        let id = sample_loop.id;
        self.loops
            .insert(id, sample_loop)
            .ok_or(WavCueSmplError::LoopNotFound { id })
    }

    pub fn remove_loop(&mut self, id: u32) -> Result<SampleLoop, WavCueSmplError> {
        self.loops
            .remove(&id)
            .ok_or(WavCueSmplError::LoopNotFound { id })
    }

    pub fn validate_all(&self, total_frames: Option<u32>) -> Result<(), WavCueSmplError> {
        if self.sample_period_ns == 0 {
            return Err(WavCueSmplError::InvalidSamplePeriod {
                sample_period_ns: self.sample_period_ns,
            });
        }
        if self.midi_unity_note > MAX_MIDI_NOTE {
            return Err(WavCueSmplError::InvalidMidiUnityNote {
                note: self.midi_unity_note,
            });
        }
        self.smpte_offset.validate(self.smpte_format)?;
        for sample_loop in self.loops.values() {
            match total_frames {
                Some(limit) => sample_loop.validate_bounds(limit)?,
                None => sample_loop.validate_range()?,
            }
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, WavCueSmplError> {
        self.validate_all(None)?;
        let loop_count = checked_u32_len(self.loops.len())?;
        let sampler_data_len = checked_u32_len(self.sampler_data.len())?;
        let total_len =
            SMPL_HEADER_LEN + self.loops.len() * SAMPLE_LOOP_RECORD_LEN + self.sampler_data.len();
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(&self.manufacturer.to_le_bytes());
        out.extend_from_slice(&self.product.to_le_bytes());
        out.extend_from_slice(&self.sample_period_ns.to_le_bytes());
        out.extend_from_slice(&u32::from(self.midi_unity_note).to_le_bytes());
        out.extend_from_slice(&self.midi_pitch_fraction.to_le_bytes());
        out.extend_from_slice(&self.smpte_format.to_raw().to_le_bytes());
        out.extend_from_slice(&self.smpte_offset.to_raw_u32().to_le_bytes());
        out.extend_from_slice(&loop_count.to_le_bytes());
        out.extend_from_slice(&sampler_data_len.to_le_bytes());
        for sample_loop in self.loops.values() {
            out.extend_from_slice(&sample_loop.id.to_le_bytes());
            out.extend_from_slice(&sample_loop.direction.to_raw().to_le_bytes());
            out.extend_from_slice(&sample_loop.start_frame.to_le_bytes());
            out.extend_from_slice(&sample_loop.end_frame.to_le_bytes());
            out.extend_from_slice(&sample_loop.fraction.to_le_bytes());
            out.extend_from_slice(&sample_loop.play_count.to_le_bytes());
        }
        out.extend_from_slice(&self.sampler_data);
        Ok(out)
    }

    pub fn decode_payload(payload: &[u8]) -> Result<Self, WavCueSmplError> {
        if payload.len() < SMPL_HEADER_LEN {
            return Err(WavCueSmplError::TruncatedBuffer {
                expected_min: SMPL_HEADER_LEN,
                actual: payload.len(),
            });
        }
        let manufacturer = read_u32_le(payload, 0)?;
        let product = read_u32_le(payload, 4)?;
        let sample_period_ns = read_u32_le(payload, 8)?;
        if sample_period_ns == 0 {
            return Err(WavCueSmplError::InvalidSamplePeriod { sample_period_ns });
        }
        let raw_unity_note = read_u32_le(payload, 12)?;
        if raw_unity_note > u32::from(MAX_MIDI_NOTE) {
            return Err(WavCueSmplError::InvalidMidiUnityNote {
                note: raw_unity_note.min(u32::from(u8::MAX)) as u8,
            });
        }
        let midi_unity_note = raw_unity_note as u8;
        let midi_pitch_fraction = read_u32_le(payload, 16)?;
        let smpte_format = SmpteFormat::from_raw(read_u32_le(payload, 20)?)?;
        let smpte_offset = SmpteOffset::from_raw_u32(read_u32_le(payload, 24)?, smpte_format)?;
        let loop_count = read_u32_le(payload, 28)? as usize;
        let sampler_data_len = read_u32_le(payload, 32)? as usize;

        let loops_bytes = loop_count.saturating_mul(SAMPLE_LOOP_RECORD_LEN);
        let expected_len = SMPL_HEADER_LEN
            .saturating_add(loops_bytes)
            .saturating_add(sampler_data_len);
        if payload.len() != expected_len {
            return Err(WavCueSmplError::DeclaredSizeMismatch {
                declared: expected_len,
                actual: payload.len(),
            });
        }

        let mut chunk = Self {
            manufacturer,
            product,
            sample_period_ns,
            midi_unity_note,
            midi_pitch_fraction,
            smpte_format,
            smpte_offset,
            loops: BTreeMap::new(),
            sampler_data: Vec::new(),
        };

        let mut offset = SMPL_HEADER_LEN;
        for _ in 0..loop_count {
            let id = read_u32_le(payload, offset)?;
            let direction = LoopDirection::from_raw(read_u32_le(payload, offset + 4)?)?;
            let start_frame = read_u32_le(payload, offset + 8)?;
            let end_frame = read_u32_le(payload, offset + 12)?;
            let fraction = read_u32_le(payload, offset + 16)?;
            let play_count = read_u32_le(payload, offset + 20)?;
            let sample_loop = SampleLoop {
                id,
                direction,
                start_frame,
                end_frame,
                fraction,
                play_count,
            };
            chunk.add_loop(sample_loop, None)?;
            offset += SAMPLE_LOOP_RECORD_LEN;
        }
        chunk.sampler_data = payload[offset..offset + sampler_data_len].to_vec();
        Ok(chunk)
    }

    pub fn encode_riff_chunk(&self) -> Result<Vec<u8>, WavCueSmplError> {
        RiffChunkFrame::new(SMPL_CHUNK_ID, self.encode_payload()?).encode()
    }

    pub fn decode_riff_chunk(bytes: &[u8]) -> Result<Self, WavCueSmplError> {
        let (frame, consumed) = RiffChunkFrame::decode_one(bytes)?;
        if consumed != bytes.len() {
            return Err(WavCueSmplError::TrailingBytesRemaining {
                remaining: bytes.len() - consumed,
            });
        }
        if frame.id != SMPL_CHUNK_ID {
            return Err(WavCueSmplError::InvalidChunkId {
                expected: SMPL_CHUNK_ID,
                actual: frame.id,
            });
        }
        Self::decode_payload(&frame.payload)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WavCueSmplBundle {
    pub cue: Option<CueChunk>,
    pub smpl: Option<SmplChunk>,
}

impl WavCueSmplBundle {
    pub fn new(cue: Option<CueChunk>, smpl: Option<SmplChunk>) -> Self {
        Self { cue, smpl }
    }

    pub fn validate(
        &self,
        total_frames: u32,
        require_cue_position_match: bool,
        require_loop_cue_refs: bool,
    ) -> Result<(), WavCueSmplError> {
        if let Some(cue) = &self.cue {
            cue.validate_all(total_frames, require_cue_position_match)?;
        }
        if let Some(smpl) = &self.smpl {
            smpl.validate_all(Some(total_frames))?;
            if require_loop_cue_refs {
                let cue_ids = self.cue.as_ref().map(CueChunk::ids).unwrap_or_default();
                for sample_loop in smpl.list_loops() {
                    if !cue_ids.contains(&sample_loop.id) {
                        return Err(WavCueSmplError::LoopCueReferenceMissing {
                            loop_id: sample_loop.id,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn encode_riff_chunks(&self) -> Result<Vec<u8>, WavCueSmplError> {
        let mut frames = Vec::new();
        if let Some(cue) = &self.cue {
            frames.push(RiffChunkFrame::new(CUE_CHUNK_ID, cue.encode_payload()?));
        }
        if let Some(smpl) = &self.smpl {
            frames.push(RiffChunkFrame::new(SMPL_CHUNK_ID, smpl.encode_payload()?));
        }
        RiffChunkFrame::encode_sequence(&frames)
    }

    pub fn decode_riff_chunks(bytes: &[u8]) -> Result<Self, WavCueSmplError> {
        let frames = RiffChunkFrame::decode_sequence(bytes)?;
        let mut bundle = Self::default();
        for frame in frames {
            if frame.id == CUE_CHUNK_ID {
                bundle.cue = Some(CueChunk::decode_payload(&frame.payload)?);
            } else if frame.id == SMPL_CHUNK_ID {
                bundle.smpl = Some(SmplChunk::decode_payload(&frame.payload)?);
            }
        }
        Ok(bundle)
    }
}

#[cfg(test)]
mod tests;
