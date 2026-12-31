use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

pub const TEMPO_MAP_WARP_SCHEMA_VERSION_V1: u32 = 1;
pub const MIN_BPM: f64 = 1.0;
pub const MAX_BPM: f64 = 999.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MAX_TIME_SIG_NUMERATOR: u16 = 64;
pub const VALID_TIME_SIG_DENOMINATORS: [u16; 7] = [1, 2, 4, 8, 16, 32, 64];
pub const MIN_POWER_EXPONENT: f64 = 0.1;
pub const MAX_POWER_EXPONENT: f64 = 10.0;
pub const MAX_TEMPO_POINTS: usize = 4_096;
pub const MAX_TIME_SIGNATURES: usize = 2_048;
pub const MAX_WARP_ANCHORS: usize = 4_096;

const BPM_EPS: f64 = 1e-12;
const TAYLOR_RATIO_EPS: f64 = 1e-7;
const INVERSE_REL_EPS: f64 = 1e-13;
const MAX_BISECT_ITERS: usize = 64;
const QUADRATURE_SUBINTERVALS: usize = 4;
const GAUSS_LEGENDRE_8_NODES: [f64; 8] = [
    0.019_855_071_751_231_884,
    0.101_666_761_293_186_63,
    0.237_233_795_041_835_5,
    0.408_282_678_752_175_1,
    0.591_717_321_247_824_9,
    0.762_766_204_958_164_5,
    0.898_333_238_706_813_4,
    0.980_144_928_248_768_1,
];
const GAUSS_LEGENDRE_8_WEIGHTS: [f64; 8] = [
    0.050_614_268_145_188_13,
    0.111_190_517_226_687_23,
    0.156_853_322_938_943_64,
    0.181_341_891_689_181,
    0.181_341_891_689_181,
    0.156_853_322_938_943_64,
    0.111_190_517_226_687_23,
    0.050_614_268_145_188_13,
];

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoMapError {
    SchemaVersionUnsupported {
        found: u32,
        expected: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyTempoPoints,
    TooManyTempoPoints {
        count: usize,
        max: usize,
    },
    InvalidTempoBeat {
        index: usize,
        reason: String,
    },
    TempoStartMustBeZero {
        found_beat: String,
    },
    TempoBeatsNotStrictlyIncreasing {
        index: usize,
    },
    InvalidBpm {
        index: usize,
        bpm: String,
    },
    InvalidCurveExponent {
        index: usize,
        exponent: String,
    },
    EmptyTimeSignatures,
    TooManyTimeSignatures {
        count: usize,
        max: usize,
    },
    TimeSignatureMustStartAtBarOne {
        found_bar: u64,
    },
    TimeSignatureBarsNotStrictlyIncreasing {
        index: usize,
        bar: u64,
    },
    InvalidTimeSignatureNumerator {
        index: usize,
        numerator: u16,
    },
    InvalidTimeSignatureDenominator {
        index: usize,
        denominator: u16,
    },
    TooManyWarpAnchors {
        count: usize,
        max: usize,
    },
    DuplicateWarpAnchorId {
        id: u64,
    },
    InvalidWarpAnchorValue {
        id: u64,
        field: &'static str,
    },
    WarpAnchorsNotStrictlyIncreasing {
        index: usize,
        field: &'static str,
    },
    AnchorNotFound {
        id: u64,
    },
    AnchorLocked {
        id: u64,
    },
    InsufficientWarpAnchors {
        count: usize,
    },
    OutOfRange {
        field: &'static str,
        reason: String,
    },
    InvalidBarBeat {
        bar: u64,
        beat: String,
        beats_per_bar: String,
    },
    NumericOverflow {
        context: &'static str,
    },
    JsonParse {
        offset: usize,
        detail: String,
    },
    JsonSchema {
        detail: String,
    },
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SchemaVersionUnsupported { found, expected } => {
                write!(
                    f,
                    "不支持的速度图规范架构版本：{found}，期望版本为：{expected}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{sample_rate_hz} Hz（合法范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::EmptyTempoPoints => write!(f, "速度图至少需要包含一个速度控制点"),
            Self::TooManyTempoPoints { count, max } => {
                write!(f, "速度控制点数量超出上限：{count}（最大允许 {max} 个）")
            }
            Self::InvalidTempoBeat { index, reason } => {
                write!(f, "第 {index} 个速度控制点的拍子位置无效：{reason}")
            }
            Self::TempoStartMustBeZero { found_beat } => {
                write!(f, "首个速度控制点必须位于第 0 拍，实际为：{found_beat}")
            }
            Self::TempoBeatsNotStrictlyIncreasing { index } => {
                write!(f, "第 {index} 个速度控制点的拍子位置必须严格大于前一点")
            }
            Self::InvalidBpm { index, bpm } => {
                write!(
                    f,
                    "第 {index} 个速度控制点的速度无效：{bpm} BPM（合法范围为 {MIN_BPM} 至 {MAX_BPM} BPM）"
                )
            }
            Self::InvalidCurveExponent { index, exponent } => {
                write!(
                    f,
                    "第 {index} 个速度控制点的幂曲线指数无效：{exponent}（合法范围为 {MIN_POWER_EXPONENT} 至 {MAX_POWER_EXPONENT}）"
                )
            }
            Self::EmptyTimeSignatures => write!(f, "拍号变更列表至少需要包含一个起始拍号"),
            Self::TooManyTimeSignatures { count, max } => {
                write!(f, "拍号变更数量超出上限：{count}（最大允许 {max} 个）")
            }
            Self::TimeSignatureMustStartAtBarOne { found_bar } => {
                write!(
                    f,
                    "首个拍号变更必须位于第 1 小节，实际为第 {found_bar} 小节"
                )
            }
            Self::TimeSignatureBarsNotStrictlyIncreasing { index, bar } => {
                write!(
                    f,
                    "第 {index} 个拍号变更的小节号（{bar}）必须严格大于前一项"
                )
            }
            Self::InvalidTimeSignatureNumerator { index, numerator } => {
                write!(
                    f,
                    "第 {index} 个拍号变更的分子无效：{numerator}（合法范围为 1 至 {MAX_TIME_SIG_NUMERATOR}）"
                )
            }
            Self::InvalidTimeSignatureDenominator { index, denominator } => {
                write!(
                    f,
                    "第 {index} 个拍号变更的分母无效：{denominator}（仅允许 1、2、4、8、16、32、64）"
                )
            }
            Self::TooManyWarpAnchors { count, max } => {
                write!(f, "节拍锚点数量超出上限：{count}（最大允许 {max} 个）")
            }
            Self::DuplicateWarpAnchorId { id } => {
                write!(f, "节拍锚点标识重复：{id}")
            }
            Self::InvalidWarpAnchorValue { id, field } => {
                write!(f, "节拍锚点 {id} 的字段“{field}”必须是有限且非负的数值")
            }
            Self::WarpAnchorsNotStrictlyIncreasing { index, field } => {
                write!(f, "第 {index} 个节拍锚点的字段“{field}”必须严格递增")
            }
            Self::AnchorNotFound { id } => write!(f, "未找到标识为 {id} 的节拍锚点"),
            Self::AnchorLocked { id } => {
                write!(f, "节拍锚点 {id} 已锁定，禁止修改或删除")
            }
            Self::InsufficientWarpAnchors { count } => {
                write!(
                    f,
                    "执行锚点扭曲换算至少需要 2 个节拍锚点，当前仅有 {count} 个"
                )
            }
            Self::OutOfRange { field, reason } => {
                write!(f, "参数“{field}”超出有效范围：{reason}")
            }
            Self::InvalidBarBeat {
                bar,
                beat,
                beats_per_bar,
            } => {
                write!(
                    f,
                    "小节拍位置无效：第 {bar} 小节第 {beat} 拍（该小节拍数为 {beats_per_bar}，拍号从 1 开始）"
                )
            }
            Self::NumericOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::JsonParse { offset, detail } => {
                write!(f, "JSON 解析失败（字节偏移 {offset}）：{detail}")
            }
            Self::JsonSchema { detail } => {
                write!(f, "JSON 架构校验失败：{detail}")
            }
        }
    }
}

impl Error for TempoMapError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoCurveKind {
    Step,
    Linear,
    SmoothStep,
    Power { exponent: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    pub beat: f64,
    pub bpm: f64,
    pub curve: TempoCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub bar: u64,
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignatureChange {
    pub fn beats_per_bar(&self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarBeat {
    pub bar: u64,
    pub beat: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpAnchor {
    pub id: u64,
    pub beat: f64,
    pub sample_frame: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorDriftItem {
    pub id: u64,
    pub beat: f64,
    pub anchor_frame: f64,
    pub map_frame: f64,
    pub delta_frames: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorDriftReport {
    pub tolerance_frames: f64,
    pub max_abs_delta_frames: f64,
    pub all_within_tolerance: bool,
    pub items: Vec<AnchorDriftItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapWarpSpec {
    schema_version: u32,
    sample_rate_hz: u32,
    tempo_points: Vec<TempoPoint>,
    time_signatures: Vec<TimeSignatureChange>,
    warp_anchors: Vec<WarpAnchor>,
    seconds_at_point: Vec<f64>,
    beats_at_time_sig: Vec<f64>,
}

impl TempoMapWarpSpec {
    pub fn new(
        sample_rate_hz: u32,
        tempo_points: Vec<TempoPoint>,
        time_signatures: Vec<TimeSignatureChange>,
        warp_anchors: Vec<WarpAnchor>,
    ) -> Result<Self, TempoMapError> {
        let mut spec = Self {
            schema_version: TEMPO_MAP_WARP_SCHEMA_VERSION_V1,
            sample_rate_hz,
            tempo_points,
            time_signatures,
            warp_anchors,
            seconds_at_point: Vec::new(),
            beats_at_time_sig: Vec::new(),
        };
        spec.validate_and_rebuild()?;
        Ok(spec)
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn tempo_points(&self) -> &[TempoPoint] {
        &self.tempo_points
    }

    pub fn time_signatures(&self) -> &[TimeSignatureChange] {
        &self.time_signatures
    }

    pub fn warp_anchors(&self) -> &[WarpAnchor] {
        &self.warp_anchors
    }

    pub fn validate_and_rebuild(&mut self) -> Result<(), TempoMapError> {
        if self.schema_version != TEMPO_MAP_WARP_SCHEMA_VERSION_V1 {
            return Err(TempoMapError::SchemaVersionUnsupported {
                found: self.schema_version,
                expected: TEMPO_MAP_WARP_SCHEMA_VERSION_V1,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TempoMapError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }

        if self.tempo_points.is_empty() {
            return Err(TempoMapError::EmptyTempoPoints);
        }
        if self.tempo_points.len() > MAX_TEMPO_POINTS {
            return Err(TempoMapError::TooManyTempoPoints {
                count: self.tempo_points.len(),
                max: MAX_TEMPO_POINTS,
            });
        }

        let mut prev_beat = -1.0;
        for (index, point) in self.tempo_points.iter_mut().enumerate() {
            if !point.beat.is_finite() || point.beat < 0.0 {
                return Err(TempoMapError::InvalidTempoBeat {
                    index,
                    reason: String::from("拍子位置必须是有限且非负的数值"),
                });
            }
            point.beat = normalize_zero(point.beat);
            if index == 0 && point.beat != 0.0 {
                return Err(TempoMapError::TempoStartMustBeZero {
                    found_beat: format_canonical_f64(point.beat),
                });
            }
            if index > 0 && point.beat <= prev_beat {
                return Err(TempoMapError::TempoBeatsNotStrictlyIncreasing { index });
            }
            if !point.bpm.is_finite() || point.bpm < MIN_BPM || point.bpm > MAX_BPM {
                return Err(TempoMapError::InvalidBpm {
                    index,
                    bpm: format_canonical_f64(point.bpm),
                });
            }
            point.bpm = normalize_zero(point.bpm);
            if let TempoCurveKind::Power { exponent } = &mut point.curve {
                if !exponent.is_finite()
                    || *exponent < MIN_POWER_EXPONENT
                    || *exponent > MAX_POWER_EXPONENT
                {
                    return Err(TempoMapError::InvalidCurveExponent {
                        index,
                        exponent: format_canonical_f64(*exponent),
                    });
                }
                *exponent = normalize_zero(*exponent);
            }
            prev_beat = point.beat;
        }

        if self.time_signatures.is_empty() {
            return Err(TempoMapError::EmptyTimeSignatures);
        }
        if self.time_signatures.len() > MAX_TIME_SIGNATURES {
            return Err(TempoMapError::TooManyTimeSignatures {
                count: self.time_signatures.len(),
                max: MAX_TIME_SIGNATURES,
            });
        }

        let mut prev_bar = 0_u64;
        for (index, ts) in self.time_signatures.iter().enumerate() {
            if index == 0 && ts.bar != 1 {
                return Err(TempoMapError::TimeSignatureMustStartAtBarOne { found_bar: ts.bar });
            }
            if index > 0 && ts.bar <= prev_bar {
                return Err(TempoMapError::TimeSignatureBarsNotStrictlyIncreasing {
                    index,
                    bar: ts.bar,
                });
            }
            if ts.numerator == 0 || ts.numerator > MAX_TIME_SIG_NUMERATOR {
                return Err(TempoMapError::InvalidTimeSignatureNumerator {
                    index,
                    numerator: ts.numerator,
                });
            }
            if !VALID_TIME_SIG_DENOMINATORS.contains(&ts.denominator) {
                return Err(TempoMapError::InvalidTimeSignatureDenominator {
                    index,
                    denominator: ts.denominator,
                });
            }
            prev_bar = ts.bar;
        }

        if self.warp_anchors.len() > MAX_WARP_ANCHORS {
            return Err(TempoMapError::TooManyWarpAnchors {
                count: self.warp_anchors.len(),
                max: MAX_WARP_ANCHORS,
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut prev_anchor_beat = -1.0;
        let mut prev_anchor_frame = -1.0;
        for (index, anchor) in self.warp_anchors.iter_mut().enumerate() {
            if !seen_ids.insert(anchor.id) {
                return Err(TempoMapError::DuplicateWarpAnchorId { id: anchor.id });
            }
            if !anchor.beat.is_finite() || anchor.beat < 0.0 {
                return Err(TempoMapError::InvalidWarpAnchorValue {
                    id: anchor.id,
                    field: "beat",
                });
            }
            if !anchor.sample_frame.is_finite() || anchor.sample_frame < 0.0 {
                return Err(TempoMapError::InvalidWarpAnchorValue {
                    id: anchor.id,
                    field: "sample_frame",
                });
            }
            anchor.beat = normalize_zero(anchor.beat);
            anchor.sample_frame = normalize_zero(anchor.sample_frame);
            if index > 0 && anchor.beat <= prev_anchor_beat {
                return Err(TempoMapError::WarpAnchorsNotStrictlyIncreasing {
                    index,
                    field: "beat",
                });
            }
            if index > 0 && anchor.sample_frame <= prev_anchor_frame {
                return Err(TempoMapError::WarpAnchorsNotStrictlyIncreasing {
                    index,
                    field: "sample_frame",
                });
            }
            prev_anchor_beat = anchor.beat;
            prev_anchor_frame = anchor.sample_frame;
        }

        self.seconds_at_point.clear();
        self.seconds_at_point.reserve(self.tempo_points.len());
        self.seconds_at_point.push(0.0);
        let mut acc_sec = 0.0;
        for idx in 0..self.tempo_points.len() - 1 {
            let p0 = self.tempo_points[idx];
            let p1 = self.tempo_points[idx + 1];
            let seg_len_beats = p1.beat - p0.beat;
            let dt = segment_elapsed_seconds(p0.bpm, p1.bpm, p0.curve, seg_len_beats, 1.0);
            acc_sec += dt;
            if !acc_sec.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    context: "预计算速度段累计时长",
                });
            }
            self.seconds_at_point.push(normalize_zero(acc_sec));
        }

        self.beats_at_time_sig.clear();
        self.beats_at_time_sig.reserve(self.time_signatures.len());
        self.beats_at_time_sig.push(0.0);
        let mut acc_beats = 0.0;
        for idx in 0..self.time_signatures.len() - 1 {
            let cur = self.time_signatures[idx];
            let next = self.time_signatures[idx + 1];
            let bars = next.bar - cur.bar;
            acc_beats += (bars as f64) * cur.beats_per_bar();
            if !acc_beats.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    context: "预计算拍号变更累计拍数",
                });
            }
            self.beats_at_time_sig.push(normalize_zero(acc_beats));
        }

        Ok(())
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(beat, "beat")?;
        let idx = self.find_tempo_segment_for_beat(beat);
        let p0 = self.tempo_points[idx];
        if idx + 1 >= self.tempo_points.len() {
            return Ok(p0.bpm);
        }
        let p1 = self.tempo_points[idx + 1];
        let u = ((beat - p0.beat) / (p1.beat - p0.beat)).clamp(0.0, 1.0);
        Ok(segment_bpm_at_u(p0.bpm, p1.bpm, p0.curve, u))
    }

    pub fn beats_to_seconds(&self, beat: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(beat, "beat")?;
        let idx = self.find_tempo_segment_for_beat(beat);
        let p0 = self.tempo_points[idx];
        let base_sec = self.seconds_at_point[idx];
        if idx + 1 >= self.tempo_points.len() {
            let delta = (beat - p0.beat) * (60.0 / p0.bpm);
            let total = base_sec + delta;
            if !total.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    context: "拍子转换为秒",
                });
            }
            return Ok(normalize_zero(total));
        }
        let p1 = self.tempo_points[idx + 1];
        let seg_len_beats = p1.beat - p0.beat;
        let u = ((beat - p0.beat) / seg_len_beats).clamp(0.0, 1.0);
        let dt = segment_elapsed_seconds(p0.bpm, p1.bpm, p0.curve, seg_len_beats, u);
        let total = base_sec + dt;
        if !total.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "拍子转换为秒",
            });
        }
        Ok(normalize_zero(total))
    }

    pub fn seconds_to_beats(&self, seconds: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(seconds, "seconds")?;
        let idx = self.find_tempo_segment_for_seconds(seconds);
        let p0 = self.tempo_points[idx];
        let base_sec = self.seconds_at_point[idx];
        let local_sec = (seconds - base_sec).max(0.0);
        if idx + 1 >= self.tempo_points.len() {
            let beat = p0.beat + local_sec * (p0.bpm / 60.0);
            if !beat.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    context: "秒转换为拍子",
                });
            }
            return Ok(normalize_zero(beat));
        }
        let p1 = self.tempo_points[idx + 1];
        let seg_len_beats = p1.beat - p0.beat;
        let seg_sec = (self.seconds_at_point[idx + 1] - base_sec).max(0.0);
        let u = if seg_sec <= 0.0 {
            0.0
        } else {
            segment_invert_elapsed_seconds(
                p0.bpm,
                p1.bpm,
                p0.curve,
                seg_len_beats,
                local_sec.min(seg_sec),
                seg_sec,
            )
        };
        let beat = p0.beat + u * seg_len_beats;
        if !beat.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "秒转换为拍子",
            });
        }
        Ok(normalize_zero(beat))
    }

    pub fn beats_to_frames(&self, beat: f64) -> Result<f64, TempoMapError> {
        let sec = self.beats_to_seconds(beat)?;
        let frames = sec * f64::from(self.sample_rate_hz);
        if !frames.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "拍子转换为采样帧",
            });
        }
        Ok(normalize_zero(frames))
    }

    pub fn beats_to_frame_rounded(&self, beat: f64) -> Result<u64, TempoMapError> {
        let frames = self.beats_to_frames(beat)?;
        let rounded = frames.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > (u64::MAX as f64) {
            return Err(TempoMapError::NumericOverflow {
                context: "拍子转换为整数采样帧",
            });
        }
        Ok(rounded as u64)
    }

    pub fn frames_to_beats(&self, frame: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(frame, "frame")?;
        let sec = frame / f64::from(self.sample_rate_hz);
        self.seconds_to_beats(sec)
    }

    pub fn frames_u64_to_beats(&self, frame: u64) -> Result<f64, TempoMapError> {
        self.frames_to_beats(frame as f64)
    }

    pub fn bar_beat_to_beat(&self, pos: BarBeat) -> Result<f64, TempoMapError> {
        if pos.bar == 0 {
            return Err(TempoMapError::InvalidBarBeat {
                bar: pos.bar,
                beat: format_canonical_f64(pos.beat),
                beats_per_bar: String::from("未定义"),
            });
        }
        if !pos.beat.is_finite() {
            return Err(TempoMapError::InvalidBarBeat {
                bar: pos.bar,
                beat: format_canonical_f64(pos.beat),
                beats_per_bar: String::from("未定义"),
            });
        }
        let idx = self.find_time_sig_for_bar(pos.bar);
        let ts = self.time_signatures[idx];
        let bpb = ts.beats_per_bar();
        if pos.beat < 1.0 || pos.beat >= 1.0 + bpb {
            return Err(TempoMapError::InvalidBarBeat {
                bar: pos.bar,
                beat: format_canonical_f64(pos.beat),
                beats_per_bar: format_canonical_f64(bpb),
            });
        }
        let base_beats = self.beats_at_time_sig[idx];
        let bars_offset = pos.bar - ts.bar;
        let total = base_beats + (bars_offset as f64) * bpb + (pos.beat - 1.0);
        if !total.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "小节拍位置转换为绝对拍子",
            });
        }
        Ok(normalize_zero(total))
    }

    pub fn beat_to_bar_beat(&self, beat: f64) -> Result<BarBeat, TempoMapError> {
        validate_non_negative_finite(beat, "beat")?;
        let idx = self.find_time_sig_for_beat(beat);
        let ts = self.time_signatures[idx];
        let bpb = ts.beats_per_bar();
        let rel_beats = (beat - self.beats_at_time_sig[idx]).max(0.0);
        let bar_offset_f = (rel_beats / bpb).floor();
        if !bar_offset_f.is_finite() || bar_offset_f < 0.0 || bar_offset_f > (u64::MAX as f64) {
            return Err(TempoMapError::NumericOverflow {
                context: "绝对拍子转换为小节号",
            });
        }
        let bar_offset = bar_offset_f as u64;
        let bar = ts
            .bar
            .checked_add(bar_offset)
            .ok_or(TempoMapError::NumericOverflow {
                context: "小节号累加溢出",
            })?;
        let beat_in_bar = (rel_beats - bar_offset_f * bpb).max(0.0) + 1.0;
        Ok(BarBeat {
            bar,
            beat: normalize_zero(beat_in_bar),
        })
    }

    pub fn set_anchor_locked(&mut self, id: u64, locked: bool) -> Result<(), TempoMapError> {
        let anchor = self
            .warp_anchors
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or(TempoMapError::AnchorNotFound { id })?;
        anchor.locked = locked;
        Ok(())
    }

    pub fn update_anchor_position(
        &mut self,
        id: u64,
        new_beat: f64,
        new_sample_frame: f64,
    ) -> Result<(), TempoMapError> {
        let index = self
            .warp_anchors
            .iter()
            .position(|a| a.id == id)
            .ok_or(TempoMapError::AnchorNotFound { id })?;
        if self.warp_anchors[index].locked {
            return Err(TempoMapError::AnchorLocked { id });
        }
        let prev = self.warp_anchors[index];
        self.warp_anchors[index].beat = new_beat;
        self.warp_anchors[index].sample_frame = new_sample_frame;
        if let Err(err) = self.validate_and_rebuild() {
            self.warp_anchors[index] = prev;
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_anchor(&mut self, id: u64) -> Result<WarpAnchor, TempoMapError> {
        let index = self
            .warp_anchors
            .iter()
            .position(|a| a.id == id)
            .ok_or(TempoMapError::AnchorNotFound { id })?;
        if self.warp_anchors[index].locked {
            return Err(TempoMapError::AnchorLocked { id });
        }
        let removed = self.warp_anchors.remove(index);
        Ok(removed)
    }

    pub fn clear_unlocked_anchors(&mut self) -> usize {
        let before = self.warp_anchors.len();
        self.warp_anchors.retain(|a| a.locked);
        before - self.warp_anchors.len()
    }

    pub fn source_frame_to_beat(&self, source_frame: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(source_frame, "source_frame")?;
        if self.warp_anchors.len() < 2 {
            return Err(TempoMapError::InsufficientWarpAnchors {
                count: self.warp_anchors.len(),
            });
        }
        let n = self.warp_anchors.len();
        let (a0, a1) = if source_frame <= self.warp_anchors[0].sample_frame {
            (self.warp_anchors[0], self.warp_anchors[1])
        } else if source_frame >= self.warp_anchors[n - 1].sample_frame {
            (self.warp_anchors[n - 2], self.warp_anchors[n - 1])
        } else {
            let mut idx = 0;
            for i in 0..n - 1 {
                if source_frame >= self.warp_anchors[i].sample_frame
                    && source_frame <= self.warp_anchors[i + 1].sample_frame
                {
                    idx = i;
                    break;
                }
            }
            (self.warp_anchors[idx], self.warp_anchors[idx + 1])
        };
        let ratio = (source_frame - a0.sample_frame) / (a1.sample_frame - a0.sample_frame);
        let beat = a0.beat + ratio * (a1.beat - a0.beat);
        if !beat.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "锚点采样帧转换为拍子",
            });
        }
        Ok(normalize_zero(beat))
    }

    pub fn beat_to_source_frame(&self, beat: f64) -> Result<f64, TempoMapError> {
        validate_non_negative_finite(beat, "beat")?;
        if self.warp_anchors.len() < 2 {
            return Err(TempoMapError::InsufficientWarpAnchors {
                count: self.warp_anchors.len(),
            });
        }
        let n = self.warp_anchors.len();
        let (a0, a1) = if beat <= self.warp_anchors[0].beat {
            (self.warp_anchors[0], self.warp_anchors[1])
        } else if beat >= self.warp_anchors[n - 1].beat {
            (self.warp_anchors[n - 2], self.warp_anchors[n - 1])
        } else {
            let mut idx = 0;
            for i in 0..n - 1 {
                if beat >= self.warp_anchors[i].beat && beat <= self.warp_anchors[i + 1].beat {
                    idx = i;
                    break;
                }
            }
            (self.warp_anchors[idx], self.warp_anchors[idx + 1])
        };
        let ratio = (beat - a0.beat) / (a1.beat - a0.beat);
        let frame = a0.sample_frame + ratio * (a1.sample_frame - a0.sample_frame);
        if !frame.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                context: "锚点拍子转换为采样帧",
            });
        }
        Ok(normalize_zero(frame))
    }

    pub fn verify_anchor_alignment(
        &self,
        tolerance_frames: f64,
    ) -> Result<AnchorDriftReport, TempoMapError> {
        validate_non_negative_finite(tolerance_frames, "tolerance_frames")?;
        let mut items = Vec::with_capacity(self.warp_anchors.len());
        let mut max_abs = 0.0_f64;
        let mut all_ok = true;
        for anchor in &self.warp_anchors {
            let map_frame = self.beats_to_frames(anchor.beat)?;
            let delta_frames = anchor.sample_frame - map_frame;
            let abs_delta = delta_frames.abs();
            if abs_delta > max_abs {
                max_abs = abs_delta;
            }
            let within = abs_delta <= tolerance_frames;
            if !within {
                all_ok = false;
            }
            items.push(AnchorDriftItem {
                id: anchor.id,
                beat: anchor.beat,
                anchor_frame: anchor.sample_frame,
                map_frame,
                delta_frames: normalize_zero(delta_frames),
                within_tolerance: within,
            });
        }
        Ok(AnchorDriftReport {
            tolerance_frames: normalize_zero(tolerance_frames),
            max_abs_delta_frames: normalize_zero(max_abs),
            all_within_tolerance: all_ok,
            items,
        })
    }

    pub fn to_deterministic_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        let _ = write!(
            out,
            "\"schema_version\":{},\"sample_rate_hz\":{},\"tempo_points\":[",
            self.schema_version, self.sample_rate_hz
        );
        for (i, p) in self.tempo_points.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('{');
            let _ = write!(
                out,
                "\"beat\":{},\"bpm\":{},\"curve\":",
                format_canonical_f64(p.beat),
                format_canonical_f64(p.bpm)
            );
            match p.curve {
                TempoCurveKind::Step => out.push_str("{\"kind\":\"step\"}"),
                TempoCurveKind::Linear => out.push_str("{\"kind\":\"linear\"}"),
                TempoCurveKind::SmoothStep => out.push_str("{\"kind\":\"smooth_step\"}"),
                TempoCurveKind::Power { exponent } => {
                    let _ = write!(
                        out,
                        "{{\"kind\":\"power\",\"exponent\":{}}}",
                        format_canonical_f64(exponent)
                    );
                }
            }
            out.push('}');
        }
        out.push_str("],\"time_signatures\":[");
        for (i, ts) in self.time_signatures.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"bar\":{},\"numerator\":{},\"denominator\":{}}}",
                ts.bar, ts.numerator, ts.denominator
            );
        }
        out.push_str("],\"warp_anchors\":[");
        for (i, a) in self.warp_anchors.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"id\":{},\"beat\":{},\"sample_frame\":{},\"locked\":{}}}",
                a.id,
                format_canonical_f64(a.beat),
                format_canonical_f64(a.sample_frame),
                if a.locked { "true" } else { "false" }
            );
        }
        out.push_str("]}");
        out
    }

    pub fn from_json(input: &str) -> Result<Self, TempoMapError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_value()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(TempoMapError::JsonParse {
                offset: parser.pos,
                detail: String::from("JSON 文本末尾存在多余字符"),
            });
        }
        let obj = expect_object(value, "根对象")?;
        let allowed_root = [
            "schema_version",
            "sample_rate_hz",
            "tempo_points",
            "time_signatures",
            "warp_anchors",
        ];
        ensure_only_keys(&obj, &allowed_root, "根对象")?;

        let schema_version = expect_u32(&obj, "schema_version", "根对象")?;
        if schema_version != TEMPO_MAP_WARP_SCHEMA_VERSION_V1 {
            return Err(TempoMapError::SchemaVersionUnsupported {
                found: schema_version,
                expected: TEMPO_MAP_WARP_SCHEMA_VERSION_V1,
            });
        }
        let sample_rate_hz = expect_u32(&obj, "sample_rate_hz", "根对象")?;

        let tempo_arr = expect_array(&obj, "tempo_points", "根对象")?;
        let mut tempo_points = Vec::with_capacity(tempo_arr.len());
        let allowed_tp = ["beat", "bpm", "curve"];
        for item in tempo_arr {
            let tp_obj = expect_object(item, "tempo_points[]")?;
            ensure_only_keys(&tp_obj, &allowed_tp, "tempo_points[]")?;
            let beat = expect_f64(&tp_obj, "beat", "tempo_points[]")?;
            let bpm = expect_f64(&tp_obj, "bpm", "tempo_points[]")?;
            let curve_val = get_required(&tp_obj, "curve", "tempo_points[]")?;
            let curve_obj = expect_object(curve_val.clone(), "curve")?;
            let kind = expect_string(&curve_obj, "kind", "curve")?;
            let curve = match kind.as_str() {
                "step" => {
                    ensure_only_keys(&curve_obj, &["kind"], "curve")?;
                    TempoCurveKind::Step
                }
                "linear" => {
                    ensure_only_keys(&curve_obj, &["kind"], "curve")?;
                    TempoCurveKind::Linear
                }
                "smooth_step" => {
                    ensure_only_keys(&curve_obj, &["kind"], "curve")?;
                    TempoCurveKind::SmoothStep
                }
                "power" => {
                    ensure_only_keys(&curve_obj, &["kind", "exponent"], "curve")?;
                    let exponent = expect_f64(&curve_obj, "exponent", "curve")?;
                    TempoCurveKind::Power { exponent }
                }
                other => {
                    return Err(TempoMapError::JsonSchema {
                        detail: format!("未知的速度曲线类型：{other}"),
                    });
                }
            };
            tempo_points.push(TempoPoint { beat, bpm, curve });
        }

        let ts_arr = expect_array(&obj, "time_signatures", "根对象")?;
        let mut time_signatures = Vec::with_capacity(ts_arr.len());
        let allowed_ts = ["bar", "numerator", "denominator"];
        for item in ts_arr {
            let ts_obj = expect_object(item, "time_signatures[]")?;
            ensure_only_keys(&ts_obj, &allowed_ts, "time_signatures[]")?;
            let bar = expect_u64(&ts_obj, "bar", "time_signatures[]")?;
            let numerator = expect_u16(&ts_obj, "numerator", "time_signatures[]")?;
            let denominator = expect_u16(&ts_obj, "denominator", "time_signatures[]")?;
            time_signatures.push(TimeSignatureChange {
                bar,
                numerator,
                denominator,
            });
        }

        let anchor_arr = expect_array(&obj, "warp_anchors", "根对象")?;
        let mut warp_anchors = Vec::with_capacity(anchor_arr.len());
        let allowed_anchor = ["id", "beat", "sample_frame", "locked"];
        for item in anchor_arr {
            let a_obj = expect_object(item, "warp_anchors[]")?;
            ensure_only_keys(&a_obj, &allowed_anchor, "warp_anchors[]")?;
            let id = expect_u64(&a_obj, "id", "warp_anchors[]")?;
            let beat = expect_f64(&a_obj, "beat", "warp_anchors[]")?;
            let sample_frame = expect_f64(&a_obj, "sample_frame", "warp_anchors[]")?;
            let locked = expect_bool(&a_obj, "locked", "warp_anchors[]")?;
            warp_anchors.push(WarpAnchor {
                id,
                beat,
                sample_frame,
                locked,
            });
        }

        Self::new(sample_rate_hz, tempo_points, time_signatures, warp_anchors)
    }

    pub fn content_digest(&self) -> u64 {
        fnv1a_64(self.to_deterministic_json().as_bytes())
    }

    pub fn content_digest_hex(&self) -> String {
        fnv1a_64_hex(self.to_deterministic_json().as_bytes())
    }

    fn find_tempo_segment_for_beat(&self, beat: f64) -> usize {
        let mut lo = 0;
        let mut hi = self.tempo_points.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.tempo_points[mid].beat <= beat {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn find_tempo_segment_for_seconds(&self, seconds: f64) -> usize {
        let mut lo = 0;
        let mut hi = self.seconds_at_point.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.seconds_at_point[mid] <= seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn find_time_sig_for_bar(&self, bar: u64) -> usize {
        let mut lo = 0;
        let mut hi = self.time_signatures.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.time_signatures[mid].bar <= bar {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn find_time_sig_for_beat(&self, beat: f64) -> usize {
        let mut lo = 0;
        let mut hi = self.beats_at_time_sig.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.beats_at_time_sig[mid] <= beat {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

pub fn fnv1a_64_hex(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a_64(bytes))
}

fn segment_bpm_at_u(b0: f64, b1: f64, curve: TempoCurveKind, u: f64) -> f64 {
    let uc = u.clamp(0.0, 1.0);
    match curve {
        TempoCurveKind::Step => b0,
        TempoCurveKind::Linear => b0 + (b1 - b0) * uc,
        TempoCurveKind::SmoothStep => {
            let s = uc * uc * (3.0 - 2.0 * uc);
            b0 + (b1 - b0) * s
        }
        TempoCurveKind::Power { exponent } => b0 + (b1 - b0) * uc.powf(exponent),
    }
}

fn segment_elapsed_seconds(
    b0: f64,
    b1: f64,
    curve: TempoCurveKind,
    seg_len_beats: f64,
    u: f64,
) -> f64 {
    let uc = u.clamp(0.0, 1.0);
    if uc == 0.0 || seg_len_beats == 0.0 {
        return 0.0;
    }
    let db = b1 - b0;
    match curve {
        TempoCurveKind::Step => 60.0 * seg_len_beats * uc / b0,
        TempoCurveKind::Linear => {
            if db.abs() <= BPM_EPS {
                return 60.0 * seg_len_beats * uc / b0;
            }
            let x = (db * uc) / b0;
            if x.abs() < TAYLOR_RATIO_EPS {
                let series = 1.0 - x * (0.5 - x * (1.0 / 3.0 - x * 0.25));
                60.0 * seg_len_beats * uc / b0 * series
            } else {
                (60.0 * seg_len_beats / db) * x.ln_1p()
            }
        }
        TempoCurveKind::SmoothStep | TempoCurveKind::Power { .. } => {
            if db.abs() <= BPM_EPS {
                return 60.0 * seg_len_beats * uc / b0;
            }
            let step = uc / (QUADRATURE_SUBINTERVALS as f64);
            let mut sum = 0.0;
            for s in 0..QUADRATURE_SUBINTERVALS {
                let left = (s as f64) * step;
                let mut local = 0.0;
                for k in 0..GAUSS_LEGENDRE_8_NODES.len() {
                    let pt = left + step * GAUSS_LEGENDRE_8_NODES[k];
                    let bpm = segment_bpm_at_u(b0, b1, curve, pt);
                    local += GAUSS_LEGENDRE_8_WEIGHTS[k] / bpm;
                }
                sum += local * step;
            }
            60.0 * seg_len_beats * sum
        }
    }
}

fn segment_invert_elapsed_seconds(
    b0: f64,
    b1: f64,
    curve: TempoCurveKind,
    seg_len_beats: f64,
    target_sec: f64,
    seg_sec: f64,
) -> f64 {
    if target_sec <= 0.0 {
        return 0.0;
    }
    if target_sec >= seg_sec {
        return 1.0;
    }
    let db = b1 - b0;
    match curve {
        TempoCurveKind::Step => (target_sec * b0 / (60.0 * seg_len_beats)).clamp(0.0, 1.0),
        TempoCurveKind::Linear => {
            if db.abs() <= BPM_EPS {
                return (target_sec * b0 / (60.0 * seg_len_beats)).clamp(0.0, 1.0);
            }
            let exponent = (db * target_sec) / (60.0 * seg_len_beats);
            let u = (b0 * exponent.exp_m1()) / db;
            u.clamp(0.0, 1.0)
        }
        TempoCurveKind::SmoothStep | TempoCurveKind::Power { .. } => {
            if db.abs() <= BPM_EPS {
                return (target_sec * b0 / (60.0 * seg_len_beats)).clamp(0.0, 1.0);
            }
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            let mut u = (target_sec / seg_sec).clamp(0.0, 1.0);
            for _ in 0..MAX_BISECT_ITERS {
                let f = segment_elapsed_seconds(b0, b1, curve, seg_len_beats, u) - target_sec;
                if f.abs() <= INVERSE_REL_EPS * seg_sec.max(1.0) {
                    return u.clamp(0.0, 1.0);
                }
                if f < 0.0 {
                    lo = u;
                } else {
                    hi = u;
                }
                if hi - lo <= INVERSE_REL_EPS {
                    return 0.5 * (lo + hi);
                }
                let bpm = segment_bpm_at_u(b0, b1, curve, u);
                let df = 60.0 * seg_len_beats / bpm;
                let cand = u - f / df;
                if cand > lo && cand < hi {
                    u = cand;
                } else {
                    u = 0.5 * (lo + hi);
                }
            }
            0.5 * (lo + hi)
        }
    }
}

fn validate_non_negative_finite(value: f64, field: &'static str) -> Result<(), TempoMapError> {
    if !value.is_finite() || value < 0.0 {
        return Err(TempoMapError::OutOfRange {
            field,
            reason: String::from("必须是有限且非负的数值"),
        });
    }
    Ok(())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn format_canonical_f64(value: f64) -> String {
    let v = normalize_zero(value);
    if !v.is_finite() {
        return format!("{v}");
    }
    let s = format!("{v}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
    Null,
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, TempoMapError> {
        let b = self.peek().ok_or_else(|| TempoMapError::JsonParse {
            offset: self.pos,
            detail: String::from("意外到达文本末尾"),
        })?;
        self.pos += 1;
        Ok(b)
    }

    fn parse_value(&mut self) -> Result<JsonValue, TempoMapError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(TempoMapError::JsonParse {
                offset: self.pos,
                detail: format!("意外字符：{}", other as char),
            }),
            None => Err(TempoMapError::JsonParse {
                offset: self.pos,
                detail: String::from("期望 JSON 值，但已到达末尾"),
            }),
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), TempoMapError> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(TempoMapError::JsonParse {
                offset: self.pos,
                detail: String::from("字面量语法错误"),
            })
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, TempoMapError> {
        self.next_byte()?;
        self.skip_ws();
        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key_offset = self.pos;
            if self.peek() != Some(b'"') {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("对象键必须是字符串"),
                });
            }
            let key = self.parse_string()?;
            if !seen.insert(key.clone()) {
                return Err(TempoMapError::JsonParse {
                    offset: key_offset,
                    detail: format!("对象存在重复键：{key}"),
                });
            }
            self.skip_ws();
            if self.next_byte()? != b':' {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("对象键后缺少冒号"),
                });
            }
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_ws();
            match self.next_byte()? {
                b',' => {}
                b'}' => break,
                _ => {
                    return Err(TempoMapError::JsonParse {
                        offset: self.pos,
                        detail: String::from("对象项之间缺少逗号或结束大括号"),
                    });
                }
            }
        }
        Ok(JsonValue::Object(entries))
    }

    fn parse_array(&mut self) -> Result<JsonValue, TempoMapError> {
        self.next_byte()?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_ws();
            match self.next_byte()? {
                b',' => {}
                b']' => break,
                _ => {
                    return Err(TempoMapError::JsonParse {
                        offset: self.pos,
                        detail: String::from("数组元素之间缺少逗号或结束方括号"),
                    });
                }
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, TempoMapError> {
        self.next_byte()?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let start = self.pos;
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self.next_byte()?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        let ch = char::from_u32(u32::from(code)).ok_or_else(|| {
                            TempoMapError::JsonParse {
                                offset: self.pos,
                                detail: String::from("无效的 Unicode 转义码位"),
                            }
                        })?;
                        out.push(ch);
                    }
                    _ => {
                        return Err(TempoMapError::JsonParse {
                            offset: self.pos,
                            detail: String::from("不支持的转义字符"),
                        });
                    }
                }
            } else if b < 0x20 {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("字符串包含未转义的控制字符"),
                });
            } else {
                let tail = std::str::from_utf8(&self.bytes[start..]).map_err(|_| {
                    TempoMapError::JsonParse {
                        offset: start,
                        detail: String::from("无效的 UTF-8 字节序列"),
                    }
                })?;
                let ch = tail.chars().next().ok_or(TempoMapError::JsonParse {
                    offset: start,
                    detail: String::from("意外的字符串结束"),
                })?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(TempoMapError::JsonParse {
            offset: self.pos,
            detail: String::from("字符串缺少闭合引号"),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, TempoMapError> {
        let mut val = 0_u16;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => {
                    return Err(TempoMapError::JsonParse {
                        offset: self.pos,
                        detail: String::from("Unicode 转义必须是 4 位十六进制数字"),
                    });
                }
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, TempoMapError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("无效的数字格式"),
                });
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("小数点后缺少数字"),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(TempoMapError::JsonParse {
                    offset: self.pos,
                    detail: String::from("指数部分缺少数字"),
                });
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            TempoMapError::JsonParse {
                offset: start,
                detail: String::from("数字文本 UTF-8 无效"),
            }
        })?;
        Ok(JsonValue::Number(raw.to_string()))
    }
}

