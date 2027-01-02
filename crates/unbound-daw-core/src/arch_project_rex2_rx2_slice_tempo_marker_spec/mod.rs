use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const REX2_MAGIC: [u8; 4] = *b"REX2";
const CHUNK_SLICE: [u8; 4] = *b"SLCE";
const CHUNK_TEMPO: [u8; 4] = *b"TMPO";
const HEADER_BYTES: usize = 56;
const SLICE_RECORD_BYTES: usize = 36;
const TEMPO_MARKER_BYTES: usize = 28;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MIN_STRETCH_RATIO_BPS: u32 = 2_500;
const MAX_STRETCH_RATIO_BPS: u32 = 40_000;
const MAX_TAIL_DECAY_MS: u32 = 60_000;
const MAX_CURVE_TENSION_BPS: i16 = 10_000;
const MIN_CURVE_TENSION_BPS: i16 = -10_000;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_TIME_SIG_DENOMINATOR: u8 = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rex2ParseError {
    EmptyInput,
    InvalidMagic {
        found: [u8; 4],
    },
    TruncatedHeader {
        expected: usize,
        actual: usize,
    },
    TruncatedChunk {
        tag: [u8; 4],
        expected: usize,
        actual: usize,
    },
    UnsupportedVersion {
        major: u16,
        minor: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u8,
    },
    InvalidTotalFrames {
        total_frames: u64,
    },
    InvalidLoopRange {
        loop_start_frame: u64,
        loop_end_frame: u64,
        total_frames: u64,
    },
    InvalidGlobalSensitivity {
        value: u8,
    },
    InvalidSliceOffset {
        index: usize,
        offset_frames: u64,
        total_frames: u64,
    },
    NonMonotonicSliceOffset {
        index: usize,
        prev_offset: u64,
        current_offset: u64,
    },
    DuplicateSliceId {
        slice_id: u32,
    },
    InvalidSliceLength {
        slice_id: u32,
        length_frames: u64,
    },
    SliceRangeOverflow {
        slice_id: u32,
    },
    InvalidTransientSensitivity {
        slice_id: u32,
        value: u8,
    },
    InvalidStretchRatio {
        slice_id: u32,
        ratio_bps: u32,
    },
    InvalidTailDecayMs {
        slice_id: u32,
        decay_ms: u32,
    },
    InvalidTempoBpm {
        bar_index: u32,
        bpm_milli: u32,
    },
    InvalidTimeSignature {
        bar_index: u32,
        numerator: u8,
        denominator: u8,
    },
    InvalidBarPosition {
        bar_index: u32,
        offset_frames: u64,
        total_frames: u64,
    },
    DuplicateBarMarker {
        bar_index: u32,
    },
    NonMonotonicTempoMarker {
        index: usize,
        prev_frame: u64,
        current_frame: u64,
    },
    MissingInitialTempoMarker,
    EnvelopeCurveRangeInvalid {
        bar_index: u32,
        curve_code: u8,
        tension_bps: i16,
    },
    TrailingCorruptedData {
        remaining_bytes: usize,
    },
    SliceCountMismatch {
        expected: usize,
        actual: usize,
    },
    MarkerCountMismatch {
        expected: usize,
        actual: usize,
    },
    UnknownChunkTag {
        tag: [u8; 4],
    },
    InvalidPpq {
        ppq: u32,
    },
    MusicalPositionOutOfRange {
        bar_index: u32,
        beat_in_bar: u32,
        tick: u32,
    },
    NumericOverflow {
        context: &'static str,
    },
}

