use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const OMF2_MAX_EMBEDDED_BYTES: u64 = 2_147_483_648;
const OMF1_MAX_EMBEDDED_BYTES: u64 = 1_073_741_824;
const AAF11_RECOMMENDED_EMBEDDED_BYTES: u64 = 4_294_967_296;
const AAF12_RECOMMENDED_EMBEDDED_BYTES: u64 = 8_589_934_592;
const MUTE_FLOOR_MILLI_DB: i32 = -144_000;
const DEFAULT_MIN_GAIN_MILLI_DB: i32 = -96_000;
const DEFAULT_MAX_GAIN_MILLI_DB: i32 = 24_000;
const RATE_PPM_UNITY: u64 = 1_000_000;
const MIN_RATE_PPM: u64 = 100_000;
const MAX_RATE_PPM: u64 = 8_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const FADE_DEVIATION_SAMPLES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterchangeError {
    EmptyIdentifier {
        field: String,
    },
    InvalidFrameRate {
        numerator: u64,
        denominator: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBitDepth {
        bit_depth: u16,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidClipLength {
        clip_uid: String,
    },
    InvalidPlaybackRate {
        clip_uid: String,
        rate_ppm: u64,
    },
    SourceRangeOverflow {
        clip_uid: String,
        source_in_frames: u64,
        required_frames: u64,
        source_total_frames: u64,
    },
    DuplicateTrackId {
        track_id: String,
    },
    DuplicateClipUid {
        clip_uid: String,
    },
    MissingSourceMob {
        clip_uid: String,
        source_mob_uid: String,
    },
    DuplicateSourceMob {
        source_mob_uid: String,
    },
    InvalidGainValue {
        clip_uid: String,
        reason: String,
    },
    InvalidEnvelopeOrder {
        clip_uid: String,
        frame_offset: u64,
    },
    EnvelopeOutOfRange {
        clip_uid: String,
        frame_offset: u64,
        clip_length_frames: u64,
    },
    InvalidFadeLength {
        clip_uid: String,
        fade_in_frames: u64,
        fade_out_frames: u64,
        clip_length_frames: u64,
    },
    TrackClipOverlap {
        track_id: String,
        first_clip_uid: String,
        second_clip_uid: String,
    },
    ArithmeticOverflow {
        context: String,
    },
    InvalidGainBounds {
        min_milli_db: i32,
        max_milli_db: i32,
    },
    InvalidDiagnosticLimit {
        max_entries: usize,
    },
}

impl fmt::Display for InterchangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{}", field)
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => {
                write!(f, "非法时间码帧率：{}/{}", numerator, denominator)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "非法音频采样率：{} Hz", sample_rate_hz)
            }
            Self::InvalidBitDepth { bit_depth } => {
                write!(f, "非法采样位深：{} bit", bit_depth)
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "非法声道数：{}", channels)
            }
            Self::InvalidClipLength { clip_uid } => {
                write!(f, "片段长度必须大于零：{}", clip_uid)
            }
            Self::InvalidPlaybackRate { clip_uid, rate_ppm } => {
                write!(
                    f,
                    "片段播放速率超出允许范围（{} ppm）：{}",
                    rate_ppm, clip_uid
                )
            }
            Self::SourceRangeOverflow {
                clip_uid,
                source_in_frames,
                required_frames,
                source_total_frames,
            } => {
                write!(
                    f,
                    "片段源媒体区间越界：{}（入点 {} + 需求 {} > 总长 {}）",
                    clip_uid, source_in_frames, required_frames, source_total_frames
                )
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "重复的轨道标识：{}", track_id)
            }
            Self::DuplicateClipUid { clip_uid } => {
                write!(f, "重复的片段唯一标识：{}", clip_uid)
            }
            Self::MissingSourceMob {
                clip_uid,
                source_mob_uid,
            } => {
                write!(
                    f,
                    "片段 {} 引用的源媒体对象不存在：{}",
                    clip_uid, source_mob_uid
                )
            }
            Self::DuplicateSourceMob { source_mob_uid } => {
                write!(f, "重复的源媒体对象标识：{}", source_mob_uid)
            }
            Self::InvalidGainValue { clip_uid, reason } => {
                write!(f, "片段 {} 的增益参数无效：{}", clip_uid, reason)
            }
            Self::InvalidEnvelopeOrder {
                clip_uid,
                frame_offset,
            } => {
                write!(
                    f,
                    "片段 {} 的增益包络控制点未按帧偏移严格递增：{}",
                    clip_uid, frame_offset
                )
            }
            Self::EnvelopeOutOfRange {
                clip_uid,
                frame_offset,
                clip_length_frames,
            } => {
                write!(
                    f,
                    "片段 {} 的增益包络点超出片段长度：偏移 {} > 长度 {}",
                    clip_uid, frame_offset, clip_length_frames
                )
            }
            Self::InvalidFadeLength {
                clip_uid,
                fade_in_frames,
                fade_out_frames,
                clip_length_frames,
            } => {
                write!(
                    f,
                    "片段 {} 的淡入淡出长度之和超出片段长度：{} + {} > {}",
                    clip_uid, fade_in_frames, fade_out_frames, clip_length_frames
                )
            }
            Self::TrackClipOverlap {
                track_id,
                first_clip_uid,
                second_clip_uid,
            } => {
                write!(
                    f,
                    "轨道 {} 上存在未声明交叉淡变的重叠片段：{} 与 {}",
                    track_id, first_clip_uid, second_clip_uid
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间基或体积计算发生整数溢出：{}", context)
            }
            Self::InvalidGainBounds {
                min_milli_db,
                max_milli_db,
            } => {
                write!(
                    f,
                    "增益上下限配置非法：{} mB > {} mB",
                    min_milli_db, max_milli_db
                )
            }
            Self::InvalidDiagnosticLimit { max_entries } => {
                write!(f, "诊断日志容量必须大于零：{}", max_entries)
            }
        }
    }
}

impl std::error::Error for InterchangeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterchangeContainerFormat {
    Omf1,
    Omf2,
    Aaf11,
    Aaf12,
}