fn expect_object(
    value: JsonValue,
    context: &str,
) -> Result<Vec<(String, JsonValue)>, TempoMapError> {
    match value {
        JsonValue::Object(entries) => Ok(entries),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("字段“{context}”必须是 JSON 对象"),
        }),
    }
}

fn ensure_only_keys(
    entries: &[(String, JsonValue)],
    allowed: &[&str],
    context: &str,
) -> Result<(), TempoMapError> {
    for (k, _) in entries {
        if !allowed.contains(&k.as_str()) {
            return Err(TempoMapError::JsonSchema {
                detail: format!("对象“{context}”包含未知字段：{k}"),
            });
        }
    }
    Ok(())
}

fn get_required<'a>(
    entries: &'a [(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<&'a JsonValue, TempoMapError> {
    entries
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
        .ok_or_else(|| TempoMapError::JsonSchema {
            detail: format!("对象“{context}”缺少必填字段：{key}"),
        })
}

fn expect_array(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<Vec<JsonValue>, TempoMapError> {
    match get_required(entries, key, context)? {
        JsonValue::Array(items) => Ok(items.clone()),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”必须是数组"),
        }),
    }
}

fn expect_string(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<String, TempoMapError> {
    match get_required(entries, key, context)? {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”必须是字符串"),
        }),
    }
}