impl fmt::Display for Rex2ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "输入数据为空，无法解析 REX2 文档"),
            Self::InvalidMagic { found } => {
                write!(f, "无效的 REX2 文件头标识：{found:?}")
            }
            Self::TruncatedHeader { expected, actual } => {
                write!(
                    f,
                    "REX2 文件头长度不足：期望至少 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::TruncatedChunk {
                tag,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "REX2 数据块 {tag:?} 长度不足：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::UnsupportedVersion { major, minor } => {
                write!(f, "不支持的 REX2 格式版本：{major}.{minor}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效的采样率：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的声道数：{channels}，仅支持 1 或 2 声道")
            }
            Self::InvalidTotalFrames { total_frames } => {
                write!(f, "无效的音频总帧数：{total_frames}，必须大于零")
            }
            Self::InvalidLoopRange {
                loop_start_frame,
                loop_end_frame,
                total_frames,
            } => {
                write!(
                    f,
                    "无效的循环范围：起始 {loop_start_frame}，结束 {loop_end_frame}，总帧数 {total_frames}"
                )
            }
            Self::InvalidGlobalSensitivity { value } => {
                write!(f, "全局瞬态敏感度无效：{value}，允许范围为 0 至 100")
            }
            Self::InvalidSliceOffset {
                index,
                offset_frames,
                total_frames,
            } => {
                write!(
                    f,
                    "第 {index} 个切片偏移超出范围：偏移 {offset_frames}，总帧数 {total_frames}"
                )
            }
            Self::NonMonotonicSliceOffset {
                index,
                prev_offset,
                current_offset,
            } => {
                write!(
                    f,
                    "第 {index} 个切片偏移未严格单调递增：前值 {prev_offset}，当前值 {current_offset}"
                )
            }
            Self::DuplicateSliceId { slice_id } => {
                write!(f, "存在重复的切片编号：{slice_id}")
            }
            Self::InvalidSliceLength {
                slice_id,
                length_frames,
            } => {
                write!(f, "切片 {slice_id} 长度无效：{length_frames}，必须大于零")
            }
            Self::SliceRangeOverflow { slice_id } => {
                write!(f, "切片 {slice_id} 的起止采样帧范围计算溢出")
            }
            Self::InvalidTransientSensitivity { slice_id, value } => {
                write!(
                    f,
                    "切片 {slice_id} 的瞬态敏感度无效：{value}，允许范围为 0 至 100"
                )
            }
            Self::InvalidStretchRatio {
                slice_id,
                ratio_bps,
            } => {
                write!(
                    f,
                    "切片 {slice_id} 的拉伸比例无效：{ratio_bps} 基点，允许范围为 {MIN_STRETCH_RATIO_BPS} 至 {MAX_STRETCH_RATIO_BPS}"
                )
            }
            Self::InvalidTailDecayMs { slice_id, decay_ms } => {
                write!(
                    f,
                    "切片 {slice_id} 的尾音衰减时长无效：{decay_ms} 毫秒，上限为 {MAX_TAIL_DECAY_MS} 毫秒"
                )
            }
            Self::InvalidTempoBpm {
                bar_index,
                bpm_milli,
            } => {
                write!(
                    f,
                    "小节 {bar_index} 的速度值无效：{bpm_milli} 毫拍每分，允许范围为 {MIN_BPM_MILLI} 至 {MAX_BPM_MILLI}"
                )
            }
            Self::InvalidTimeSignature {
                bar_index,
                numerator,
                denominator,
            } => {
                write!(f, "小节 {bar_index} 的拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidBarPosition {
                bar_index,
                offset_frames,
                total_frames,
            } => {
                write!(
                    f,
                    "小节 {bar_index} 的帧偏移超出音频总范围：偏移 {offset_frames}，总帧数 {total_frames}"
                )
            }
            Self::DuplicateBarMarker { bar_index } => {
                write!(f, "存在重复的小节速度拍号标记：小节 {bar_index}")
            }
            Self::NonMonotonicTempoMarker {
                index,
                prev_frame,
                current_frame,
            } => {
                write!(
                    f,
                    "第 {index} 个速度拍号包络标记未按帧偏移严格递增：前值 {prev_frame}，当前值 {current_frame}"
                )
            }
            Self::MissingInitialTempoMarker => {
                write!(f, "缺少起始小节的速度与拍号包络标记")
            }
            Self::EnvelopeCurveRangeInvalid {
                bar_index,
                curve_code,
                tension_bps,
            } => {
                write!(
                    f,
                    "小节 {bar_index} 的包络曲线参数无效：类型编码 {curve_code}，张力 {tension_bps} 基点"
                )
            }
            Self::TrailingCorruptedData { remaining_bytes } => {
                write!(f, "存在无法识别的尾部损坏数据：{remaining_bytes} 字节")
            }
            Self::SliceCountMismatch { expected, actual } => {
                write!(
                    f,
                    "切片数量与文件头声明不一致：声明 {expected} 个，实际 {actual} 个"
                )
            }
            Self::MarkerCountMismatch { expected, actual } => {
                write!(
                    f,
                    "速度拍号包络标记数量与文件头声明不一致：声明 {expected} 个，实际 {actual} 个"
                )
            }
            Self::UnknownChunkTag { tag } => {
                write!(f, "遇到未知的 REX2 数据块标签：{tag:?}")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的每拍脉冲数 PPQ：{ppq}，必须大于零")
            }
            Self::MusicalPositionOutOfRange {
                bar_index,
                beat_in_bar,
                tick,
            } => {
                write!(
                    f,
                    "音乐位置超出有效范围：小节 {bar_index}，拍 {beat_in_bar}，滴答 {tick}"
                )
            }
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl core::error::Error for Rex2ParseError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rex2FormatVersion {
    pub major: u16,
    pub minor: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rex2ChannelLayout {
    Mono,
    Stereo,
}

impl Rex2ChannelLayout {
    pub fn channel_count(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }

    pub fn from_channel_count(channels: u8) -> Result<Self, Rex2ParseError> {
        match channels {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            _ => Err(Rex2ParseError::InvalidChannelCount { channels }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rex2EnvelopeCurve {
    Linear,
    Step,
    Exponential { tension_bps: i16 },
    Logarithmic { tension_bps: i16 },
}

impl Rex2EnvelopeCurve {
    fn encode(self) -> (u8, i16) {
        match self {
            Self::Linear => (0, 0),
            Self::Step => (1, 0),
            Self::Exponential { tension_bps } => (2, tension_bps),
            Self::Logarithmic { tension_bps } => (3, tension_bps),
        }
    }

    fn decode(bar_index: u32, code: u8, tension_bps: i16) -> Result<Self, Rex2ParseError> {
        if !(MIN_CURVE_TENSION_BPS..=MAX_CURVE_TENSION_BPS).contains(&tension_bps) {
            return Err(Rex2ParseError::EnvelopeCurveRangeInvalid {
                bar_index,
                curve_code: code,
                tension_bps,
            });
        }
        match code {
            0 => Ok(Self::Linear),
            1 => Ok(Self::Step),
            2 => Ok(Self::Exponential { tension_bps }),
            3 => Ok(Self::Logarithmic { tension_bps }),
            _ => Err(Rex2ParseError::EnvelopeCurveRangeInvalid {
                bar_index,
                curve_code: code,
                tension_bps,
            }),
        }
    }

    pub fn interpolate_bpm(
        self,
        start_bpm_milli: u32,
        end_bpm_milli: u32,
        progress_q16: u32,
    ) -> u32 {
        let clamped_q16 = progress_q16.min(65_536);
        let shaped_q16 = match self {
            Self::Step => 0,
            Self::Linear => clamped_q16,
            Self::Exponential { tension_bps } => {
                let squared = (u64::from(clamped_q16) * u64::from(clamped_q16)) / 65_536;
                let weight = tension_bps.unsigned_abs().min(10_000) as u64;
                let mixed =
                    (u64::from(clamped_q16) * (10_000 - weight) + squared * weight) / 10_000;
                mixed as u32
            }
            Self::Logarithmic { tension_bps } => {
                let inv = 65_536u64.saturating_sub(u64::from(clamped_q16));
                let root_like = 65_536u64.saturating_sub((inv * inv) / 65_536);
                let weight = tension_bps.unsigned_abs().min(10_000) as u64;
                let mixed =
                    (u64::from(clamped_q16) * (10_000 - weight) + root_like * weight) / 10_000;
                mixed as u32
            }
        };
        let start = i128::from(start_bpm_milli);
        let end = i128::from(end_bpm_milli);
        let delta = end - start;
        let interpolated = start + (delta * i128::from(shaped_q16)) / 65_536;
        interpolated.clamp(i128::from(MIN_BPM_MILLI), i128::from(MAX_BPM_MILLI)) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2Header {
    pub version: Rex2FormatVersion,
    pub sample_rate_hz: u32,
    pub channels: Rex2ChannelLayout,
    pub total_frames: u64,
    pub base_bpm_milli: u32,
    pub total_bars: u32,
    pub global_sensitivity_pct: u8,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub declared_slice_count: u32,
    pub declared_marker_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2SliceOffsetRecord {
    pub slice_id: u32,
    pub start_frame: u64,
    pub length_frames: u64,
    pub offset_ticks: u32,
    pub sensitivity_pct: u8,
    pub transient_strength_q15: u16,
    pub stretch_ratio_bps: u32,
    pub tail_decay_ms: u32,
    pub muted: bool,
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2TempoMarker {
    pub bar_index: u32,
    pub beat_in_bar: u32,
    pub frame_offset: u64,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub curve_to_next: Rex2EnvelopeCurve,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2EnvelopeSample {
    pub frame_offset: u64,
    pub bar_index: u32,
    pub bpm_milli: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub beats_per_frame_q32: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2SensitivityStats {
    pub min_pct: u8,
    pub max_pct: u8,
    pub average_pct_q8: u32,
    pub high_sensitivity_count: usize,
    pub locked_slice_count: usize,
    pub muted_slice_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2SliceResolution {
    pub slice_id: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub relative_frame: u64,
    pub progress_bps: u16,
    pub effective_sensitivity_pct: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2ValidationSummary {
    pub slice_count: usize,
    pub marker_count: usize,
    pub total_duration_ms: u64,
    pub min_bpm_milli: u32,
    pub max_bpm_milli: u32,
    pub distinct_time_signatures: BTreeSet<(u8, u8)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rex2ParsedDocument {
    pub header: Rex2Header,
    pub slices: Vec<Rex2SliceOffsetRecord>,
    pub slice_index_by_id: BTreeMap<u32, usize>,
    pub tempo_markers: Vec<Rex2TempoMarker>,
    pub marker_by_bar: BTreeMap<u32, usize>,
    pub active_slice_ids: BTreeSet<u32>,
}

impl Rex2ParsedDocument {
    pub fn from_parts(
        header: Rex2Header,
        slices: Vec<Rex2SliceOffsetRecord>,
        tempo_markers: Vec<Rex2TempoMarker>,
    ) -> Result<Self, Rex2ParseError> {
        let mut slice_index_by_id = BTreeMap::new();
        let mut active_slice_ids = BTreeSet::new();
        for (idx, slice) in slices.iter().enumerate() {
            if slice_index_by_id.insert(slice.slice_id, idx).is_some() {
                return Err(Rex2ParseError::DuplicateSliceId {
                    slice_id: slice.slice_id,
                });
            }
            if !slice.muted {
                active_slice_ids.insert(slice.slice_id);
            }
        }
        let mut marker_by_bar = BTreeMap::new();
        for (idx, marker) in tempo_markers.iter().enumerate() {
            if marker_by_bar.insert(marker.bar_index, idx).is_some() {
                return Err(Rex2ParseError::DuplicateBarMarker {
                    bar_index: marker.bar_index,
                });
            }
        }
        let doc = Self {
            header,
            slices,
            slice_index_by_id,
            tempo_markers,
            marker_by_bar,
            active_slice_ids,
        };
        let _ = doc.validate()?;
        Ok(doc)
    }

    pub fn validate(&self) -> Result<Rex2ValidationSummary, Rex2ParseError> {
        validate_header(&self.header)?;

        if self.slices.len() != self.header.declared_slice_count as usize {
            return Err(Rex2ParseError::SliceCountMismatch {
                expected: self.header.declared_slice_count as usize,
                actual: self.slices.len(),
            });
        }
        if self.tempo_markers.len() != self.header.declared_marker_count as usize {
            return Err(Rex2ParseError::MarkerCountMismatch {
                expected: self.header.declared_marker_count as usize,
                actual: self.tempo_markers.len(),
            });
        }

        let mut seen_slice_ids = BTreeSet::new();
        let mut prev_slice_start: Option<u64> = None;
        for (idx, slice) in self.slices.iter().enumerate() {
            if !seen_slice_ids.insert(slice.slice_id) {
                return Err(Rex2ParseError::DuplicateSliceId {
                    slice_id: slice.slice_id,
                });
            }
            if slice.length_frames == 0 {
                return Err(Rex2ParseError::InvalidSliceLength {
                    slice_id: slice.slice_id,
                    length_frames: slice.length_frames,
                });
            }
            if slice.start_frame >= self.header.total_frames {
                return Err(Rex2ParseError::InvalidSliceOffset {
                    index: idx,
                    offset_frames: slice.start_frame,
                    total_frames: self.header.total_frames,
                });
            }
            let end_frame = slice.start_frame.checked_add(slice.length_frames).ok_or(
                Rex2ParseError::SliceRangeOverflow {
                    slice_id: slice.slice_id,
                },
            )?;
            if end_frame > self.header.total_frames {
                return Err(Rex2ParseError::InvalidSliceOffset {
                    index: idx,
                    offset_frames: end_frame,
                    total_frames: self.header.total_frames,
                });
            }
            if let Some(prev) = prev_slice_start
                && slice.start_frame <= prev
            {
                return Err(Rex2ParseError::NonMonotonicSliceOffset {
                    index: idx,
                    prev_offset: prev,
                    current_offset: slice.start_frame,
                });
            }
            prev_slice_start = Some(slice.start_frame);

            if slice.sensitivity_pct > 100 {
                return Err(Rex2ParseError::InvalidTransientSensitivity {
                    slice_id: slice.slice_id,
                    value: slice.sensitivity_pct,
                });
            }
            if !(MIN_STRETCH_RATIO_BPS..=MAX_STRETCH_RATIO_BPS).contains(&slice.stretch_ratio_bps) {
                return Err(Rex2ParseError::InvalidStretchRatio {
                    slice_id: slice.slice_id,
                    ratio_bps: slice.stretch_ratio_bps,
                });
            }
            if slice.tail_decay_ms > MAX_TAIL_DECAY_MS {
                return Err(Rex2ParseError::InvalidTailDecayMs {
                    slice_id: slice.slice_id,
                    decay_ms: slice.tail_decay_ms,
                });
            }
        }

        if self.tempo_markers.is_empty() {
            return Err(Rex2ParseError::MissingInitialTempoMarker);
        }
        let mut seen_bars = BTreeSet::new();
        let mut prev_marker_frame: Option<u64> = None;
        let mut min_bpm_milli = u32::MAX;
        let mut max_bpm_milli = 0u32;
        let mut distinct_time_signatures = BTreeSet::new();

        for (idx, marker) in self.tempo_markers.iter().enumerate() {
            if !seen_bars.insert(marker.bar_index) {
                return Err(Rex2ParseError::DuplicateBarMarker {
                    bar_index: marker.bar_index,
                });
            }
            if marker.frame_offset > self.header.total_frames {
                return Err(Rex2ParseError::InvalidBarPosition {
                    bar_index: marker.bar_index,
                    offset_frames: marker.frame_offset,
                    total_frames: self.header.total_frames,
                });
            }
            if let Some(prev) = prev_marker_frame
                && marker.frame_offset <= prev
            {
                return Err(Rex2ParseError::NonMonotonicTempoMarker {
                    index: idx,
                    prev_frame: prev,
                    current_frame: marker.frame_offset,
                });
            }
            prev_marker_frame = Some(marker.frame_offset);

            if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&marker.bpm_milli) {
                return Err(Rex2ParseError::InvalidTempoBpm {
                    bar_index: marker.bar_index,
                    bpm_milli: marker.bpm_milli,
                });
            }
            if !is_valid_time_signature(marker.time_sig_numerator, marker.time_sig_denominator) {
                return Err(Rex2ParseError::InvalidTimeSignature {
                    bar_index: marker.bar_index,
                    numerator: marker.time_sig_numerator,
                    denominator: marker.time_sig_denominator,
                });
            }
            let (code, tension) = marker.curve_to_next.encode();
            let _ = Rex2EnvelopeCurve::decode(marker.bar_index, code, tension)?;

            min_bpm_milli = min_bpm_milli.min(marker.bpm_milli);
            max_bpm_milli = max_bpm_milli.max(marker.bpm_milli);
            distinct_time_signatures
                .insert((marker.time_sig_numerator, marker.time_sig_denominator));
        }

        if self.tempo_markers[0].frame_offset != 0 {
            return Err(Rex2ParseError::MissingInitialTempoMarker);
        }

        let total_duration_ms =
            self.header
                .total_frames
                .checked_mul(1_000)
                .ok_or(Rex2ParseError::NumericOverflow {
                    context: "计算音频总时长毫秒值",
                })?
                / u64::from(self.header.sample_rate_hz);

        Ok(Rex2ValidationSummary {
            slice_count: self.slices.len(),
            marker_count: self.tempo_markers.len(),
            total_duration_ms,
            min_bpm_milli,
            max_bpm_milli,
            distinct_time_signatures,
        })
    }

    pub fn slice_by_id(&self, slice_id: u32) -> Option<&Rex2SliceOffsetRecord> {
        let idx = *self.slice_index_by_id.get(&slice_id)?;
        self.slices.get(idx)
    }

    pub fn bar_marker(&self, bar_index: u32) -> Option<&Rex2TempoMarker> {
        let idx = *self.marker_by_bar.get(&bar_index)?;
        self.tempo_markers.get(idx)
    }

    pub fn resolve_slice_at_frame(&self, frame_offset: u64) -> Option<Rex2SliceResolution> {
        if frame_offset >= self.header.total_frames {
            return None;
        }
        let mut matched: Option<&Rex2SliceOffsetRecord> = None;
        for slice in &self.slices {
            let end = slice.start_frame.saturating_add(slice.length_frames);
            if frame_offset >= slice.start_frame && frame_offset < end {
                matched = Some(slice);
                break;
            }
        }
        let slice = matched?;
        let end_frame = slice.start_frame.saturating_add(slice.length_frames);
        let relative_frame = frame_offset.saturating_sub(slice.start_frame);
        let progress_bps = ((u128::from(relative_frame) * 10_000) / u128::from(slice.length_frames))
            .min(10_000) as u16;
        let effective_sensitivity_pct = ((u16::from(slice.sensitivity_pct)
            * u16::from(self.header.global_sensitivity_pct))
            / 100)
            .min(100) as u8;

        Some(Rex2SliceResolution {
            slice_id: slice.slice_id,
            start_frame: slice.start_frame,
            end_frame,
            relative_frame,
            progress_bps,
            effective_sensitivity_pct,
        })
    }

    pub fn tempo_at_frame(&self, frame_offset: u64) -> Option<Rex2EnvelopeSample> {
        if self.tempo_markers.is_empty() || frame_offset > self.header.total_frames {
            return None;
        }
        let mut left_idx = 0usize;
        for (idx, marker) in self.tempo_markers.iter().enumerate() {
            if marker.frame_offset <= frame_offset {
                left_idx = idx;
            } else {
                break;
            }
        }
        let left = &self.tempo_markers[left_idx];
        let bpm_milli = if let Some(right) = self.tempo_markers.get(left_idx + 1) {
            let span = right.frame_offset.saturating_sub(left.frame_offset);
            if span == 0 {
                left.bpm_milli
            } else {
                let elapsed = frame_offset.saturating_sub(left.frame_offset);
                let progress_q16 =
                    ((u128::from(elapsed) * 65_536) / u128::from(span)).min(65_536) as u32;
                left.curve_to_next
                    .interpolate_bpm(left.bpm_milli, right.bpm_milli, progress_q16)
            }
        } else {
            left.bpm_milli
        };

        let beats_per_second_milli = u128::from(bpm_milli);
        let denom = u128::from(self.header.sample_rate_hz) * 60_000u128;
        let beats_per_frame_q32 =
            ((beats_per_second_milli << 32) / denom).min(u128::from(u64::MAX)) as u64;

        Some(Rex2EnvelopeSample {
            frame_offset,
            bar_index: left.bar_index,
            bpm_milli,
            time_sig_numerator: left.time_sig_numerator,
            time_sig_denominator: left.time_sig_denominator,
            beats_per_frame_q32,
        })
    }

    pub fn sensitivity_stats(&self) -> Rex2SensitivityStats {
        if self.slices.is_empty() {
            return Rex2SensitivityStats {
                min_pct: 0,
                max_pct: 0,
                average_pct_q8: 0,
                high_sensitivity_count: 0,
                locked_slice_count: 0,
                muted_slice_count: 0,
            };
        }
        let mut min_pct = u8::MAX;
        let mut max_pct = 0u8;
        let mut sum: u64 = 0;
        let mut high_sensitivity_count = 0usize;
        let mut locked_slice_count = 0usize;
        let mut muted_slice_count = 0usize;

        for slice in &self.slices {
            min_pct = min_pct.min(slice.sensitivity_pct);
            max_pct = max_pct.max(slice.sensitivity_pct);
            sum += u64::from(slice.sensitivity_pct);
            if slice.sensitivity_pct >= 75 {
                high_sensitivity_count += 1;
            }
            if slice.locked {
                locked_slice_count += 1;
            }
            if slice.muted {
                muted_slice_count += 1;
            }
        }
        let average_pct_q8 = ((sum << 8) / (self.slices.len() as u64)) as u32;
        Rex2SensitivityStats {
            min_pct,
            max_pct,
            average_pct_q8,
            high_sensitivity_count,
            locked_slice_count,
            muted_slice_count,
        }
    }

    pub fn apply_global_sensitivity_threshold(
        &mut self,
        min_sensitivity_pct: u8,
    ) -> Result<BTreeSet<u32>, Rex2ParseError> {
        if min_sensitivity_pct > 100 {
            return Err(Rex2ParseError::InvalidGlobalSensitivity {
                value: min_sensitivity_pct,
            });
        }
        self.active_slice_ids.clear();
        for slice in &mut self.slices {
            if slice.locked {
                if !slice.muted {
                    self.active_slice_ids.insert(slice.slice_id);
                }
                continue;
            }
            if slice.sensitivity_pct >= min_sensitivity_pct {
                slice.muted = false;
                self.active_slice_ids.insert(slice.slice_id);
            } else {
                slice.muted = true;
            }
        }
        Ok(self.active_slice_ids.clone())
    }

    pub fn recalculate_slice_ticks(&mut self, ppq: u32) -> Result<(), Rex2ParseError> {
        if ppq == 0 {
            return Err(Rex2ParseError::InvalidPpq { ppq });
        }
        let sample_rate = u128::from(self.header.sample_rate_hz);
        let bpm = u128::from(self.header.base_bpm_milli);
        for slice in &mut self.slices {
            let numer = u128::from(slice.start_frame) * bpm * u128::from(ppq);
            let denom = sample_rate * 60_000u128;
            let ticks = numer / denom;
            if ticks > u128::from(u32::MAX) {
                return Err(Rex2ParseError::NumericOverflow {
                    context: "重算切片滴答偏移",
                });
            }
            slice.offset_ticks = ticks as u32;
        }
        Ok(())
    }

    pub fn frame_to_musical_position(
        &self,
        frame_offset: u64,
        ppq: u32,
    ) -> Option<(u32, u32, u32)> {
        if ppq == 0 || self.tempo_markers.is_empty() || frame_offset > self.header.total_frames {
            return None;
        }
        let sample = self.tempo_at_frame(frame_offset)?;
        let marker = self.bar_marker(sample.bar_index)?;
        let elapsed_frames = frame_offset.saturating_sub(marker.frame_offset);
        let total_ticks =
            ((u128::from(elapsed_frames) * u128::from(marker.bpm_milli) * u128::from(ppq))
                / (u128::from(self.header.sample_rate_hz) * 60_000u128)) as u64;
        let beats_per_bar = u64::from(marker.time_sig_numerator).max(1);
        let ticks_per_bar = beats_per_bar.saturating_mul(u64::from(ppq));
        let delta_bars = total_ticks / ticks_per_bar;
        let rem_ticks = total_ticks % ticks_per_bar;
        let beat_in_bar = (rem_ticks / u64::from(ppq)) as u32;
        let tick = (rem_ticks % u64::from(ppq)) as u32;
        let bar_index = marker.bar_index.saturating_add(delta_bars as u32);
        Some((bar_index, beat_in_bar, tick))
    }

    pub fn musical_position_to_frame(
        &self,
        bar_index: u32,
        beat_in_bar: u32,
        tick: u32,
        ppq: u32,
    ) -> Result<u64, Rex2ParseError> {
        if ppq == 0 {
            return Err(Rex2ParseError::InvalidPpq { ppq });
        }
        if tick >= ppq {
            return Err(Rex2ParseError::MusicalPositionOutOfRange {
                bar_index,
                beat_in_bar,
                tick,
            });
        }
        let mut chosen: Option<&Rex2TempoMarker> = None;
        for marker in &self.tempo_markers {
            if marker.bar_index <= bar_index {
                chosen = Some(marker);
            } else {
                break;
            }
        }
        let marker = chosen.ok_or(Rex2ParseError::MissingInitialTempoMarker)?;
        if beat_in_bar >= u32::from(marker.time_sig_numerator) {
            return Err(Rex2ParseError::MusicalPositionOutOfRange {
                bar_index,
                beat_in_bar,
                tick,
            });
        }
        let delta_bars = u128::from(bar_index.saturating_sub(marker.bar_index));
        let beats_per_bar = u128::from(marker.time_sig_numerator);
        let total_ticks = (delta_bars * beats_per_bar + u128::from(beat_in_bar)) * u128::from(ppq)
            + u128::from(tick);
        let numer = total_ticks * u128::from(self.header.sample_rate_hz) * 60_000u128;
        let denom = u128::from(marker.bpm_milli) * u128::from(ppq);
        let delta_frames = numer / denom;
        let result = u128::from(marker.frame_offset)
            .checked_add(delta_frames)
            .ok_or(Rex2ParseError::NumericOverflow {
                context: "音乐位置转换采样帧",
            })?;
        if result > u128::from(self.header.total_frames) {
            return Err(Rex2ParseError::MusicalPositionOutOfRange {
                bar_index,
                beat_in_bar,
                tick,
            });
        }
        Ok(result as u64)
    }

    pub fn slices_in_frame_range(
        &self,
        start_frame: u64,
        end_frame: u64,
    ) -> Vec<&Rex2SliceOffsetRecord> {
        if start_frame >= end_frame {
            return Vec::new();
        }
        let mut out = Vec::new();
        for slice in &self.slices {
            let slice_end = slice.start_frame.saturating_add(slice.length_frames);
            if slice.start_frame < end_frame && slice_end > start_frame {
                out.push(slice);
            }
        }
        out
    }

    pub fn compute_slice_offsets_delta(&self) -> Vec<(u32, u64)> {
        let mut deltas = Vec::with_capacity(self.slices.len());
        let mut prev = 0u64;
        for slice in &self.slices {
            deltas.push((slice.slice_id, slice.start_frame.saturating_sub(prev)));
            prev = slice.start_frame;
        }
        deltas
    }
}

fn is_valid_time_signature(numerator: u8, denominator: u8) -> bool {
    if numerator == 0 || numerator > MAX_TIME_SIG_NUMERATOR {
        return false;
    }
    matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) && denominator <= MAX_TIME_SIG_DENOMINATOR
}

fn validate_header(header: &Rex2Header) -> Result<(), Rex2ParseError> {
    if header.version.major != 2 {
        return Err(Rex2ParseError::UnsupportedVersion {
            major: header.version.major,
            minor: header.version.minor,
        });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&header.sample_rate_hz) {
        return Err(Rex2ParseError::InvalidSampleRate {
            sample_rate_hz: header.sample_rate_hz,
        });
    }
    if header.total_frames == 0 {
        return Err(Rex2ParseError::InvalidTotalFrames {
            total_frames: header.total_frames,
        });
    }
    if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&header.base_bpm_milli) {
        return Err(Rex2ParseError::InvalidTempoBpm {
            bar_index: 0,
            bpm_milli: header.base_bpm_milli,
        });
    }
    if header.global_sensitivity_pct > 100 {
        return Err(Rex2ParseError::InvalidGlobalSensitivity {
            value: header.global_sensitivity_pct,
        });
    }
    if header.loop_start_frame >= header.loop_end_frame
        || header.loop_end_frame > header.total_frames
    {
        return Err(Rex2ParseError::InvalidLoopRange {
            loop_start_frame: header.loop_start_frame,
            loop_end_frame: header.loop_end_frame,
            total_frames: header.total_frames,
        });
    }
    Ok(())
}

pub fn encode_rex2_document(doc: &Rex2ParsedDocument) -> Result<Vec<u8>, Rex2ParseError> {
    let _ = doc.validate()?;
    let slice_payload_len = doc.slices.len().checked_mul(SLICE_RECORD_BYTES).ok_or(
        Rex2ParseError::NumericOverflow {
            context: "编码切片块长度",
        },
    )?;
    let marker_payload_len = doc
        .tempo_markers
        .len()
        .checked_mul(TEMPO_MARKER_BYTES)
        .ok_or(Rex2ParseError::NumericOverflow {
            context: "编码速度拍号块长度",
        })?;

    let mut out = Vec::with_capacity(HEADER_BYTES + 16 + slice_payload_len + marker_payload_len);
    out.extend_from_slice(&REX2_MAGIC);
    out.extend_from_slice(&doc.header.version.major.to_be_bytes());
    out.extend_from_slice(&doc.header.version.minor.to_be_bytes());
    out.extend_from_slice(&doc.header.sample_rate_hz.to_be_bytes());
    out.push(doc.header.channels.channel_count());
    out.push(doc.header.global_sensitivity_pct);
    out.extend_from_slice(&[0u8; 2]);
    out.extend_from_slice(&doc.header.total_frames.to_be_bytes());
    out.extend_from_slice(&doc.header.base_bpm_milli.to_be_bytes());
    out.extend_from_slice(&doc.header.total_bars.to_be_bytes());
    out.extend_from_slice(&doc.header.loop_start_frame.to_be_bytes());
    out.extend_from_slice(&doc.header.loop_end_frame.to_be_bytes());
    out.extend_from_slice(&doc.header.declared_slice_count.to_be_bytes());
    out.extend_from_slice(&doc.header.declared_marker_count.to_be_bytes());

    out.extend_from_slice(&CHUNK_SLICE);
    out.extend_from_slice(&(slice_payload_len as u32).to_be_bytes());
    for slice in &doc.slices {
        let mut flags = 0u8;
        if slice.muted {
            flags |= 0x01;
        }
        if slice.locked {
            flags |= 0x02;
        }
        out.extend_from_slice(&slice.slice_id.to_be_bytes());
        out.extend_from_slice(&slice.start_frame.to_be_bytes());
        out.extend_from_slice(&slice.length_frames.to_be_bytes());
        out.extend_from_slice(&slice.offset_ticks.to_be_bytes());
        out.push(slice.sensitivity_pct);
        out.push(flags);
        out.extend_from_slice(&slice.transient_strength_q15.to_be_bytes());
        out.extend_from_slice(&slice.stretch_ratio_bps.to_be_bytes());
        out.extend_from_slice(&slice.tail_decay_ms.to_be_bytes());
    }

    out.extend_from_slice(&CHUNK_TEMPO);
    out.extend_from_slice(&(marker_payload_len as u32).to_be_bytes());
    for marker in &doc.tempo_markers {
        let (curve_code, tension_bps) = marker.curve_to_next.encode();
        out.extend_from_slice(&marker.bar_index.to_be_bytes());
        out.extend_from_slice(&marker.beat_in_bar.to_be_bytes());
        out.extend_from_slice(&marker.frame_offset.to_be_bytes());
        out.extend_from_slice(&marker.bpm_milli.to_be_bytes());
        out.push(marker.time_sig_numerator);
        out.push(marker.time_sig_denominator);
        out.push(curve_code);
        out.push(0u8);
        out.extend_from_slice(&tension_bps.to_be_bytes());
        out.extend_from_slice(&[0u8; 2]);
    }

    Ok(out)
}

pub fn parse_rex2_document(input: &[u8]) -> Result<Rex2ParsedDocument, Rex2ParseError> {
    if input.is_empty() {
        return Err(Rex2ParseError::EmptyInput);
    }
    if input.len() < HEADER_BYTES {
        return Err(Rex2ParseError::TruncatedHeader {
            expected: HEADER_BYTES,
            actual: input.len(),
        });
    }
    let magic = [input[0], input[1], input[2], input[3]];
    if magic != REX2_MAGIC {
        return Err(Rex2ParseError::InvalidMagic { found: magic });
    }

    let major = read_u16(input, 4)?;
    let minor = read_u16(input, 6)?;
    let sample_rate_hz = read_u32(input, 8)?;
    let channels = Rex2ChannelLayout::from_channel_count(input[12])?;
    let global_sensitivity_pct = input[13];
    let total_frames = read_u64(input, 16)?;
    let base_bpm_milli = read_u32(input, 24)?;
    let total_bars = read_u32(input, 28)?;
    let loop_start_frame = read_u64(input, 32)?;
    let loop_end_frame = read_u64(input, 40)?;
    let declared_slice_count = read_u32(input, 48)?;
    let declared_marker_count = read_u32(input, 52)?;

    let header = Rex2Header {
        version: Rex2FormatVersion { major, minor },
        sample_rate_hz,
        channels,
        total_frames,
        base_bpm_milli,
        total_bars,
        global_sensitivity_pct,
        loop_start_frame,
        loop_end_frame,
        declared_slice_count,
        declared_marker_count,
    };
    validate_header(&header)?;

    let mut cursor = HEADER_BYTES;
    let mut slices = Vec::new();
    let mut tempo_markers = Vec::new();

    while cursor < input.len() {
        let remaining = input.len() - cursor;
        if remaining < 8 {
            return Err(Rex2ParseError::TrailingCorruptedData {
                remaining_bytes: remaining,
            });
        }
        let tag = [
            input[cursor],
            input[cursor + 1],
            input[cursor + 2],
            input[cursor + 3],
        ];
        let payload_len = read_u32(input, cursor + 4)? as usize;
        cursor += 8;
        if input.len() - cursor < payload_len {
            return Err(Rex2ParseError::TruncatedChunk {
                tag,
                expected: payload_len,
                actual: input.len() - cursor,
            });
        }
        let chunk_data = &input[cursor..cursor + payload_len];
        cursor += payload_len;

        if tag == CHUNK_SLICE {
            if !payload_len.is_multiple_of(SLICE_RECORD_BYTES) {
                return Err(Rex2ParseError::TruncatedChunk {
                    tag,
                    expected: payload_len
                        + (SLICE_RECORD_BYTES - (payload_len % SLICE_RECORD_BYTES)),
                    actual: payload_len,
                });
            }
            let count = payload_len / SLICE_RECORD_BYTES;
            for i in 0..count {
                let base = i * SLICE_RECORD_BYTES;
                let slice_id = read_u32(chunk_data, base)?;
                let start_frame = read_u64(chunk_data, base + 4)?;
                let length_frames = read_u64(chunk_data, base + 12)?;
                let offset_ticks = read_u32(chunk_data, base + 20)?;
                let sensitivity_pct = chunk_data[base + 24];
                let flags = chunk_data[base + 25];
                let transient_strength_q15 = read_u16(chunk_data, base + 26)?;
                let stretch_ratio_bps = read_u32(chunk_data, base + 28)?;
                let tail_decay_ms = read_u32(chunk_data, base + 32)?;
                slices.push(Rex2SliceOffsetRecord {
                    slice_id,
                    start_frame,
                    length_frames,
                    offset_ticks,
                    sensitivity_pct,
                    transient_strength_q15,
                    stretch_ratio_bps,
                    tail_decay_ms,
                    muted: (flags & 0x01) != 0,
                    locked: (flags & 0x02) != 0,
                });
            }
        } else if tag == CHUNK_TEMPO {
            if !payload_len.is_multiple_of(TEMPO_MARKER_BYTES) {
                return Err(Rex2ParseError::TruncatedChunk {
                    tag,
                    expected: payload_len
                        + (TEMPO_MARKER_BYTES - (payload_len % TEMPO_MARKER_BYTES)),
                    actual: payload_len,
                });
            }
            let count = payload_len / TEMPO_MARKER_BYTES;
            for i in 0..count {
                let base = i * TEMPO_MARKER_BYTES;
                let bar_index = read_u32(chunk_data, base)?;
                let beat_in_bar = read_u32(chunk_data, base + 4)?;
                let frame_offset = read_u64(chunk_data, base + 8)?;
                let bpm_milli = read_u32(chunk_data, base + 16)?;
                let time_sig_numerator = chunk_data[base + 20];
                let time_sig_denominator = chunk_data[base + 21];
                let curve_code = chunk_data[base + 22];
                let tension_bps = read_i16(chunk_data, base + 24)?;
                let curve_to_next = Rex2EnvelopeCurve::decode(bar_index, curve_code, tension_bps)?;
                tempo_markers.push(Rex2TempoMarker {
                    bar_index,
                    beat_in_bar,
                    frame_offset,
                    bpm_milli,
                    time_sig_numerator,
                    time_sig_denominator,
                    curve_to_next,
                });
            }
        } else {
            return Err(Rex2ParseError::UnknownChunkTag { tag });
        }
    }

    Rex2ParsedDocument::from_parts(header, slices, tempo_markers)
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, Rex2ParseError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(Rex2ParseError::TruncatedHeader {
            expected: offset + 2,
            actual: bytes.len(),
        })?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_i16(bytes: &[u8], offset: usize) -> Result<i16, Rex2ParseError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(Rex2ParseError::TruncatedHeader {
            expected: offset + 2,
            actual: bytes.len(),
        })?;
    Ok(i16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, Rex2ParseError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(Rex2ParseError::TruncatedHeader {
            expected: offset + 4,
            actual: bytes.len(),
        })?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Result<u64, Rex2ParseError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(Rex2ParseError::TruncatedHeader {
            expected: offset + 8,
            actual: bytes.len(),
        })?;
    Ok(u64::from_be_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

#[cfg(test)]
mod tests;
