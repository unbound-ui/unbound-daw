use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SMPL_HEADER_LEN: usize = 36;
const SMPL_LOOP_LEN: usize = 24;
const SMPL_CHUNK_ID: [u8; 4] = *b"smpl";
const RIFF_ID: [u8; 4] = *b"RIFF";
const WAVE_ID: [u8; 4] = *b"WAVE";
const MAX_MIDI_NOTE: u8 = 127;
const FRACTION_SCALE: f64 = 4_294_967_296.0;
const NANOS_PER_SEC: f64 = 1_000_000_000.0;
const MAX_LOOP_COUNT_LIMIT: u32 = 4096;
const MAX_SAMPLER_DATA_LEN: u32 = 16 * 1024 * 1024;
const RESERVED_LOOP_MIN: u32 = 3;
const RESERVED_LOOP_MAX: u32 = 31;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmplError {
    PayloadTooShort {
        actual: usize,
        minimum: usize,
    },
    ChunkTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidChunkId {
        actual: [u8; 4],
    },
    DeclaredSizeMismatch {
        declared: usize,
        actual: usize,
    },
    InvalidRiffHeader,
    InvalidMidiUnityNote {
        note: u32,
    },
    InvalidSmpteFormat {
        raw: u32,
    },
    InvalidSmpteOffset {
        hours: i8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidLoopType {
        raw: u32,
    },
    InvalidLoopRange {
        index: usize,
        start: u32,
        end: u32,
    },
    LoopOutOfBounds {
        index: usize,
        end: u32,
        total_frames: u32,
    },
    LoopCountExceedsLimit {
        count: u32,
        limit: u32,
    },
    SamplerDataExceedsLimit {
        size: u32,
        limit: u32,
    },
    LoopSectionTruncated {
        actual: usize,
        needed: usize,
    },
    SamplerDataTruncated {
        actual: usize,
        needed: usize,
    },
    InvalidSampleRate,
    InvalidPitchInput,
    ArithmeticOverflow,
}

impl fmt::Display for SmplError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooShort { actual, minimum } => {
                write!(
                    f,
                    "采样器块载荷长度不足：当前 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::ChunkTooShort { actual, minimum } => {
                write!(
                    f,
                    "采样器块头长度不足：当前 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::InvalidChunkId { actual } => {
                write!(f, "无效的块标识：{actual:?}，必须为 smpl")
            }
            Self::DeclaredSizeMismatch { declared, actual } => {
                write!(
                    f,
                    "采样器块声明长度与实际不符：声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidRiffHeader => write!(f, "无效的 RIFF WAVE 文件头"),
            Self::InvalidMidiUnityNote { note } => {
                write!(f, "无效的 MIDI 根音编号：{note}，有效范围为 0..=127")
            }
            Self::InvalidSmpteFormat { raw } => {
                write!(f, "无效的 SMPTE 帧率格式：{raw}，允许值为 0/24/25/29/30")
            }
            Self::InvalidSmpteOffset {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "无效的 SMPTE 时间偏移：{hours:02}:{minutes:02}:{seconds:02}:{frames:02}"
                )
            }
            Self::InvalidLoopType { raw } => {
                write!(f, "保留或无效的循环类型：{raw}，保留区间为 3..=31")
            }
            Self::InvalidLoopRange { index, start, end } => {
                write!(
                    f,
                    "第 {index} 个循环点区间非法：起始 {start} 大于结束 {end}"
                )
            }
            Self::LoopOutOfBounds {
                index,
                end,
                total_frames,
            } => {
                write!(
                    f,
                    "第 {index} 个循环点越界：结束帧 {end} 超过总帧数 {total_frames}"
                )
            }
            Self::LoopCountExceedsLimit { count, limit } => {
                write!(f, "循环点数量超限：{count}，上限为 {limit}")
            }
            Self::SamplerDataExceedsLimit { size, limit } => {
                write!(
                    f,
                    "扩展采样器数据长度超限：{size} 字节，上限为 {limit} 字节"
                )
            }
            Self::LoopSectionTruncated { actual, needed } => {
                write!(
                    f,
                    "循环点描述符数据被截断：剩余 {actual} 字节，需要 {needed} 字节"
                )
            }
            Self::SamplerDataTruncated { actual, needed } => {
                write!(
                    f,
                    "扩展采样器数据被截断：剩余 {actual} 字节，需要 {needed} 字节"
                )
            }
            Self::InvalidSampleRate => write!(f, "采样率必须为有限正数"),
            Self::InvalidPitchInput => write!(f, "音高或音分微调参数无效"),
            Self::ArithmeticOverflow => write!(f, "计算采样器字段时发生整数溢出"),
        }
    }
}

impl std::error::Error for SmplError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFormat {
    None,
    Fps24,
    Fps25,
    Fps29Drop,
    Fps30,
}

impl SmpteFormat {
    pub fn from_raw(raw: u32) -> Result<Self, SmplError> {
        match raw {
            0 => Ok(Self::None),
            24 => Ok(Self::Fps24),
            25 => Ok(Self::Fps25),
            29 => Ok(Self::Fps29Drop),
            30 => Ok(Self::Fps30),
            _ => Err(SmplError::InvalidSmpteFormat { raw }),
        }
    }

    pub fn to_raw(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29Drop => 29,
            Self::Fps30 => 30,
        }
    }

    pub fn max_frame(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Fps24 => 23,
            Self::Fps25 => 24,
            Self::Fps29Drop | Self::Fps30 => 29,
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

    pub fn decode(raw: u32, format: SmpteFormat) -> Result<Self, SmplError> {
        let hours = ((raw >> 24) & 0xFF) as u8 as i8;
        let minutes = ((raw >> 16) & 0xFF) as u8;
        let seconds = ((raw >> 8) & 0xFF) as u8;
        let frames = (raw & 0xFF) as u8;
        let offset = Self {
            hours,
            minutes,
            seconds,
            frames,
        };
        offset.validate(format)?;
        Ok(offset)
    }

    pub fn validate(self, format: SmpteFormat) -> Result<(), SmplError> {
        let valid_hours = (-23..=23).contains(&self.hours);
        let valid_minutes = self.minutes <= 59;
        let valid_seconds = self.seconds <= 59;
        let valid_frames = match format {
            SmpteFormat::None => self.frames == 0,
            _ => self.frames <= format.max_frame(),
        };
        if valid_hours && valid_minutes && valid_seconds && valid_frames {
            Ok(())
        } else {
            Err(SmplError::InvalidSmpteOffset {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            })
        }
    }

    pub fn encode(self, format: SmpteFormat) -> Result<u32, SmplError> {
        self.validate(format)?;
        let h = u32::from(self.hours as u8);
        let m = u32::from(self.minutes);
        let s = u32::from(self.seconds);
        let f = u32::from(self.frames);
        Ok((h << 24) | (m << 16) | (s << 8) | f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopType {
    Forward,
    Alternating,
    Backward,
    ManufacturerSpecific(u32),
}

impl LoopType {
    pub fn from_raw(raw: u32) -> Result<Self, SmplError> {
        match raw {
            0 => Ok(Self::Forward),
            1 => Ok(Self::Alternating),
            2 => Ok(Self::Backward),
            RESERVED_LOOP_MIN..=RESERVED_LOOP_MAX => Err(SmplError::InvalidLoopType { raw }),
            other => Ok(Self::ManufacturerSpecific(other)),
        }
    }

    pub fn to_raw(self) -> u32 {
        match self {
            Self::Forward => 0,
            Self::Alternating => 1,
            Self::Backward => 2,
            Self::ManufacturerSpecific(code) => code,
        }
    }

    pub fn is_bidirectional(self) -> bool {
        matches!(self, Self::Alternating)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleLoop {
    pub cue_point_id: u32,
    pub loop_type: LoopType,
    pub start: u32,
    pub end: u32,
    pub fraction: u32,
    pub play_count: u32,
}

impl SampleLoop {
    pub fn validate(&self, index: usize, total_frames: Option<u32>) -> Result<(), SmplError> {
        if self.start > self.end {
            return Err(SmplError::InvalidLoopRange {
                index,
                start: self.start,
                end: self.end,
            });
        }
        if let Some(frames) = total_frames
            && self.end >= frames
        {
            return Err(SmplError::LoopOutOfBounds {
                index,
                end: self.end,
                total_frames: frames,
            });
        }
        Ok(())
    }

    pub fn is_infinite(&self) -> bool {
        self.play_count == 0
    }

    pub fn length_frames(&self) -> u64 {
        u64::from(self.end.saturating_sub(self.start)).saturating_add(1)
    }

    pub fn effective_end_position(&self) -> f64 {
        f64::from(self.end) + (f64::from(self.fraction) / FRACTION_SCALE)
    }

    pub fn fractional_length(&self) -> f64 {
        (self.length_frames() as f64) + (f64::from(self.fraction) / FRACTION_SCALE)
    }

    pub fn duration_seconds(&self, sample_rate_hz: f64) -> Option<f64> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return None;
        }
        Some(self.fractional_length() / sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchSpec {
    pub unity_note: u8,
    pub pitch_fraction: u32,
}

impl PitchSpec {
    pub fn new(unity_note: u8, pitch_fraction: u32) -> Result<Self, SmplError> {
        if unity_note > MAX_MIDI_NOTE {
            return Err(SmplError::InvalidMidiUnityNote {
                note: u32::from(unity_note),
            });
        }
        Ok(Self {
            unity_note,
            pitch_fraction,
        })
    }

    pub fn from_note_and_cents(unity_note: u8, cents: f64) -> Result<Self, SmplError> {
        if !cents.is_finite() || unity_note > MAX_MIDI_NOTE {
            return Err(SmplError::InvalidPitchInput);
        }
        let total_cents = f64::from(unity_note) * 100.0 + cents;
        let floored_semitones = (total_cents / 100.0).floor();
        if floored_semitones < 0.0 || floored_semitones > f64::from(MAX_MIDI_NOTE) {
            return Err(SmplError::InvalidMidiUnityNote {
                note: floored_semitones.max(0.0) as u32,
            });
        }
        let rem_cents = total_cents - floored_semitones * 100.0;
        let raw_frac = ((rem_cents / 100.0) * FRACTION_SCALE).round();
        let (final_note, final_frac) = if raw_frac >= FRACTION_SCALE {
            let next_note = (floored_semitones as u32).saturating_add(1);
            if next_note > u32::from(MAX_MIDI_NOTE) {
                return Err(SmplError::InvalidMidiUnityNote { note: next_note });
            }
            (next_note as u8, 0)
        } else {
            (floored_semitones as u8, raw_frac.max(0.0) as u32)
        };
        Ok(Self {
            unity_note: final_note,
            pitch_fraction: final_frac,
        })
    }

    pub fn cents_offset(&self) -> f64 {
        (f64::from(self.pitch_fraction) / FRACTION_SCALE) * 100.0
    }

    pub fn midi_pitch_float(&self) -> f64 {
        f64::from(self.unity_note) + (f64::from(self.pitch_fraction) / FRACTION_SCALE)
    }

    pub fn signed_cents_from_nearest(&self) -> (u8, f64) {
        let cents = self.cents_offset();
        if cents >= 50.0 && self.unity_note < MAX_MIDI_NOTE {
            (self.unity_note + 1, cents - 100.0)
        } else {
            (self.unity_note, cents)
        }
    }

    pub fn frequency_hz(&self, a4_hz: f64) -> f64 {
        let semitones_from_a4 = self.midi_pitch_float() - 69.0;
        a4_hz * 2.0_f64.powf(semitones_from_a4 / 12.0)
    }

    pub fn ratio_to_target_note(&self, target_midi_note: f64) -> f64 {
        let delta = target_midi_note - self.midi_pitch_float();
        2.0_f64.powf(delta / 12.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmplChunk {
    pub manufacturer: u32,
    pub product: u32,
    pub sample_period: u32,
    pub pitch: PitchSpec,
    pub smpte_format: SmpteFormat,
    pub smpte_offset: SmpteOffset,
    pub loops: Vec<SampleLoop>,
    pub sampler_data: Vec<u8>,
}

impl SmplChunk {
    pub fn parse_payload(payload: &[u8], total_frames: Option<u32>) -> Result<Self, SmplError> {
        if payload.len() < SMPL_HEADER_LEN {
            return Err(SmplError::PayloadTooShort {
                actual: payload.len(),
                minimum: SMPL_HEADER_LEN,
            });
        }
        let manufacturer = read_u32_le(payload, 0)?;
        let product = read_u32_le(payload, 4)?;
        let sample_period = read_u32_le(payload, 8)?;
        let raw_unity_note = read_u32_le(payload, 12)?;
        if raw_unity_note > u32::from(MAX_MIDI_NOTE) {
            return Err(SmplError::InvalidMidiUnityNote {
                note: raw_unity_note,
            });
        }
        let pitch_fraction = read_u32_le(payload, 16)?;
        let raw_smpte_format = read_u32_le(payload, 20)?;
        let raw_smpte_offset = read_u32_le(payload, 24)?;
        let num_sample_loops = read_u32_le(payload, 28)?;
        let sampler_data_len = read_u32_le(payload, 32)?;

        if num_sample_loops > MAX_LOOP_COUNT_LIMIT {
            return Err(SmplError::LoopCountExceedsLimit {
                count: num_sample_loops,
                limit: MAX_LOOP_COUNT_LIMIT,
            });
        }
        if sampler_data_len > MAX_SAMPLER_DATA_LEN {
            return Err(SmplError::SamplerDataExceedsLimit {
                size: sampler_data_len,
                limit: MAX_SAMPLER_DATA_LEN,
            });
        }

        let smpte_format = SmpteFormat::from_raw(raw_smpte_format)?;
        let smpte_offset = SmpteOffset::decode(raw_smpte_offset, smpte_format)?;
        let loop_count = num_sample_loops as usize;
        let loops_bytes = loop_count
            .checked_mul(SMPL_LOOP_LEN)
            .ok_or(SmplError::ArithmeticOverflow)?;
        let remaining_after_header = payload.len() - SMPL_HEADER_LEN;
        if remaining_after_header < loops_bytes {
            return Err(SmplError::LoopSectionTruncated {
                actual: remaining_after_header,
                needed: loops_bytes,
            });
        }

        let mut loops = Vec::with_capacity(loop_count);
        for index in 0..loop_count {
            let base = SMPL_HEADER_LEN + index * SMPL_LOOP_LEN;
            let cue_point_id = read_u32_le(payload, base)?;
            let loop_type = LoopType::from_raw(read_u32_le(payload, base + 4)?)?;
            let start = read_u32_le(payload, base + 8)?;
            let end = read_u32_le(payload, base + 12)?;
            let fraction = read_u32_le(payload, base + 16)?;
            let play_count = read_u32_le(payload, base + 20)?;
            let sample_loop = SampleLoop {
                cue_point_id,
                loop_type,
                start,
                end,
                fraction,
                play_count,
            };
            sample_loop.validate(index, total_frames)?;
            loops.push(sample_loop);
        }

        let data_start = SMPL_HEADER_LEN + loops_bytes;
        let remaining_for_data = payload.len() - data_start;
        let needed_data = sampler_data_len as usize;
        if remaining_for_data < needed_data {
            return Err(SmplError::SamplerDataTruncated {
                actual: remaining_for_data,
                needed: needed_data,
            });
        }
        let sampler_data = payload[data_start..data_start + needed_data].to_vec();

        Ok(Self {
            manufacturer,
            product,
            sample_period,
            pitch: PitchSpec {
                unity_note: raw_unity_note as u8,
                pitch_fraction,
            },
            smpte_format,
            smpte_offset,
            loops,
            sampler_data,
        })
    }

    pub fn parse_chunk(raw_chunk: &[u8], total_frames: Option<u32>) -> Result<Self, SmplError> {
        if raw_chunk.len() < 8 {
            return Err(SmplError::ChunkTooShort {
                actual: raw_chunk.len(),
                minimum: 8,
            });
        }
        let id = [raw_chunk[0], raw_chunk[1], raw_chunk[2], raw_chunk[3]];
        if id != SMPL_CHUNK_ID {
            return Err(SmplError::InvalidChunkId { actual: id });
        }
        let declared = read_u32_le(raw_chunk, 4)? as usize;
        let actual = raw_chunk.len() - 8;
        if actual < declared {
            return Err(SmplError::DeclaredSizeMismatch { declared, actual });
        }
        Self::parse_payload(&raw_chunk[8..8 + declared], total_frames)
    }

    pub fn find_and_parse_in_riff(
        wav_bytes: &[u8],
        total_frames: Option<u32>,
    ) -> Result<Option<Self>, SmplError> {
        if wav_bytes.len() < 12 {
            return Err(SmplError::InvalidRiffHeader);
        }
        if wav_bytes[0..4] != RIFF_ID || wav_bytes[8..12] != WAVE_ID {
            return Err(SmplError::InvalidRiffHeader);
        }
        let mut cursor: usize = 12;
        while cursor + 8 <= wav_bytes.len() {
            let chunk_id = [
                wav_bytes[cursor],
                wav_bytes[cursor + 1],
                wav_bytes[cursor + 2],
                wav_bytes[cursor + 3],
            ];
            let chunk_size = read_u32_le(wav_bytes, cursor + 4)? as usize;
            let payload_start = cursor + 8;
            let payload_end = payload_start
                .checked_add(chunk_size)
                .ok_or(SmplError::ArithmeticOverflow)?;
            if payload_end > wav_bytes.len() {
                return Err(SmplError::DeclaredSizeMismatch {
                    declared: chunk_size,
                    actual: wav_bytes.len().saturating_sub(payload_start),
                });
            }
            if chunk_id == SMPL_CHUNK_ID {
                let parsed =
                    Self::parse_payload(&wav_bytes[payload_start..payload_end], total_frames)?;
                return Ok(Some(parsed));
            }
            let padded_size = chunk_size
                .checked_add(chunk_size & 1)
                .ok_or(SmplError::ArithmeticOverflow)?;
            cursor = payload_start
                .checked_add(padded_size)
                .ok_or(SmplError::ArithmeticOverflow)?;
        }
        Ok(None)
    }

    pub fn validate(&self, total_frames: Option<u32>) -> Result<(), SmplError> {
        if self.pitch.unity_note > MAX_MIDI_NOTE {
            return Err(SmplError::InvalidMidiUnityNote {
                note: u32::from(self.pitch.unity_note),
            });
        }
        self.smpte_offset.validate(self.smpte_format)?;
        if self.loops.len() > MAX_LOOP_COUNT_LIMIT as usize {
            return Err(SmplError::LoopCountExceedsLimit {
                count: self.loops.len() as u32,
                limit: MAX_LOOP_COUNT_LIMIT,
            });
        }
        if self.sampler_data.len() > MAX_SAMPLER_DATA_LEN as usize {
            return Err(SmplError::SamplerDataExceedsLimit {
                size: self.sampler_data.len() as u32,
                limit: MAX_SAMPLER_DATA_LEN,
            });
        }
        for (index, item) in self.loops.iter().enumerate() {
            item.validate(index, total_frames)?;
        }
        Ok(())
    }

    pub fn encode_payload(&self) -> Result<Vec<u8>, SmplError> {
        self.validate(None)?;
        let loop_bytes = self
            .loops
            .len()
            .checked_mul(SMPL_LOOP_LEN)
            .ok_or(SmplError::ArithmeticOverflow)?;
        let total = SMPL_HEADER_LEN
            .checked_add(loop_bytes)
            .and_then(|v| v.checked_add(self.sampler_data.len()))
            .ok_or(SmplError::ArithmeticOverflow)?;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&self.manufacturer.to_le_bytes());
        out.extend_from_slice(&self.product.to_le_bytes());
        out.extend_from_slice(&self.sample_period.to_le_bytes());
        out.extend_from_slice(&u32::from(self.pitch.unity_note).to_le_bytes());
        out.extend_from_slice(&self.pitch.pitch_fraction.to_le_bytes());
        out.extend_from_slice(&self.smpte_format.to_raw().to_le_bytes());
        out.extend_from_slice(&self.smpte_offset.encode(self.smpte_format)?.to_le_bytes());
        out.extend_from_slice(&(self.loops.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.sampler_data.len() as u32).to_le_bytes());
        for item in &self.loops {
            out.extend_from_slice(&item.cue_point_id.to_le_bytes());
            out.extend_from_slice(&item.loop_type.to_raw().to_le_bytes());
            out.extend_from_slice(&item.start.to_le_bytes());
            out.extend_from_slice(&item.end.to_le_bytes());
            out.extend_from_slice(&item.fraction.to_le_bytes());
            out.extend_from_slice(&item.play_count.to_le_bytes());
        }
        out.extend_from_slice(&self.sampler_data);
        Ok(out)
    }

    pub fn encode_chunk(&self) -> Result<Vec<u8>, SmplError> {
        let payload = self.encode_payload()?;
        let payload_len =
            u32::try_from(payload.len()).map_err(|_| SmplError::ArithmeticOverflow)?;
        let pad = payload.len() & 1;
        let mut out = Vec::with_capacity(8 + payload.len() + pad);
        out.extend_from_slice(&SMPL_CHUNK_ID);
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&payload);
        if pad == 1 {
            out.push(0);
        }
        Ok(out)
    }

    pub fn estimated_sample_rate_hz(&self) -> Option<f64> {
        if self.sample_period == 0 {
            return None;
        }
        Some(NANOS_PER_SEC / f64::from(self.sample_period))
    }

    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f64) -> Result<(), SmplError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(SmplError::InvalidSampleRate);
        }
        let period = (NANOS_PER_SEC / sample_rate_hz).round();
        if period <= 0.0 || period > f64::from(u32::MAX) {
            return Err(SmplError::InvalidSampleRate);
        }
        self.sample_period = period as u32;
        Ok(())
    }

    pub fn primary_loop(&self) -> Option<&SampleLoop> {
        self.loops.first()
    }

    pub fn loops_by_type(&self) -> BTreeMap<u32, Vec<&SampleLoop>> {
        let mut grouped: BTreeMap<u32, Vec<&SampleLoop>> = BTreeMap::new();
        for item in &self.loops {
            grouped
                .entry(item.loop_type.to_raw())
                .or_default()
                .push(item);
        }
        grouped
    }

    pub fn unique_cue_ids(&self) -> BTreeSet<u32> {
        self.loops.iter().map(|item| item.cue_point_id).collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmplValidationReport {
    pub is_valid: bool,
    pub sample_period_drift_ppm: Option<f64>,
    pub duplicate_cue_ids: Vec<u32>,
    pub overlapping_loop_pairs: Vec<(usize, usize)>,
    pub warnings: Vec<String>,
}

pub fn audit_smpl_chunk(
    chunk: &SmplChunk,
    nominal_sample_rate_hz: Option<f64>,
    total_frames: Option<u32>,
) -> SmplValidationReport {
    let mut warnings = Vec::new();
    let mut is_valid = true;
    if let Err(err) = chunk.validate(total_frames) {
        is_valid = false;
        warnings.push(err.to_string());
    }

    let sample_period_drift_ppm = match (chunk.estimated_sample_rate_hz(), nominal_sample_rate_hz) {
        (Some(est), Some(nominal)) if nominal.is_finite() && nominal > 0.0 => {
            let drift = ((est - nominal) / nominal) * 1_000_000.0;
            if drift.abs() > 100.0 {
                warnings.push(format!(
                    "采样周期与标称采样率偏差超过 100 ppm：{drift:.2} ppm"
                ));
            }
            Some(drift)
        }
        _ => None,
    };

    let mut seen_cues = BTreeSet::new();
    let mut dup_cues = BTreeSet::new();
    for item in &chunk.loops {
        if !seen_cues.insert(item.cue_point_id) {
            dup_cues.insert(item.cue_point_id);
        }
    }
    let duplicate_cue_ids: Vec<u32> = dup_cues.into_iter().collect();
    if !duplicate_cue_ids.is_empty() {
        warnings.push(format!("检测到重复的提示点编号：{duplicate_cue_ids:?}"));
    }

    let mut overlapping_loop_pairs = Vec::new();
    for i in 0..chunk.loops.len() {
        for j in (i + 1)..chunk.loops.len() {
            let a = &chunk.loops[i];
            let b = &chunk.loops[j];
            if a.start <= b.end && b.start <= a.end {
                overlapping_loop_pairs.push((i, j));
            }
        }
    }
    if !overlapping_loop_pairs.is_empty() {
        warnings.push(format!(
            "检测到 {} 对重叠循环区间",
            overlapping_loop_pairs.len()
        ));
    }

    SmplValidationReport {
        is_valid,
        sample_period_drift_ppm,
        duplicate_cue_ids,
        overlapping_loop_pairs,
        warnings,
    }
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, SmplError> {
    let end = offset.checked_add(4).ok_or(SmplError::ArithmeticOverflow)?;
    let slice = bytes.get(offset..end).ok_or(SmplError::PayloadTooShort {
        actual: bytes.len(),
        minimum: end,
    })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests;