fn expect_bool(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<bool, TempoMapError> {
    match get_required(entries, key, context)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”必须是布尔值"),
        }),
    }
}

fn expect_f64(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<f64, TempoMapError> {
    match get_required(entries, key, context)? {
        JsonValue::Number(raw) => raw.parse::<f64>().map_err(|_| TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”不是合法浮点数：{raw}"),
        }),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”必须是数字"),
        }),
    }
}

fn expect_u64(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<u64, TempoMapError> {
    match get_required(entries, key, context)? {
        JsonValue::Number(raw) => raw.parse::<u64>().map_err(|_| TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”不是合法非负整数：{raw}"),
        }),
        _ => Err(TempoMapError::JsonSchema {
            detail: format!("对象“{context}”的字段“{key}”必须是整数"),
        }),
    }
}

fn expect_u32(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<u32, TempoMapError> {
    let val = expect_u64(entries, key, context)?;
    u32::try_from(val).map_err(|_| TempoMapError::JsonSchema {
        detail: format!("对象“{context}”的字段“{key}”超出 u32 范围：{val}"),
    })
}

fn expect_u16(
    entries: &[(String, JsonValue)],
    key: &str,
    context: &str,
) -> Result<u16, TempoMapError> {
    let val = expect_u64(entries, key, context)?;
    u16::try_from(val).map_err(|_| TempoMapError::JsonSchema {
        detail: format!("对象“{context}”的字段“{key}”超出 u16 范围：{val}"),
    })
}