impl InterchangeContainerFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Omf1 => "OMF-1.0",
            Self::Omf2 => "OMF-2.0",
            Self::Aaf11 => "AAF-1.1",
            Self::Aaf12 => "AAF-1.2",
        }
    }

    pub fn embedded_size_limit_bytes(self) -> u64 {
        match self {
            Self::Omf1 => OMF1_MAX_EMBEDDED_BYTES,
            Self::Omf2 => OMF2_MAX_EMBEDDED_BYTES,
            Self::Aaf11 => AAF11_RECOMMENDED_EMBEDDED_BYTES,
            Self::Aaf12 => AAF12_RECOMMENDED_EMBEDDED_BYTES,
        }
    }

    pub fn supports_static_clip_gain(self) -> bool {
        !matches!(self, Self::Omf1)
    }

    pub fn supports_clip_gain_envelope(self) -> bool {
        matches!(self, Self::Aaf11 | Self::Aaf12)
    }

    pub fn supports_fade_curve(self, curve: FadeCurveKind) -> bool {
        match self {
            Self::Omf1 => matches!(curve, FadeCurveKind::Linear | FadeCurveKind::ConstantGain),
            Self::Omf2 => matches!(
                curve,
                FadeCurveKind::Linear | FadeCurveKind::EqualPower | FadeCurveKind::ConstantGain
            ),
            Self::Aaf11 => matches!(
                curve,
                FadeCurveKind::Linear
                    | FadeCurveKind::Logarithmic
                    | FadeCurveKind::EqualPower
                    | FadeCurveKind::ConstantGain
            ),
            Self::Aaf12 => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeRate {
    pub numerator: u64,
    pub denominator: u64,
    pub drop_frame: bool,
}

impl TimecodeRate {
    pub fn new(
        numerator: u64,
        denominator: u64,
        drop_frame: bool,
    ) -> Result<Self, InterchangeError> {
        if numerator == 0 || denominator == 0 {
            return Err(InterchangeError::InvalidFrameRate {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
            drop_frame,
        })
    }

    pub fn ntsc_23976() -> Self {
        Self {
            numerator: 24_000,
            denominator: 1_001,
            drop_frame: false,
        }
    }

    pub fn film_24() -> Self {
        Self {
            numerator: 24,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn pal_25() -> Self {
        Self {
            numerator: 25,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn ntsc_2997_df() -> Self {
        Self {
            numerator: 30_000,
            denominator: 1_001,
            drop_frame: true,
        }
    }

    pub fn rate_30() -> Self {
        Self {
            numerator: 30,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn frames_to_samples(
        self,
        frames: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, InterchangeError> {
        if sample_rate_hz == 0 {
            return Err(InterchangeError::InvalidSampleRate { sample_rate_hz });
        }
        if self.numerator == 0 || self.denominator == 0 {
            return Err(InterchangeError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let num = u128::from(frames)
            .checked_mul(u128::from(sample_rate_hz))
            .and_then(|v| v.checked_mul(u128::from(self.denominator)))
            .ok_or_else(|| InterchangeError::ArithmeticOverflow {
                context: String::from("帧转采样乘法溢出"),
            })?;
        let den = u128::from(self.numerator);
        let rounded =
            num.checked_add(den / 2)
                .ok_or_else(|| InterchangeError::ArithmeticOverflow {
                    context: String::from("帧转采样舍入溢出"),
                })?
                / den;
        u64::try_from(rounded).map_err(|_| InterchangeError::ArithmeticOverflow {
            context: String::from("帧转采样结果超出 u64 范围"),
        })
    }

    pub fn samples_to_frames(
        self,
        samples: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, InterchangeError> {
        if sample_rate_hz == 0 {
            return Err(InterchangeError::InvalidSampleRate { sample_rate_hz });
        }
        if self.numerator == 0 || self.denominator == 0 {
            return Err(InterchangeError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let num = u128::from(samples)
            .checked_mul(u128::from(self.numerator))
            .ok_or_else(|| InterchangeError::ArithmeticOverflow {
                context: String::from("采样转帧乘法溢出"),
            })?;
        let den = u128::from(sample_rate_hz)
            .checked_mul(u128::from(self.denominator))
            .ok_or_else(|| InterchangeError::ArithmeticOverflow {
                context: String::from("采样转帧分母溢出"),
            })?;
        let rounded =
            num.checked_add(den / 2)
                .ok_or_else(|| InterchangeError::ArithmeticOverflow {
                    context: String::from("采样转帧舍入溢出"),
                })?
                / den;
        u64::try_from(rounded).map_err(|_| InterchangeError::ArithmeticOverflow {
            context: String::from("采样转帧结果超出 u64 范围"),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaPackagingMode {
    Embedded,
    LinkedExternal,
    FolderConsolidated,
    MixedAdaptive,
}

impl MediaPackagingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Embedded => "内嵌媒体",
            Self::LinkedExternal => "外部链接",
            Self::FolderConsolidated => "目录整合",
            Self::MixedAdaptive => "混合自适应",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMobRef {
    pub source_mob_uid: String,
    pub display_name: String,
    pub external_uri: String,
    pub total_frames: u64,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channels: u16,
    pub embedded_available: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandleTrimPolicy {
    pub target_left_handle_frames: u64,
    pub target_right_handle_frames: u64,
    pub trim_to_used_span: bool,
    pub allow_short_handle_warning: bool,
}

impl HandleTrimPolicy {
    pub fn broadcast_default() -> Self {
        Self {
            target_left_handle_frames: 48,
            target_right_handle_frames: 48,
            trim_to_used_span: true,
            allow_short_handle_warning: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMediaLink {
    pub clip_uid: String,
    pub source_mob_uid: String,
    pub packaging_mode: MediaPackagingMode,
    pub resolved_source_in_frames: u64,
    pub resolved_used_frames: u64,
    pub left_handle_frames: u64,
    pub right_handle_frames: u64,
    pub left_shortfall_frames: u64,
    pub right_shortfall_frames: u64,
    pub export_start_frame: u64,
    pub export_end_frame: u64,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainInterpolation {
    StepHold,
    Linear,
    SmoothLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipGainEnvelopePoint {
    pub frame_offset: u64,
    pub milli_db: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipGainSpec {
    Unity,
    Static {
        milli_db: i32,
    },
    Envelope {
        points: Vec<ClipGainEnvelopePoint>,
        interpolation: GainInterpolation,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeFlattenStrategy {
    PeakPreserve,
    TimeWeightedMeanDb,
    EnergyRmsDb,
    DropToUnity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedClipGain {
    pub clip_uid: String,
    pub effective_spec: ClipGainSpec,
    pub equivalent_static_milli_db: i32,
    pub clamped_point_count: usize,
    pub flattened_from_envelope: bool,
    pub preserved_original_points: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveKind {
    Linear,
    Logarithmic,
    Exponential,
    EqualPower,
    SCurve,
    FastStart,
    SlowStart,
    ConstantGain,
}

impl FadeCurveKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic => "对数",
            Self::Exponential => "指数",
            Self::EqualPower => "等功率",
            Self::SCurve => "S型曲线",
            Self::FastStart => "快起",
            Self::SlowStart => "慢起",
            Self::ConstantGain => "恒定增益",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeEdgeSpec {
    pub length_frames: u64,
    pub curve: FadeCurveKind,
    pub tension_milli: i32,
}

impl FadeEdgeSpec {
    pub fn none() -> Self {
        Self {
            length_frames: 0,
            curve: FadeCurveKind::Linear,
            tension_milli: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadePairSpec {
    pub fade_in: FadeEdgeSpec,
    pub fade_out: FadeEdgeSpec,
    pub crossfade_with_previous: bool,
}

impl FadePairSpec {
    pub fn none() -> Self {
        Self {
            fade_in: FadeEdgeSpec::none(),
            fade_out: FadeEdgeSpec::none(),
            crossfade_with_previous: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFadeEdge {
    pub length_frames: u64,
    pub source_curve: FadeCurveKind,
    pub mapped_curve: FadeCurveKind,
    pub degraded: bool,
    pub max_deviation_linear: f64,
    pub rms_deviation_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedFadePair {
    pub clip_uid: String,
    pub fade_in: ResolvedFadeEdge,
    pub fade_out: ResolvedFadeEdge,
    pub crossfade_with_previous: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClipMapping {
    pub clip_uid: String,
    pub clip_name: String,
    pub source_mob_uid: String,
    pub timeline_start_frame: u64,
    pub timeline_length_frames: u64,
    pub source_in_frame: u64,
    pub playback_rate_ppm: u64,
    pub gain: ClipGainSpec,
    pub fades: FadePairSpec,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackInterchangeSpec {
    pub track_id: String,
    pub track_name: String,
    pub layout: ChannelLayout,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    pub clips: Vec<TimelineClipMapping>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectInterchangeManifest {
    pub project_name: String,
    pub timecode_rate: TimecodeRate,
    pub session_sample_rate_hz: u32,
    pub start_timecode_frame: u64,
    pub source_mobs: BTreeMap<String, SourceMobRef>,
    pub tracks: Vec<TrackInterchangeSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InterchangeExportOptions {
    pub target_format: InterchangeContainerFormat,
    pub preferred_packaging: MediaPackagingMode,
    pub handle_policy: HandleTrimPolicy,
    pub flatten_strategy: EnvelopeFlattenStrategy,
    pub min_gain_milli_db: i32,
    pub max_gain_milli_db: i32,
    pub max_diagnostic_entries: usize,
    pub allow_fallback_to_external: bool,
}

impl InterchangeExportOptions {
    pub fn aaf12_default() -> Self {
        Self {
            target_format: InterchangeContainerFormat::Aaf12,
            preferred_packaging: MediaPackagingMode::Embedded,
            handle_policy: HandleTrimPolicy::broadcast_default(),
            flatten_strategy: EnvelopeFlattenStrategy::EnergyRmsDb,
            min_gain_milli_db: DEFAULT_MIN_GAIN_MILLI_DB,
            max_gain_milli_db: DEFAULT_MAX_GAIN_MILLI_DB,
            max_diagnostic_entries: 1024,
            allow_fallback_to_external: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Degraded,
    Error,
}

impl DiagnosticSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Degraded => "降级",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCategory {
    Timeline,
    MediaHandle,
    Packaging,
    ClipGain,
    FadeCurve,
    Validation,
}

impl DiagnosticCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Timeline => "时间线",
            Self::MediaHandle => "媒体句柄",
            Self::Packaging => "封装模式",
            Self::ClipGain => "片段增益",
            Self::FadeCurve => "淡入淡出",
            Self::Validation => "校验",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub sequence: u64,
    pub severity: DiagnosticSeverity,
    pub category: DiagnosticCategory,
    pub track_id: String,
    pub clip_uid: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterchangeDiagnosticLog {
    max_entries: usize,
    next_sequence: u64,
    dropped_count: u64,
    entries: Vec<DiagnosticEntry>,
}

impl InterchangeDiagnosticLog {
    pub fn new(max_entries: usize) -> Result<Self, InterchangeError> {
        if max_entries == 0 {
            return Err(InterchangeError::InvalidDiagnosticLimit { max_entries });
        }
        Ok(Self {
            max_entries,
            next_sequence: 1,
            dropped_count: 0,
            entries: Vec::new(),
        })
    }

    pub fn push(
        &mut self,
        severity: DiagnosticSeverity,
        category: DiagnosticCategory,
        track_id: &str,
        clip_uid: &str,
        detail_zh: String,
    ) {
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        if self.entries.len() >= self.max_entries {
            self.dropped_count = self.dropped_count.saturating_add(1);
            return;
        }
        self.entries.push(DiagnosticEntry {
            sequence: seq,
            severity,
            category,
            track_id: track_id.to_owned(),
            clip_uid: clip_uid.to_owned(),
            detail_zh,
        });
    }

    pub fn entries(&self) -> &[DiagnosticEntry] {
        &self.entries
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_count
    }

    pub fn count_by_severity(&self, severity: DiagnosticSeverity) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.severity == severity)
            .count()
    }

    pub fn count_by_category(&self, category: DiagnosticCategory) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.category == category)
            .count()
    }

    pub fn summary_counts(&self) -> BTreeMap<DiagnosticSeverity, usize> {
        let mut map = BTreeMap::new();
        for entry in &self.entries {
            let count = map.entry(entry.severity).or_insert(0usize);
            *count += 1;
        }
        map
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedClipPlan {
    pub track_id: String,
    pub clip_uid: String,
    pub timeline_start_frame: u64,
    pub timeline_length_frames: u64,
    pub timeline_start_sample: u64,
    pub timeline_length_samples: u64,
    pub media_link: ResolvedMediaLink,
    pub gain: ResolvedClipGain,
    pub fades: ResolvedFadePair,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterchangePlanResult {
    pub project_name: String,
    pub target_format: InterchangeContainerFormat,
    pub resolved_global_packaging: MediaPackagingMode,
    pub total_estimated_embedded_bytes: u64,
    pub resolved_track_count: usize,
    pub resolved_clip_count: usize,
    pub degraded_fade_count: usize,
    pub flattened_gain_count: usize,
    pub handle_shortfall_count: usize,
    pub clips: Vec<ResolvedClipPlan>,
    pub diagnostics: InterchangeDiagnosticLog,
    pub fingerprint: String,
}

pub fn milli_db_to_linear(milli_db: i32) -> f64 {
    if milli_db <= MUTE_FLOOR_MILLI_DB {
        return 0.0;
    }
    let db = f64::from(milli_db) / 1000.0;
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_milli_db(linear: f64) -> Result<i32, InterchangeError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(InterchangeError::InvalidGainValue {
            clip_uid: String::from("全局转换"),
            reason: format!("线性增益必须为非负有限数：{}", linear),
        });
    }
    if linear <= 1.0e-7_f64 {
        return Ok(MUTE_FLOOR_MILLI_DB);
    }
    let db = 20.0 * linear.log10();
    let milli = (db * 1000.0).round();
    let clamped = milli.clamp(f64::from(MUTE_FLOOR_MILLI_DB), f64::from(i32::MAX));
    Ok(clamped as i32)
}

pub fn evaluate_fade_gain(curve: FadeCurveKind, progress: f64) -> f64 {
    let t = progress.clamp(0.0, 1.0);
    match curve {
        FadeCurveKind::ConstantGain => 1.0,
        FadeCurveKind::Linear => t,
        FadeCurveKind::EqualPower => (t * core::f64::consts::FRAC_PI_2).sin(),
        FadeCurveKind::Logarithmic => {
            let scaled = (1.0 + 9.0 * t).log10();
            scaled.clamp(0.0, 1.0)
        }
        FadeCurveKind::Exponential => (t * t).clamp(0.0, 1.0),
        FadeCurveKind::SCurve => (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0),
        FadeCurveKind::FastStart => t.sqrt().clamp(0.0, 1.0),
        FadeCurveKind::SlowStart => (t * t * t).clamp(0.0, 1.0),
    }
}

pub fn select_mapped_fade_curve(
    target_format: InterchangeContainerFormat,
    source_curve: FadeCurveKind,
) -> FadeCurveKind {
    if target_format.supports_fade_curve(source_curve) {
        return source_curve;
    }
    match target_format {
        InterchangeContainerFormat::Omf1 => match source_curve {
            FadeCurveKind::ConstantGain => FadeCurveKind::ConstantGain,
            _ => FadeCurveKind::Linear,
        },
        InterchangeContainerFormat::Omf2 => match source_curve {
            FadeCurveKind::ConstantGain => FadeCurveKind::ConstantGain,
            FadeCurveKind::Logarithmic | FadeCurveKind::FastStart | FadeCurveKind::EqualPower => {
                FadeCurveKind::EqualPower
            }
            FadeCurveKind::Exponential
            | FadeCurveKind::SCurve
            | FadeCurveKind::SlowStart
            | FadeCurveKind::Linear => FadeCurveKind::Linear,
        },
        InterchangeContainerFormat::Aaf11 => match source_curve {
            FadeCurveKind::ConstantGain => FadeCurveKind::ConstantGain,
            FadeCurveKind::FastStart => FadeCurveKind::Logarithmic,
            FadeCurveKind::EqualPower => FadeCurveKind::EqualPower,
            FadeCurveKind::Exponential | FadeCurveKind::SlowStart | FadeCurveKind::SCurve => {
                FadeCurveKind::Linear
            }
            FadeCurveKind::Linear => FadeCurveKind::Linear,
            FadeCurveKind::Logarithmic => FadeCurveKind::Logarithmic,
        },
        InterchangeContainerFormat::Aaf12 => source_curve,
    }
}

pub fn compute_curve_deviation(source: FadeCurveKind, mapped: FadeCurveKind) -> (f64, f64) {
    if source == mapped {
        return (0.0, 0.0);
    }
    let mut max_dev = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    let denom = FADE_DEVIATION_SAMPLES as f64;
    for i in 0..=FADE_DEVIATION_SAMPLES {
        let t = (i as f64) / denom;
        let diff = (evaluate_fade_gain(source, t) - evaluate_fade_gain(mapped, t)).abs();
        if diff > max_dev {
            max_dev = diff;
        }
        sum_sq += diff * diff;
    }
    let rms_dev = (sum_sq / (denom + 1.0)).sqrt();
    (max_dev, rms_dev)
}

pub fn map_fade_edge(
    target_format: InterchangeContainerFormat,
    track_id: &str,
    clip_uid: &str,
    edge_name_zh: &str,
    edge: FadeEdgeSpec,
    diagnostics: &mut InterchangeDiagnosticLog,
) -> ResolvedFadeEdge {
    if edge.length_frames == 0 {
        return ResolvedFadeEdge {
            length_frames: 0,
            source_curve: edge.curve,
            mapped_curve: edge.curve,
            degraded: false,
            max_deviation_linear: 0.0,
            rms_deviation_linear: 0.0,
        };
    }
    let mapped_curve = select_mapped_fade_curve(target_format, edge.curve);
    let degraded = mapped_curve != edge.curve;
    let (max_deviation_linear, rms_deviation_linear) =
        compute_curve_deviation(edge.curve, mapped_curve);
    if degraded {
        diagnostics.push(
            DiagnosticSeverity::Degraded,
            DiagnosticCategory::FadeCurve,
            track_id,
            clip_uid,
            format!(
                "目标格式 {} 不支持{}曲线「{}」，已降级为「{}」（最大偏差 {:.4}，RMS 偏差 {:.4}）",
                target_format.label(),
                edge_name_zh,
                edge.curve.label(),
                mapped_curve.label(),
                max_deviation_linear,
                rms_deviation_linear
            ),
        );
    }
    ResolvedFadeEdge {
        length_frames: edge.length_frames,
        source_curve: edge.curve,
        mapped_curve,
        degraded,
        max_deviation_linear,
        rms_deviation_linear,
    }
}

pub fn compute_required_source_frames(
    clip_uid: &str,
    timeline_length_frames: u64,
    playback_rate_ppm: u64,
) -> Result<u64, InterchangeError> {
    if timeline_length_frames == 0 {
        return Err(InterchangeError::InvalidClipLength {
            clip_uid: clip_uid.to_owned(),
        });
    }
    if !(MIN_RATE_PPM..=MAX_RATE_PPM).contains(&playback_rate_ppm) {
        return Err(InterchangeError::InvalidPlaybackRate {
            clip_uid: clip_uid.to_owned(),
            rate_ppm: playback_rate_ppm,
        });
    }
    let num = u128::from(timeline_length_frames)
        .checked_mul(u128::from(playback_rate_ppm))
        .ok_or_else(|| InterchangeError::ArithmeticOverflow {
            context: format!("片段 {} 源帧数计算溢出", clip_uid),
        })?;
    let den = u128::from(RATE_PPM_UNITY);
    let rounded = num
        .checked_add(den - 1)
        .ok_or_else(|| InterchangeError::ArithmeticOverflow {
            context: format!("片段 {} 源帧数向上取整溢出", clip_uid),
        })?
        / den;
    let frames = u64::try_from(rounded).map_err(|_| InterchangeError::ArithmeticOverflow {
        context: format!("片段 {} 源帧数超出 u64", clip_uid),
    })?;
    Ok(frames.max(1))
}

pub fn resolve_media_handles_and_mode(
    track_id: &str,
    clip: &TimelineClipMapping,
    mob: &SourceMobRef,
    timecode_rate: TimecodeRate,
    options: &InterchangeExportOptions,
    diagnostics: &mut InterchangeDiagnosticLog,
) -> Result<ResolvedMediaLink, InterchangeError> {
    if mob.sample_rate_hz == 0 {
        return Err(InterchangeError::InvalidSampleRate {
            sample_rate_hz: mob.sample_rate_hz,
        });
    }
    if mob.bit_depth == 0 || !mob.bit_depth.is_multiple_of(8) {
        return Err(InterchangeError::InvalidBitDepth {
            bit_depth: mob.bit_depth,
        });
    }
    if mob.channels == 0 {
        return Err(InterchangeError::InvalidChannelCount {
            channels: mob.channels,
        });
    }
    let used_frames = compute_required_source_frames(
        &clip.clip_uid,
        clip.timeline_length_frames,
        clip.playback_rate_ppm,
    )?;
    if clip
        .source_in_frame
        .checked_add(used_frames)
        .is_none_or(|end| end > mob.total_frames)
    {
        return Err(InterchangeError::SourceRangeOverflow {
            clip_uid: clip.clip_uid.clone(),
            source_in_frames: clip.source_in_frame,
            required_frames: used_frames,
            source_total_frames: mob.total_frames,
        });
    }

    let avail_left = clip.source_in_frame;
    let avail_right = mob
        .total_frames
        .saturating_sub(clip.source_in_frame.saturating_add(used_frames));

    let left_handle = avail_left.min(options.handle_policy.target_left_handle_frames);
    let right_handle = avail_right.min(options.handle_policy.target_right_handle_frames);
    let left_shortfall = options
        .handle_policy
        .target_left_handle_frames
        .saturating_sub(left_handle);
    let right_shortfall = options
        .handle_policy
        .target_right_handle_frames
        .saturating_sub(right_handle);

    if (left_shortfall > 0 || right_shortfall > 0)
        && options.handle_policy.allow_short_handle_warning
    {
        diagnostics.push(
            DiagnosticSeverity::Warning,
            DiagnosticCategory::MediaHandle,
            track_id,
            &clip.clip_uid,
            format!(
                "源媒体 {} 句柄不足：左缺 {} 帧，右缺 {} 帧，已按边界自动裁切",
                mob.source_mob_uid, left_shortfall, right_shortfall
            ),
        );
    }

    let (export_start_frame, export_end_frame) = if options.handle_policy.trim_to_used_span {
        let start = clip.source_in_frame.saturating_sub(left_handle);
        let end = clip
            .source_in_frame
            .saturating_add(used_frames)
            .saturating_add(right_handle)
            .min(mob.total_frames);
        (start, end)
    } else {
        (0, mob.total_frames)
    };

    let export_frames = export_end_frame.saturating_sub(export_start_frame);
    let export_samples = timecode_rate.frames_to_samples(export_frames, mob.sample_rate_hz)?;
    let bytes_per_sample = u64::from(mob.bit_depth / 8);
    let estimated_bytes = export_samples
        .checked_mul(u64::from(mob.channels))
        .and_then(|v| v.checked_mul(bytes_per_sample))
        .ok_or_else(|| InterchangeError::ArithmeticOverflow {
            context: format!("片段 {} 体积估算溢出", clip.clip_uid),
        })?;

    let mut packaging_mode = options.preferred_packaging;
    if matches!(
        packaging_mode,
        MediaPackagingMode::Embedded | MediaPackagingMode::MixedAdaptive
    ) {
        if !mob.embedded_available {
            packaging_mode = MediaPackagingMode::LinkedExternal;
            diagnostics.push(
                DiagnosticSeverity::Degraded,
                DiagnosticCategory::Packaging,
                track_id,
                &clip.clip_uid,
                format!(
                    "源媒体 {} 不支持内嵌封装，已切换为外部链接模式",
                    mob.source_mob_uid
                ),
            );
        } else if estimated_bytes > options.target_format.embedded_size_limit_bytes()
            && options.allow_fallback_to_external
        {
            packaging_mode = MediaPackagingMode::FolderConsolidated;
            diagnostics.push(
                DiagnosticSeverity::Degraded,
                DiagnosticCategory::Packaging,
                track_id,
                &clip.clip_uid,
                format!(
                    "片段估算体积 {} 字节超过 {} 内嵌上限，已切换为目录整合模式",
                    estimated_bytes,
                    options.target_format.label()
                ),
            );
        } else if matches!(packaging_mode, MediaPackagingMode::MixedAdaptive) {
            packaging_mode = MediaPackagingMode::Embedded;
        }
    }

    Ok(ResolvedMediaLink {
        clip_uid: clip.clip_uid.clone(),
        source_mob_uid: mob.source_mob_uid.clone(),
        packaging_mode,
        resolved_source_in_frames: clip.source_in_frame,
        resolved_used_frames: used_frames,
        left_handle_frames: left_handle,
        right_handle_frames: right_handle,
        left_shortfall_frames: left_shortfall,
        right_shortfall_frames: right_shortfall,
        export_start_frame,
        export_end_frame,
        estimated_bytes,
    })
}

fn compute_flattened_milli_db(
    points: &[ClipGainEnvelopePoint],
    clip_length_frames: u64,
    strategy: EnvelopeFlattenStrategy,
) -> i32 {
    if points.is_empty() {
        return 0;
    }
    if points.len() == 1 || matches!(strategy, EnvelopeFlattenStrategy::DropToUnity) {
        return match strategy {
            EnvelopeFlattenStrategy::DropToUnity => 0,
            _ => points[0].milli_db,
        };
    }
    match strategy {
        EnvelopeFlattenStrategy::PeakPreserve => {
            let mut best = points[0].milli_db;
            for p in &points[1..] {
                if p.milli_db > best {
                    best = p.milli_db;
                }
            }
            best
        }
        EnvelopeFlattenStrategy::TimeWeightedMeanDb => {
            let mut weighted_sum = 0.0_f64;
            let mut total_span = 0.0_f64;
            for pair in points.windows(2) {
                let dt = pair[1].frame_offset.saturating_sub(pair[0].frame_offset) as f64;
                let avg_db = (f64::from(pair[0].milli_db) + f64::from(pair[1].milli_db)) * 0.5;
                weighted_sum += avg_db * dt;
                total_span += dt;
            }
            if let Some(last) = points.last() {
                let tail = clip_length_frames.saturating_sub(last.frame_offset) as f64;
                if tail > 0.0 {
                    weighted_sum += f64::from(last.milli_db) * tail;
                    total_span += tail;
                }
            }
            if total_span <= 0.0 {
                points[0].milli_db
            } else {
                (weighted_sum / total_span).round() as i32
            }
        }
        EnvelopeFlattenStrategy::EnergyRmsDb => {
            let mut energy_sum = 0.0_f64;
            let mut total_span = 0.0_f64;
            for pair in points.windows(2) {
                let dt = pair[1].frame_offset.saturating_sub(pair[0].frame_offset) as f64;
                let a = milli_db_to_linear(pair[0].milli_db);
                let b = milli_db_to_linear(pair[1].milli_db);
                let seg_energy = (a * a + a * b + b * b) / 3.0;
                energy_sum += seg_energy * dt;
                total_span += dt;
            }
            if let Some(last) = points.last() {
                let tail = clip_length_frames.saturating_sub(last.frame_offset) as f64;
                if tail > 0.0 {
                    let g = milli_db_to_linear(last.milli_db);
                    energy_sum += g * g * tail;
                    total_span += tail;
                }
            }
            if total_span <= 0.0 {
                points[0].milli_db
            } else {
                let rms = (energy_sum / total_span).sqrt();
                match linear_to_milli_db(rms) {
                    Ok(v) => v,
                    Err(_) => MUTE_FLOOR_MILLI_DB,
                }
            }
        }
        EnvelopeFlattenStrategy::DropToUnity => 0,
    }
}

pub fn convert_clip_gain(
    track_id: &str,
    clip: &TimelineClipMapping,
    options: &InterchangeExportOptions,
    diagnostics: &mut InterchangeDiagnosticLog,
) -> Result<ResolvedClipGain, InterchangeError> {
    let min_db = options.min_gain_milli_db;
    let max_db = options.max_gain_milli_db;
    match &clip.gain {
        ClipGainSpec::Unity => Ok(ResolvedClipGain {
            clip_uid: clip.clip_uid.clone(),
            effective_spec: ClipGainSpec::Unity,
            equivalent_static_milli_db: 0,
            clamped_point_count: 0,
            flattened_from_envelope: false,
            preserved_original_points: 0,
        }),
        ClipGainSpec::Static { milli_db } => {
            let clamped = (*milli_db).clamp(min_db, max_db);
            let clamped_count = usize::from(clamped != *milli_db);
            if clamped_count > 0 {
                diagnostics.push(
                    DiagnosticSeverity::Warning,
                    DiagnosticCategory::ClipGain,
                    track_id,
                    &clip.clip_uid,
                    format!(
                        "静态增益 {} mB 超出目标范围，已钳位为 {} mB",
                        milli_db, clamped
                    ),
                );
            }
            if !options.target_format.supports_static_clip_gain() && clamped != 0 {
                diagnostics.push(
                    DiagnosticSeverity::Degraded,
                    DiagnosticCategory::ClipGain,
                    track_id,
                    &clip.clip_uid,
                    format!(
                        "目标格式 {} 不支持原生片段静态增益，已记录 {} mB 以便侧车补偿",
                        options.target_format.label(),
                        clamped
                    ),
                );
                return Ok(ResolvedClipGain {
                    clip_uid: clip.clip_uid.clone(),
                    effective_spec: ClipGainSpec::Unity,
                    equivalent_static_milli_db: clamped,
                    clamped_point_count: clamped_count,
                    flattened_from_envelope: false,
                    preserved_original_points: 1,
                });
            }
            Ok(ResolvedClipGain {
                clip_uid: clip.clip_uid.clone(),
                effective_spec: ClipGainSpec::Static { milli_db: clamped },
                equivalent_static_milli_db: clamped,
                clamped_point_count: clamped_count,
                flattened_from_envelope: false,
                preserved_original_points: 1,
            })
        }
        ClipGainSpec::Envelope {
            points,
            interpolation,
        } => {
            if points.is_empty() {
                return Err(InterchangeError::InvalidGainValue {
                    clip_uid: clip.clip_uid.clone(),
                    reason: String::from("增益包络控制点列表不能为空"),
                });
            }
            let mut clamped_points = Vec::with_capacity(points.len());
            let mut clamped_count = 0usize;
            let mut prev_offset: Option<u64> = None;
            for point in points {
                if point.frame_offset > clip.timeline_length_frames {
                    return Err(InterchangeError::EnvelopeOutOfRange {
                        clip_uid: clip.clip_uid.clone(),
                        frame_offset: point.frame_offset,
                        clip_length_frames: clip.timeline_length_frames,
                    });
                }
                if let Some(prev) = prev_offset
                    && point.frame_offset <= prev
                {
                    return Err(InterchangeError::InvalidEnvelopeOrder {
                        clip_uid: clip.clip_uid.clone(),
                        frame_offset: point.frame_offset,
                    });
                }
                prev_offset = Some(point.frame_offset);
                let clamped = point.milli_db.clamp(min_db, max_db);
                if clamped != point.milli_db {
                    clamped_count += 1;
                }
                clamped_points.push(ClipGainEnvelopePoint {
                    frame_offset: point.frame_offset,
                    milli_db: clamped,
                });
            }
            if clamped_count > 0 {
                diagnostics.push(
                    DiagnosticSeverity::Warning,
                    DiagnosticCategory::ClipGain,
                    track_id,
                    &clip.clip_uid,
                    format!("增益包络中有 {} 个控制点被钳位至允许范围", clamped_count),
                );
            }
            let equiv_db = compute_flattened_milli_db(
                &clamped_points,
                clip.timeline_length_frames,
                options.flatten_strategy,
            );
            if options.target_format.supports_clip_gain_envelope() {
                Ok(ResolvedClipGain {
                    clip_uid: clip.clip_uid.clone(),
                    effective_spec: ClipGainSpec::Envelope {
                        points: clamped_points,
                        interpolation: *interpolation,
                    },
                    equivalent_static_milli_db: equiv_db,
                    clamped_point_count: clamped_count,
                    flattened_from_envelope: false,
                    preserved_original_points: points.len(),
                })
            } else {
                diagnostics.push(
                    DiagnosticSeverity::Degraded,
                    DiagnosticCategory::ClipGain,
                    track_id,
                    &clip.clip_uid,
                    format!(
                        "目标格式 {} 不支持片段增益包络，已将 {} 个控制点压平为静态等效值 {} mB",
                        options.target_format.label(),
                        points.len(),
                        equiv_db
                    ),
                );
                let effective_spec = if options.target_format.supports_static_clip_gain() {
                    ClipGainSpec::Static { milli_db: equiv_db }
                } else {
                    ClipGainSpec::Unity
                };
                Ok(ResolvedClipGain {
                    clip_uid: clip.clip_uid.clone(),
                    effective_spec,
                    equivalent_static_milli_db: equiv_db,
                    clamped_point_count: clamped_count,
                    flattened_from_envelope: true,
                    preserved_original_points: points.len(),
                })
            }
        }
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_fingerprint(
    project_name: &str,
    target_format: InterchangeContainerFormat,
    global_packaging: MediaPackagingMode,
    clips: &[ResolvedClipPlan],
    diagnostic_count: usize,
) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, project_name.as_bytes());
    fnv1a_update(&mut hash, target_format.label().as_bytes());
    fnv1a_update(&mut hash, global_packaging.label().as_bytes());
    fnv1a_update(&mut hash, &(clips.len() as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(diagnostic_count as u64).to_le_bytes());
    for clip in clips {
        fnv1a_update(&mut hash, clip.track_id.as_bytes());
        fnv1a_update(&mut hash, clip.clip_uid.as_bytes());
        fnv1a_update(&mut hash, &clip.timeline_start_frame.to_le_bytes());
        fnv1a_update(&mut hash, &clip.timeline_length_frames.to_le_bytes());
        fnv1a_update(&mut hash, &clip.media_link.left_handle_frames.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &clip.media_link.right_handle_frames.to_le_bytes(),
        );
        fnv1a_update(
            &mut hash,
            &clip.gain.equivalent_static_milli_db.to_le_bytes(),
        );
        fnv1a_update(
            &mut hash,
            &(clip.fades.fade_in.mapped_curve as u8).to_le_bytes(),
        );
        fnv1a_update(
            &mut hash,
            &(clip.fades.fade_out.mapped_curve as u8).to_le_bytes(),
        );
    }
    format!("omf-aaf-cgf-v1:{:016x}", hash)
}

pub fn compile_interchange_plan(
    manifest: &ProjectInterchangeManifest,
    options: &InterchangeExportOptions,
) -> Result<InterchangePlanResult, InterchangeError> {
    if manifest.project_name.trim().is_empty() {
        return Err(InterchangeError::EmptyIdentifier {
            field: String::from("工程名称"),
        });
    }
    if manifest.session_sample_rate_hz == 0 {
        return Err(InterchangeError::InvalidSampleRate {
            sample_rate_hz: manifest.session_sample_rate_hz,
        });
    }
    if options.min_gain_milli_db > options.max_gain_milli_db {
        return Err(InterchangeError::InvalidGainBounds {
            min_milli_db: options.min_gain_milli_db,
            max_milli_db: options.max_gain_milli_db,
        });
    }
    if manifest.timecode_rate.numerator == 0 || manifest.timecode_rate.denominator == 0 {
        return Err(InterchangeError::InvalidFrameRate {
            numerator: manifest.timecode_rate.numerator,
            denominator: manifest.timecode_rate.denominator,
        });
    }

    let mut diagnostics = InterchangeDiagnosticLog::new(options.max_diagnostic_entries)?;
    let mut seen_tracks = BTreeSet::new();
    let mut seen_clips = BTreeSet::new();
    let mut resolved_clips = Vec::new();
    let mut total_embedded_bytes = 0u64;
    let mut degraded_fade_count = 0usize;
    let mut flattened_gain_count = 0usize;
    let mut handle_shortfall_count = 0usize;
    let mut packaging_modes = BTreeSet::new();

    for (mob_key, mob) in &manifest.source_mobs {
        if mob_key.trim().is_empty() || mob.source_mob_uid.trim().is_empty() {
            return Err(InterchangeError::EmptyIdentifier {
                field: String::from("源媒体对象标识"),
            });
        }
        if mob_key != &mob.source_mob_uid {
            return Err(InterchangeError::DuplicateSourceMob {
                source_mob_uid: mob.source_mob_uid.clone(),
            });
        }
    }

    for track in &manifest.tracks {
        if track.track_id.trim().is_empty() {
            return Err(InterchangeError::EmptyIdentifier {
                field: String::from("轨道标识"),
            });
        }
        if !seen_tracks.insert(track.track_id.clone()) {
            return Err(InterchangeError::DuplicateTrackId {
                track_id: track.track_id.clone(),
            });
        }

        let mut sorted_clips: Vec<&TimelineClipMapping> = track.clips.iter().collect();
        sorted_clips.sort_by_key(|c| (c.timeline_start_frame, c.clip_uid.as_str()));

        let mut prev_end: Option<(u64, &str)> = None;
        for clip in sorted_clips {
            if clip.clip_uid.trim().is_empty() {
                return Err(InterchangeError::EmptyIdentifier {
                    field: String::from("片段标识"),
                });
            }
            if !seen_clips.insert(clip.clip_uid.clone()) {
                return Err(InterchangeError::DuplicateClipUid {
                    clip_uid: clip.clip_uid.clone(),
                });
            }
            if clip.timeline_length_frames == 0 {
                return Err(InterchangeError::InvalidClipLength {
                    clip_uid: clip.clip_uid.clone(),
                });
            }
            if clip
                .fades
                .fade_in
                .length_frames
                .saturating_add(clip.fades.fade_out.length_frames)
                > clip.timeline_length_frames
            {
                return Err(InterchangeError::InvalidFadeLength {
                    clip_uid: clip.clip_uid.clone(),
                    fade_in_frames: clip.fades.fade_in.length_frames,
                    fade_out_frames: clip.fades.fade_out.length_frames,
                    clip_length_frames: clip.timeline_length_frames,
                });
            }
            if let Some((last_end, last_uid)) = prev_end
                && clip.timeline_start_frame < last_end
                && !clip.fades.crossfade_with_previous
            {
                return Err(InterchangeError::TrackClipOverlap {
                    track_id: track.track_id.clone(),
                    first_clip_uid: last_uid.to_owned(),
                    second_clip_uid: clip.clip_uid.clone(),
                });
            }
            let clip_end = clip
                .timeline_start_frame
                .saturating_add(clip.timeline_length_frames);
            prev_end = Some((clip_end, &clip.clip_uid));

            let mob = manifest
                .source_mobs
                .get(&clip.source_mob_uid)
                .ok_or_else(|| InterchangeError::MissingSourceMob {
                    clip_uid: clip.clip_uid.clone(),
                    source_mob_uid: clip.source_mob_uid.clone(),
                })?;

            let media_link = resolve_media_handles_and_mode(
                &track.track_id,
                clip,
                mob,
                manifest.timecode_rate,
                options,
                &mut diagnostics,
            )?;
            if media_link.left_shortfall_frames > 0 || media_link.right_shortfall_frames > 0 {
                handle_shortfall_count += 1;
            }
            if matches!(media_link.packaging_mode, MediaPackagingMode::Embedded) {
                total_embedded_bytes =
                    total_embedded_bytes.saturating_add(media_link.estimated_bytes);
            }
            packaging_modes.insert(media_link.packaging_mode);

            let gain = convert_clip_gain(&track.track_id, clip, options, &mut diagnostics)?;
            if gain.flattened_from_envelope {
                flattened_gain_count += 1;
            }

            let fade_in = map_fade_edge(
                options.target_format,
                &track.track_id,
                &clip.clip_uid,
                "淡入",
                clip.fades.fade_in,
                &mut diagnostics,
            );
            let fade_out = map_fade_edge(
                options.target_format,
                &track.track_id,
                &clip.clip_uid,
                "淡出",
                clip.fades.fade_out,
                &mut diagnostics,
            );
            if fade_in.degraded {
                degraded_fade_count += 1;
            }
            if fade_out.degraded {
                degraded_fade_count += 1;
            }

            let timeline_start_sample = manifest
                .timecode_rate
                .frames_to_samples(clip.timeline_start_frame, manifest.session_sample_rate_hz)?;
            let timeline_length_samples = manifest
                .timecode_rate
                .frames_to_samples(clip.timeline_length_frames, manifest.session_sample_rate_hz)?;

            resolved_clips.push(ResolvedClipPlan {
                track_id: track.track_id.clone(),
                clip_uid: clip.clip_uid.clone(),
                timeline_start_frame: clip.timeline_start_frame,
                timeline_length_frames: clip.timeline_length_frames,
                timeline_start_sample,
                timeline_length_samples,
                media_link,
                gain,
                fades: ResolvedFadePair {
                    clip_uid: clip.clip_uid.clone(),
                    fade_in,
                    fade_out,
                    crossfade_with_previous: clip.fades.crossfade_with_previous,
                },
            });
        }
    }

    let resolved_global_packaging = if packaging_modes.len() == 1 {
        match packaging_modes.iter().next().copied() {
            Some(mode) => mode,
            None => options.preferred_packaging,
        }
    } else if packaging_modes.is_empty() {
        options.preferred_packaging
    } else {
        MediaPackagingMode::MixedAdaptive
    };

    if matches!(resolved_global_packaging, MediaPackagingMode::Embedded)
        && total_embedded_bytes > options.target_format.embedded_size_limit_bytes()
    {
        diagnostics.push(
            DiagnosticSeverity::Warning,
            DiagnosticCategory::Packaging,
            "全局",
            "全局",
            format!(
                "内嵌媒体总估算体积 {} 字节超出 {} 推荐上限 {}",
                total_embedded_bytes,
                options.target_format.label(),
                options.target_format.embedded_size_limit_bytes()
            ),
        );
    }

    let fingerprint = compute_plan_fingerprint(
        &manifest.project_name,
        options.target_format,
        resolved_global_packaging,
        &resolved_clips,
        diagnostics.entries().len(),
    );

    Ok(InterchangePlanResult {
        project_name: manifest.project_name.clone(),
        target_format: options.target_format,
        resolved_global_packaging,
        total_estimated_embedded_bytes: total_embedded_bytes,
        resolved_track_count: manifest.tracks.len(),
        resolved_clip_count: resolved_clips.len(),
        degraded_fade_count,
        flattened_gain_count,
        handle_shortfall_count,
        clips: resolved_clips,
        diagnostics,
        fingerprint,
    })
}

#[cfg(test)]
mod tests;
