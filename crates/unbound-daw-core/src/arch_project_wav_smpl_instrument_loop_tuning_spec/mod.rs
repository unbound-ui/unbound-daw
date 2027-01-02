use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavSamplerError {
    TruncatedRiffHeader {
        actual: usize,
    },
    InvalidRiffMagic,
    InvalidWaveMagic,
    DeclaredSizeOverflow {
        declared: u64,
        actual: usize,
    },
    TruncatedChunkHeader {
        offset: usize,
    },
    TruncatedChunkPayload {
        chunk_id: String,
        expected: usize,
        actual: usize,
    },
    DuplicateChunk {
        chunk_id: String,
    },
    InvalidSmplSize {
        actual: usize,
        expected_min: usize,
    },
    InvalidSmplLengthMismatch {
        declared_loops: u32,
        sampler_data_size: u32,
        expected: usize,
        actual: usize,
    },
    InvalidInstSize {
        actual: usize,
    },
    InvalidUnityNote {
        value: u32,
        context: String,
    },
    InvalidFineTune {
        value: i8,
    },
    InvalidGainDb {
        value: i8,
    },
    InvalidNoteRange {
        low: u8,
        high: u8,
    },
    InvalidVelocityRange {
        low: u8,
        high: u8,
    },
    InvalidSmpteFormat {
        value: u32,
    },
    InvalidSmpteOffset {
        format: u32,
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    InvalidLoopType {
        value: u32,
    },
    DuplicateCuePointId {
        cue_point_id: u32,
    },
    InvalidLoopRange {
        cue_point_id: u32,
        start_frame: u32,
        end_frame: u32,
    },
    LoopOutOfBounds {
        cue_point_id: u32,
        end_frame: u32,
        total_frames: u64,
    },
    LoopIndexOutOfRange {
        index: usize,
        count: usize,
    },
    InvalidReferencePitch {
        cents_or_hz: String,
    },
    TuningMismatch {
        smpl_total_cents: i32,
        inst_total_cents: i32,
    },
    MissingSamplerMetadata,
    InvalidFmtChunk {
        actual: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    LoopCountOverflow,
}

impl fmt::Display for WavSamplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedRiffHeader { actual } => {
                write!(
                    f,
                    "RIFF 文件头长度不足，期望至少 12 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidRiffMagic => write!(f, "无效的 RIFF 容器标识"),
            Self::InvalidWaveMagic => write!(f, "无效的 WAVE 格式标识"),
            Self::DeclaredSizeOverflow { declared, actual } => {
                write!(
                    f,
                    "RIFF 声明长度越界，声明 {declared} 字节，实际可用 {actual} 字节"
                )
            }
            Self::TruncatedChunkHeader { offset } => {
                write!(f, "偏移 {offset} 处的数据块头长度不足")
            }
            Self::TruncatedChunkPayload {
                chunk_id,
                expected,
                actual,
            } => write!(
                f,
                "数据块 {chunk_id} 负载长度不足，期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::DuplicateChunk { chunk_id } => {
                write!(f, "检测到重复的数据块 {chunk_id}")
            }
            Self::InvalidSmplSize {
                actual,
                expected_min,
            } => write!(
                f,
                "smpl 数据块长度非法，期望至少 {expected_min} 字节，实际 {actual} 字节"
            ),
            Self::InvalidSmplLengthMismatch {
                declared_loops,
                sampler_data_size,
                expected,
                actual,
            } => write!(
                f,
                "smpl 数据块长度与循环数 {declared_loops} 及附加数据 {sampler_data_size} 不匹配，期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::InvalidInstSize { actual } => {
                write!(f, "inst 数据块长度必须为 7 字节，实际 {actual} 字节")
            }
            Self::InvalidUnityNote { value, context } => {
                write!(f, "{context} 根音编号 {value} 超出有效范围 0..=127")
            }
            Self::InvalidFineTune { value } => {
                write!(f, "inst 音分微调 {value} 超出有效范围 -50..=50")
            }
            Self::InvalidGainDb { value } => {
                write!(f, "inst 增益 {value} dB 超出有效范围 -64..=64")
            }
            Self::InvalidNoteRange { low, high } => {
                write!(f, "inst 音符区间非法，最低音 {low} 大于最高音 {high}")
            }
            Self::InvalidVelocityRange { low, high } => {
                write!(
                    f,
                    "inst 力度区间非法，要求 1..=127 且最低力度 {low} 不大于最高力度 {high}"
                )
            }
            Self::InvalidSmpteFormat { value } => {
                write!(f, "smpl SMPTE 帧率格式 {value} 不受支持")
            }
            Self::InvalidSmpteOffset {
                format,
                hours,
                minutes,
                seconds,
                frames,
            } => write!(
                f,
                "smpl SMPTE 偏移非法，格式 {format}，时间 {hours:02}:{minutes:02}:{seconds:02}:{frames:02}"
            ),
            Self::InvalidLoopType { value } => {
                write!(
                    f,
                    "smpl 循环类型 {value} 不受支持，仅支持正向(0)、乒乓(1)、反向(2)"
                )
            }
            Self::DuplicateCuePointId { cue_point_id } => {
                write!(f, "smpl 存在重复的循环锚点编号 {cue_point_id}")
            }
            Self::InvalidLoopRange {
                cue_point_id,
                start_frame,
                end_frame,
            } => write!(
                f,
                "循环点 {cue_point_id} 区间非法，起始帧 {start_frame} 大于结束帧 {end_frame}"
            ),
            Self::LoopOutOfBounds {
                cue_point_id,
                end_frame,
                total_frames,
            } => write!(
                f,
                "循环点 {cue_point_id} 结束帧 {end_frame} 超出音频总帧数 {total_frames}"
            ),
            Self::LoopIndexOutOfRange { index, count } => {
                write!(f, "循环索引 {index} 超出范围，当前共 {count} 个循环点")
            }
            Self::InvalidReferencePitch { cents_or_hz } => {
                write!(f, "基准音高配置非法：{cents_or_hz}")
            }
            Self::TuningMismatch {
                smpl_total_cents,
                inst_total_cents,
            } => write!(
                f,
                "smpl 与 inst 调音不一致，smpl={smpl_total_cents} 音分，inst={inst_total_cents} 音分"
            ),
            Self::MissingSamplerMetadata => {
                write!(f, "缺少 smpl 与 inst 采样器元数据块，无法解析调音信息")
            }
            Self::InvalidFmtChunk { actual } => {
                write!(
                    f,
                    "fmt 数据块长度不足，期望至少 16 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "fmt 采样率 {sample_rate_hz} Hz 非法")
            }
            Self::LoopCountOverflow => write!(f, "smpl 循环点数量超出编码上限"),
        }
    }
}

impl std::error::Error for WavSamplerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WavLoopType {
    Forward,
    PingPong,
    Reverse,
}

impl WavLoopType {
    pub fn from_u32(value: u32) -> Result<Self, WavSamplerError> {
        match value {
            0 => Ok(Self::Forward),
            1 => Ok(Self::PingPong),
            2 => Ok(Self::Reverse),
            _ => Err(WavSamplerError::InvalidLoopType { value }),
        }
    }

    pub fn to_u32(self) -> u32 {
        match self {
            Self::Forward => 0,
            Self::PingPong => 1,
            Self::Reverse => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向循环",
            Self::PingPong => "乒乓循环",
            Self::Reverse => "反向循环",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmpteFormat {
    None,
    Fps24,
    Fps25,
    Fps29Drop,
    Fps30,
}

impl SmpteFormat {
    pub fn from_u32(value: u32) -> Result<Self, WavSamplerError> {
        match value {
            0 => Ok(Self::None),
            24 => Ok(Self::Fps24),
            25 => Ok(Self::Fps25),
            29 => Ok(Self::Fps29Drop),
            30 => Ok(Self::Fps30),
            _ => Err(WavSamplerError::InvalidSmpteFormat { value }),
        }
    }

    pub fn to_u32(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29Drop => 29,
            Self::Fps30 => 30,
        }
    }

    pub fn max_frame_exclusive(self) -> u8 {
        match self {
            Self::None => 1,
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29Drop | Self::Fps30 => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteOffset {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl SmpteOffset {
    pub fn from_u32(raw: u32) -> Self {
        let bytes = raw.to_le_bytes();
        Self {
            hours: bytes[3],
            minutes: bytes[2],
            seconds: bytes[1],
            frames: bytes[0],
        }
    }

    pub fn to_u32(self) -> u32 {
        u32::from_le_bytes([self.frames, self.seconds, self.minutes, self.hours])
    }

    pub fn validate(self, format: SmpteFormat) -> Result<(), WavSamplerError> {
        if format == SmpteFormat::None {
            if self.hours != 0 || self.minutes != 0 || self.seconds != 0 || self.frames != 0 {
                return Err(WavSamplerError::InvalidSmpteOffset {
                    format: format.to_u32(),
                    hours: self.hours,
                    minutes: self.minutes,
                    seconds: self.seconds,
                    frames: self.frames,
                });
            }
            return Ok(());
        }
        if self.hours > 23
            || self.minutes > 59
            || self.seconds > 59
            || self.frames >= format.max_frame_exclusive()
        {
            return Err(WavSamplerError::InvalidSmpteOffset {
                format: format.to_u32(),
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleLoop {
    pub cue_point_id: u32,
    pub loop_type: WavLoopType,
    pub start_frame: u32,
    pub end_frame: u32,
    pub fraction: u32,
    pub play_count: u32,
}

impl SampleLoop {
    pub fn frame_count(&self) -> u64 {
        u64::from(self.end_frame)
            .saturating_sub(u64::from(self.start_frame))
            .saturating_add(1)
    }

    pub fn is_infinite(&self) -> bool {
        self.play_count == 0
    }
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
    pub loops: Vec<SampleLoop>,
    pub sampler_data: Vec<u8>,
}

impl SmplChunk {
    pub fn pitch_fraction_cents(&self) -> f64 {
        (f64::from(self.midi_pitch_fraction) / 4_294_967_296.0) * 100.0
    }

    pub fn total_pitch_cents(&self) -> f64 {
        f64::from(self.midi_unity_note) * 100.0 + self.pitch_fraction_cents()
    }

    pub fn estimated_sample_rate_hz(&self) -> Option<f64> {
        if self.sample_period_ns == 0 {
            None
        } else {
            Some(1_000_000_000.0 / f64::from(self.sample_period_ns))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstChunk {
    pub unshifted_note: u8,
    pub fine_tune_cents: i8,
    pub gain_db: i8,
    pub low_note: u8,
    pub high_note: u8,
    pub low_velocity: u8,
    pub high_velocity: u8,
}

impl InstChunk {
    pub fn total_pitch_cents(&self) -> f64 {
        f64::from(self.unshifted_note) * 100.0 + f64::from(self.fine_tune_cents)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavFmtSummary {
    pub audio_format: u16,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub byte_rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkSpan {
    pub payload_offset: usize,
    pub payload_size: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavSamplerWarning {
    SamplePeriodMismatch {
        smpl_period_ns: u32,
        fmt_period_ns: u32,
    },
    RootNoteMismatch {
        smpl_note: u8,
        inst_note: u8,
    },
    FineTuneMismatch {
        smpl_total_cents_rounded: i32,
        inst_total_cents: i32,
    },
    MissingDataChunkForBoundsCheck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuningSourcePriority {
    PreferSmpl,
    PreferInst,
    StrictMatch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTuning {
    pub source_label: &'static str,
    pub root_note: u8,
    pub fine_tune_cents: f64,
    pub total_midi_cents: f64,
    pub frequency_hz: f64,
    pub reference_a4_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopPlaybackCursor {
    pub frame: u32,
    pub direction: LoopDirection,
    pub iteration: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavSamplerSpec {
    pub fmt: Option<WavFmtSummary>,
    pub total_frames: Option<u64>,
    pub smpl: Option<SmplChunk>,
    pub inst: Option<InstChunk>,
    pub chunk_index: BTreeMap<String, ChunkSpan>,
    pub warnings: Vec<WavSamplerWarning>,
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, WavSamplerError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(WavSamplerError::TruncatedChunkHeader { offset })?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, WavSamplerError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(WavSamplerError::TruncatedChunkHeader { offset })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn format_chunk_id(raw: &[u8]) -> String {
    let mut out = String::with_capacity(4);
    for &b in raw.iter().take(4) {
        if b.is_ascii_graphic() || b == b' ' {
            out.push(b as char);
        } else {
            out.push('?');
        }
    }
    out
}

pub fn parse_fmt_chunk(payload: &[u8]) -> Result<WavFmtSummary, WavSamplerError> {
    if payload.len() < 16 {
        return Err(WavSamplerError::InvalidFmtChunk {
            actual: payload.len(),
        });
    }
    let audio_format = read_u16_le(payload, 0)?;
    let channels = read_u16_le(payload, 2)?;
    let sample_rate_hz = read_u32_le(payload, 4)?;
    if sample_rate_hz == 0 {
        return Err(WavSamplerError::InvalidSampleRate { sample_rate_hz });
    }
    let byte_rate = read_u32_le(payload, 8)?;
    let block_align = read_u16_le(payload, 12)?;
    let bits_per_sample = read_u16_le(payload, 14)?;
    Ok(WavFmtSummary {
        audio_format,
        channels,
        sample_rate_hz,
        byte_rate,
        block_align,
        bits_per_sample,
    })
}

pub fn parse_smpl_chunk(payload: &[u8]) -> Result<SmplChunk, WavSamplerError> {
    let header_len = 36usize;
    if payload.len() < header_len {
        return Err(WavSamplerError::InvalidSmplSize {
            actual: payload.len(),
            expected_min: header_len,
        });
    }

    let manufacturer = read_u32_le(payload, 0)?;
    let product = read_u32_le(payload, 4)?;
    let sample_period_ns = read_u32_le(payload, 8)?;
    let unity_note_raw = read_u32_le(payload, 12)?;
    if unity_note_raw > 127 {
        return Err(WavSamplerError::InvalidUnityNote {
            value: unity_note_raw,
            context: "smpl".to_string(),
        });
    }
    let midi_unity_note = unity_note_raw as u8;
    let midi_pitch_fraction = read_u32_le(payload, 16)?;
    let smpte_format = SmpteFormat::from_u32(read_u32_le(payload, 20)?)?;
    let smpte_offset = SmpteOffset::from_u32(read_u32_le(payload, 24)?);
    smpte_offset.validate(smpte_format)?;

    let num_sample_loops = read_u32_le(payload, 28)?;
    let sampler_data_size = read_u32_le(payload, 32)?;

    let loops_bytes = usize::try_from(num_sample_loops)
        .ok()
        .and_then(|count| count.checked_mul(24))
        .ok_or(WavSamplerError::LoopCountOverflow)?;
    let sampler_len =
        usize::try_from(sampler_data_size).map_err(|_| WavSamplerError::LoopCountOverflow)?;
    let expected_len = header_len
        .checked_add(loops_bytes)
        .and_then(|v| v.checked_add(sampler_len))
        .ok_or(WavSamplerError::LoopCountOverflow)?;

    if payload.len() != expected_len {
        return Err(WavSamplerError::InvalidSmplLengthMismatch {
            declared_loops: num_sample_loops,
            sampler_data_size,
            expected: expected_len,
            actual: payload.len(),
        });
    }

    let mut loops = Vec::with_capacity(num_sample_loops as usize);
    let mut seen_ids = BTreeSet::new();
    let mut cursor = header_len;
    for _ in 0..num_sample_loops {
        let cue_point_id = read_u32_le(payload, cursor)?;
        if !seen_ids.insert(cue_point_id) {
            return Err(WavSamplerError::DuplicateCuePointId { cue_point_id });
        }
        let loop_type = WavLoopType::from_u32(read_u32_le(payload, cursor + 4)?)?;
        let start_frame = read_u32_le(payload, cursor + 8)?;
        let end_frame = read_u32_le(payload, cursor + 12)?;
        if start_frame > end_frame {
            return Err(WavSamplerError::InvalidLoopRange {
                cue_point_id,
                start_frame,
                end_frame,
            });
        }
        let fraction = read_u32_le(payload, cursor + 16)?;
        let play_count = read_u32_le(payload, cursor + 20)?;
        loops.push(SampleLoop {
            cue_point_id,
            loop_type,
            start_frame,
            end_frame,
            fraction,
            play_count,
        });
        cursor += 24;
    }

    let sampler_data = payload[cursor..cursor + sampler_len].to_vec();

    Ok(SmplChunk {
        manufacturer,
        product,
        sample_period_ns,
        midi_unity_note,
        midi_pitch_fraction,
        smpte_format,
        smpte_offset,
        loops,
        sampler_data,
    })
}

pub fn parse_inst_chunk(payload: &[u8]) -> Result<InstChunk, WavSamplerError> {
    if payload.len() != 7 {
        return Err(WavSamplerError::InvalidInstSize {
            actual: payload.len(),
        });
    }
    let unshifted_note = payload[0];
    if unshifted_note > 127 {
        return Err(WavSamplerError::InvalidUnityNote {
            value: u32::from(unshifted_note),
            context: "inst".to_string(),
        });
    }
    let fine_tune_cents = payload[1] as i8;
    if !(-50..=50).contains(&fine_tune_cents) {
        return Err(WavSamplerError::InvalidFineTune {
            value: fine_tune_cents,
        });
    }
    let gain_db = payload[2] as i8;
    if !(-64..=64).contains(&gain_db) {
        return Err(WavSamplerError::InvalidGainDb { value: gain_db });
    }
    let low_note = payload[3];
    let high_note = payload[4];
    if low_note > 127 {
        return Err(WavSamplerError::InvalidUnityNote {
            value: u32::from(low_note),
            context: "inst 最低音".to_string(),
        });
    }
    if high_note > 127 {
        return Err(WavSamplerError::InvalidUnityNote {
            value: u32::from(high_note),
            context: "inst 最高音".to_string(),
        });
    }
    if low_note > high_note {
        return Err(WavSamplerError::InvalidNoteRange {
            low: low_note,
            high: high_note,
        });
    }
    let low_velocity = payload[5];
    let high_velocity = payload[6];
    if low_velocity == 0 || low_velocity > 127 || high_velocity == 0 || high_velocity > 127 {
        return Err(WavSamplerError::InvalidVelocityRange {
            low: low_velocity,
            high: high_velocity,
        });
    }
    if low_velocity > high_velocity {
        return Err(WavSamplerError::InvalidVelocityRange {
            low: low_velocity,
            high: high_velocity,
        });
    }
    Ok(InstChunk {
        unshifted_note,
        fine_tune_cents,
        gain_db,
        low_note,
        high_note,
        low_velocity,
        high_velocity,
    })
}

pub fn encode_smpl_chunk(chunk: &SmplChunk) -> Result<Vec<u8>, WavSamplerError> {
    if chunk.midi_unity_note > 127 {
        return Err(WavSamplerError::InvalidUnityNote {
            value: u32::from(chunk.midi_unity_note),
            context: "smpl".to_string(),
        });
    }
    chunk.smpte_offset.validate(chunk.smpte_format)?;
    let num_loops =
        u32::try_from(chunk.loops.len()).map_err(|_| WavSamplerError::LoopCountOverflow)?;
    let data_len =
        u32::try_from(chunk.sampler_data.len()).map_err(|_| WavSamplerError::LoopCountOverflow)?;

    let mut seen_ids = BTreeSet::new();
    for item in &chunk.loops {
        if !seen_ids.insert(item.cue_point_id) {
            return Err(WavSamplerError::DuplicateCuePointId {
                cue_point_id: item.cue_point_id,
            });
        }
        if item.start_frame > item.end_frame {
            return Err(WavSamplerError::InvalidLoopRange {
                cue_point_id: item.cue_point_id,
                start_frame: item.start_frame,
                end_frame: item.end_frame,
            });
        }
    }

    let payload_len = 36usize
        .checked_add(chunk.loops.len().saturating_mul(24))
        .and_then(|v| v.checked_add(chunk.sampler_data.len()))
        .ok_or(WavSamplerError::LoopCountOverflow)?;
    let mut payload = Vec::with_capacity(payload_len);
    payload.extend_from_slice(&chunk.manufacturer.to_le_bytes());
    payload.extend_from_slice(&chunk.product.to_le_bytes());
    payload.extend_from_slice(&chunk.sample_period_ns.to_le_bytes());
    payload.extend_from_slice(&u32::from(chunk.midi_unity_note).to_le_bytes());
    payload.extend_from_slice(&chunk.midi_pitch_fraction.to_le_bytes());
    payload.extend_from_slice(&chunk.smpte_format.to_u32().to_le_bytes());
    payload.extend_from_slice(&chunk.smpte_offset.to_u32().to_le_bytes());
    payload.extend_from_slice(&num_loops.to_le_bytes());
    payload.extend_from_slice(&data_len.to_le_bytes());
    for item in &chunk.loops {
        payload.extend_from_slice(&item.cue_point_id.to_le_bytes());
        payload.extend_from_slice(&item.loop_type.to_u32().to_le_bytes());
        payload.extend_from_slice(&item.start_frame.to_le_bytes());
        payload.extend_from_slice(&item.end_frame.to_le_bytes());
        payload.extend_from_slice(&item.fraction.to_le_bytes());
        payload.extend_from_slice(&item.play_count.to_le_bytes());
    }
    payload.extend_from_slice(&chunk.sampler_data);
    Ok(payload)
}

pub fn encode_inst_chunk(chunk: &InstChunk) -> Result<Vec<u8>, WavSamplerError> {
    let raw = [
        chunk.unshifted_note,
        chunk.fine_tune_cents as u8,
        chunk.gain_db as u8,
        chunk.low_note,
        chunk.high_note,
        chunk.low_velocity,
        chunk.high_velocity,
    ];
    parse_inst_chunk(&raw)?;
    Ok(raw.to_vec())
}

fn append_riff_chunk(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
}

pub fn encode_wav_sampler_container(
    fmt: Option<&WavFmtSummary>,
    data_payload: Option<&[u8]>,
    smpl: Option<&SmplChunk>,
    inst: Option<&InstChunk>,
) -> Result<Vec<u8>, WavSamplerError> {
    let mut body = Vec::new();
    body.extend_from_slice(b"WAVE");
    if let Some(f) = fmt {
        let mut fmt_bytes = Vec::with_capacity(16);
        fmt_bytes.extend_from_slice(&f.audio_format.to_le_bytes());
        fmt_bytes.extend_from_slice(&f.channels.to_le_bytes());
        fmt_bytes.extend_from_slice(&f.sample_rate_hz.to_le_bytes());
        fmt_bytes.extend_from_slice(&f.byte_rate.to_le_bytes());
        fmt_bytes.extend_from_slice(&f.block_align.to_le_bytes());
        fmt_bytes.extend_from_slice(&f.bits_per_sample.to_le_bytes());
        append_riff_chunk(&mut body, b"fmt ", &fmt_bytes);
    }
    if let Some(data) = data_payload {
        append_riff_chunk(&mut body, b"data", data);
    }
    if let Some(s) = smpl {
        let smpl_bytes = encode_smpl_chunk(s)?;
        append_riff_chunk(&mut body, b"smpl", &smpl_bytes);
    }
    if let Some(i) = inst {
        let inst_bytes = encode_inst_chunk(i)?;
        append_riff_chunk(&mut body, b"inst", &inst_bytes);
    }
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn parse_wav_sampler_spec(bytes: &[u8]) -> Result<WavSamplerSpec, WavSamplerError> {
    if bytes.len() < 12 {
        return Err(WavSamplerError::TruncatedRiffHeader {
            actual: bytes.len(),
        });
    }
    if &bytes[0..4] != b"RIFF" {
        return Err(WavSamplerError::InvalidRiffMagic);
    }
    let declared_size = u64::from(read_u32_le(bytes, 4)?);
    let riff_end_u64 = declared_size.saturating_add(8);
    if riff_end_u64 < 12 || riff_end_u64 > bytes.len() as u64 {
        return Err(WavSamplerError::DeclaredSizeOverflow {
            declared: declared_size,
            actual: bytes.len(),
        });
    }
    if &bytes[8..12] != b"WAVE" {
        return Err(WavSamplerError::InvalidWaveMagic);
    }

    let riff_end = riff_end_u64 as usize;
    let mut offset = 12usize;
    let mut fmt_summary: Option<WavFmtSummary> = None;
    let mut data_byte_len: Option<usize> = None;
    let mut smpl: Option<SmplChunk> = None;
    let mut inst: Option<InstChunk> = None;
    let mut chunk_index: BTreeMap<String, ChunkSpan> = BTreeMap::new();

    while offset < riff_end {
        if riff_end - offset < 8 {
            return Err(WavSamplerError::TruncatedChunkHeader { offset });
        }
        let id_bytes = &bytes[offset..offset + 4];
        let chunk_id = format_chunk_id(id_bytes);
        let payload_size = read_u32_le(bytes, offset + 4)? as usize;
        let payload_start = offset + 8;
        let payload_end = payload_start.checked_add(payload_size).ok_or(
            WavSamplerError::TruncatedChunkPayload {
                chunk_id: chunk_id.clone(),
                expected: payload_size,
                actual: riff_end.saturating_sub(payload_start),
            },
        )?;
        if payload_end > riff_end {
            return Err(WavSamplerError::TruncatedChunkPayload {
                chunk_id,
                expected: payload_size,
                actual: riff_end.saturating_sub(payload_start),
            });
        }
        let payload = &bytes[payload_start..payload_end];

        if id_bytes == b"fmt " {
            if fmt_summary.is_some() {
                return Err(WavSamplerError::DuplicateChunk { chunk_id });
            }
            fmt_summary = Some(parse_fmt_chunk(payload)?);
        } else if id_bytes == b"data" {
            if data_byte_len.is_some() {
                return Err(WavSamplerError::DuplicateChunk { chunk_id });
            }
            data_byte_len = Some(payload.len());
        } else if id_bytes == b"smpl" {
            if smpl.is_some() {
                return Err(WavSamplerError::DuplicateChunk { chunk_id });
            }
            smpl = Some(parse_smpl_chunk(payload)?);
        } else if id_bytes == b"inst" {
            if inst.is_some() {
                return Err(WavSamplerError::DuplicateChunk { chunk_id });
            }
            inst = Some(parse_inst_chunk(payload)?);
        }

        chunk_index.entry(chunk_id).or_insert(ChunkSpan {
            payload_offset: payload_start,
            payload_size,
        });

        let pad = payload_size % 2;
        offset = payload_end.saturating_add(pad);
    }

    let total_frames = match (fmt_summary, data_byte_len) {
        (Some(f), Some(len)) if f.block_align > 0 => {
            Some((len / usize::from(f.block_align)) as u64)
        }
        _ => None,
    };

    let mut warnings = Vec::new();
    if let Some(s) = &smpl {
        if let Some(frames) = total_frames {
            for item in &s.loops {
                if u64::from(item.end_frame) >= frames {
                    return Err(WavSamplerError::LoopOutOfBounds {
                        cue_point_id: item.cue_point_id,
                        end_frame: item.end_frame,
                        total_frames: frames,
                    });
                }
            }
        } else if !s.loops.is_empty() {
            warnings.push(WavSamplerWarning::MissingDataChunkForBoundsCheck);
        }

        if let Some(f) = &fmt_summary {
            let fmt_period_ns = (1_000_000_000u64 / u64::from(f.sample_rate_hz)) as u32;
            if s.sample_period_ns != 0 && s.sample_period_ns.abs_diff(fmt_period_ns) > 1 {
                warnings.push(WavSamplerWarning::SamplePeriodMismatch {
                    smpl_period_ns: s.sample_period_ns,
                    fmt_period_ns,
                });
            }
        }
    }

    if let (Some(s), Some(i)) = (&smpl, &inst) {
        if s.midi_unity_note != i.unshifted_note {
            warnings.push(WavSamplerWarning::RootNoteMismatch {
                smpl_note: s.midi_unity_note,
                inst_note: i.unshifted_note,
            });
        }
        let smpl_cents_rounded = s.total_pitch_cents().round() as i32;
        let inst_cents = i.total_pitch_cents().round() as i32;
        if smpl_cents_rounded != inst_cents {
            warnings.push(WavSamplerWarning::FineTuneMismatch {
                smpl_total_cents_rounded: smpl_cents_rounded,
                inst_total_cents: inst_cents,
            });
        }
    }

    Ok(WavSamplerSpec {
        fmt: fmt_summary,
        total_frames,
        smpl,
        inst,
        chunk_index,
        warnings,
    })
}

impl WavSamplerSpec {
    pub fn resolve_tuning(
        &self,
        priority: TuningSourcePriority,
        reference_a4_hz: f64,
    ) -> Result<ResolvedTuning, WavSamplerError> {
        if !reference_a4_hz.is_finite() || reference_a4_hz <= 0.0 {
            return Err(WavSamplerError::InvalidReferencePitch {
                cents_or_hz: format!("{reference_a4_hz} Hz"),
            });
        }

        let from_smpl = |s: &SmplChunk| {
            let total = s.total_pitch_cents();
            let freq = reference_a4_hz * (2.0_f64).powf((total - 6900.0) / 1200.0);
            ResolvedTuning {
                source_label: "smpl",
                root_note: s.midi_unity_note,
                fine_tune_cents: s.pitch_fraction_cents(),
                total_midi_cents: total,
                frequency_hz: freq,
                reference_a4_hz,
            }
        };

        let from_inst = |i: &InstChunk| {
            let total = i.total_pitch_cents();
            let freq = reference_a4_hz * (2.0_f64).powf((total - 6900.0) / 1200.0);
            ResolvedTuning {
                source_label: "inst",
                root_note: i.unshifted_note,
                fine_tune_cents: f64::from(i.fine_tune_cents),
                total_midi_cents: total,
                frequency_hz: freq,
                reference_a4_hz,
            }
        };

        match (priority, &self.smpl, &self.inst) {
            (TuningSourcePriority::PreferSmpl, Some(s), _) => Ok(from_smpl(s)),
            (TuningSourcePriority::PreferSmpl, None, Some(i)) => Ok(from_inst(i)),
            (TuningSourcePriority::PreferInst, _, Some(i)) => Ok(from_inst(i)),
            (TuningSourcePriority::PreferInst, Some(s), None) => Ok(from_smpl(s)),
            (TuningSourcePriority::StrictMatch, Some(s), Some(i)) => {
                let s_cents = s.total_pitch_cents().round() as i32;
                let i_cents = i.total_pitch_cents().round() as i32;
                if s_cents != i_cents {
                    Err(WavSamplerError::TuningMismatch {
                        smpl_total_cents: s_cents,
                        inst_total_cents: i_cents,
                    })
                } else {
                    Ok(from_smpl(s))
                }
            }
            (TuningSourcePriority::StrictMatch, Some(s), None) => Ok(from_smpl(s)),
            (TuningSourcePriority::StrictMatch, None, Some(i)) => Ok(from_inst(i)),
            (_, None, None) => Err(WavSamplerError::MissingSamplerMetadata),
        }
    }

    pub fn resolve_loop_frame(
        &self,
        loop_index: usize,
        step_offset: u64,
    ) -> Result<LoopPlaybackCursor, WavSamplerError> {
        let loops = match &self.smpl {
            Some(s) => &s.loops,
            None => {
                return Err(WavSamplerError::LoopIndexOutOfRange {
                    index: loop_index,
                    count: 0,
                });
            }
        };
        let item = loops
            .get(loop_index)
            .ok_or(WavSamplerError::LoopIndexOutOfRange {
                index: loop_index,
                count: loops.len(),
            })?;
        Ok(resolve_sample_loop_cursor(item, step_offset))
    }
}

pub fn resolve_sample_loop_cursor(item: &SampleLoop, step_offset: u64) -> LoopPlaybackCursor {
    let start = u64::from(item.start_frame);
    let end = u64::from(item.end_frame);
    let len = end.saturating_sub(start).saturating_add(1);

    if len == 1 {
        return LoopPlaybackCursor {
            frame: item.start_frame,
            direction: match item.loop_type {
                WavLoopType::Reverse => LoopDirection::Reverse,
                WavLoopType::Forward | WavLoopType::PingPong => LoopDirection::Forward,
            },
            iteration: step_offset,
        };
    }

    match item.loop_type {
        WavLoopType::Forward => {
            let iteration = step_offset / len;
            let pos = step_offset % len;
            LoopPlaybackCursor {
                frame: (start + pos) as u32,
                direction: LoopDirection::Forward,
                iteration,
            }
        }
        WavLoopType::Reverse => {
            let iteration = step_offset / len;
            let pos = step_offset % len;
            LoopPlaybackCursor {
                frame: (end - pos) as u32,
                direction: LoopDirection::Reverse,
                iteration,
            }
        }
        WavLoopType::PingPong => {
            let span = len - 1;
            let cycle = span * 2;
            let iteration = step_offset / span;
            let pos = step_offset % cycle;
            if pos < span {
                LoopPlaybackCursor {
                    frame: (start + pos) as u32,
                    direction: LoopDirection::Forward,
                    iteration,
                }
            } else {
                let back = pos - span;
                LoopPlaybackCursor {
                    frame: (end - back) as u32,
                    direction: LoopDirection::Reverse,
                    iteration,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
