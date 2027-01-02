use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MAX_PITCH_CENTS: i32 = 4_800;
const MAX_BASE_PITCH_CENTS: i32 = 2_400;
const MAX_FORMANT_CENTS: i32 = 2_400;
const MAX_VIBRATO_CENTS: u16 = 200;
const MIN_WARP_RATIO_MILLI: u32 = 250;
const MAX_WARP_RATIO_MILLI: u32 = 4_000;
const MIN_WINDOW_SIZE: u32 = 128;
const MAX_WINDOW_SIZE: u32 = 8_192;
const MIN_OVERLAP_PCT: u8 = 25;
const MAX_OVERLAP_PCT: u8 = 90;
const MAX_SMOOTHING_MS: u32 = 250;
const MAX_NODES_PER_CLIP: usize = 4_096;
const MAX_MARKERS_PER_CLIP: usize = 2_048;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchEnvelopeWarpError {
    EmptyId(&'static str),
    InvalidSampleRate(u32),
    InvalidFrameRange {
        start: u64,
        end: u64,
    },
    InvalidDuration(u64),
    InvalidPitchSemitones {
        value_cents: i32,
        limit_cents: i32,
    },
    InvalidFormantShift {
        value_cents: i32,
        limit_cents: i32,
    },
    InvalidVibratoDepth {
        value_cents: u16,
        limit_cents: u16,
    },
    InvalidWarpRatio {
        ratio_milli: u32,
        min_milli: u32,
        max_milli: u32,
    },
    InvalidWindowSize(u32),
    InvalidOverlapRatio {
        pct: u8,
    },
    InvalidSmoothingMs {
        ms: u32,
    },
    DuplicateNodeId(String),
    DuplicateMarkerId(String),
    NodeOutOfRange {
        node_id: String,
        frame: u64,
        total_frames: u64,
    },
    MarkerOutOfRange {
        marker_id: String,
        source_frame: u64,
        total_frames: u64,
    },
    NonMonotonicWarpMarker {
        marker_id: String,
    },
    InsufficientWarpMarkers,
    DuplicateClipId(String),
    ClipNotFound(String),
    CapacityExceeded {
        kind: &'static str,
        max: usize,
    },
    InvalidBudget {
        max_cpu_pct: u8,
    },
    NonFiniteValue(&'static str),
    InvalidPercent {
        label: &'static str,
        pct: u8,
    },
    InvalidStepFrames(u64),
}

impl fmt::Display for PitchEnvelopeWarpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId(kind) => write!(f, "{}标识不能为空", kind),
            Self::InvalidSampleRate(rate) => write!(
                f,
                "采样率无效：{}，有效范围为 {}..={}",
                rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE
            ),
            Self::InvalidFrameRange { start, end } => {
                write!(f, "帧区间无效：起始 {} 大于或等于结束 {}", start, end)
            }
            Self::InvalidDuration(frames) => {
                write!(f, "音频片段时长无效：帧数 {} 必须大于 0", frames)
            }
            Self::InvalidPitchSemitones {
                value_cents,
                limit_cents,
            } => write!(
                f,
                "音高偏移超出范围：{} 音分，允许范围 -{}..={}",
                value_cents, limit_cents, limit_cents
            ),
            Self::InvalidFormantShift {
                value_cents,
                limit_cents,
            } => write!(
                f,
                "共振峰偏移超出范围：{} 音分，允许范围 -{}..={}",
                value_cents, limit_cents, limit_cents
            ),
            Self::InvalidVibratoDepth {
                value_cents,
                limit_cents,
            } => write!(
                f,
                "颤音深度超出范围：{} 音分，上限为 {}",
                value_cents, limit_cents
            ),
            Self::InvalidWarpRatio {
                ratio_milli,
                min_milli,
                max_milli,
            } => write!(
                f,
                "拉伸倍率超出范围：{}‰，允许范围 {}‰..={}‰",
                ratio_milli, min_milli, max_milli
            ),
            Self::InvalidWindowSize(size) => write!(
                f,
                "分析窗口大小无效：{}，须为 {}..={} 之间的二次幂",
                size, MIN_WINDOW_SIZE, MAX_WINDOW_SIZE
            ),
            Self::InvalidOverlapRatio { pct } => write!(
                f,
                "重叠比例无效：{}%，允许范围 {}%..={}%",
                pct, MIN_OVERLAP_PCT, MAX_OVERLAP_PCT
            ),
            Self::InvalidSmoothingMs { ms } => write!(
                f,
                "包络平滑时间无效：{} 毫秒，上限为 {} 毫秒",
                ms, MAX_SMOOTHING_MS
            ),
            Self::DuplicateNodeId(id) => write!(f, "音高包络节点标识重复：{}", id),
            Self::DuplicateMarkerId(id) => write!(f, "时间拉伸标记标识重复：{}", id),
            Self::NodeOutOfRange {
                node_id,
                frame,
                total_frames,
            } => write!(
                f,
                "音高包络节点 {} 的位置 {} 超出总帧数 {}",
                node_id, frame, total_frames
            ),
            Self::MarkerOutOfRange {
                marker_id,
                source_frame,
                total_frames,
            } => write!(
                f,
                "时间拉伸标记 {} 的源帧 {} 超出总帧数 {}",
                marker_id, source_frame, total_frames
            ),
            Self::NonMonotonicWarpMarker { marker_id } => {
                write!(f, "时间拉伸标记 {} 破坏了单调映射顺序", marker_id)
            }
            Self::InsufficientWarpMarkers => {
                write!(f, "时间拉伸标记数量不足，至少需要 2 个锚点")
            }
            Self::DuplicateClipId(id) => write!(f, "音频片段规范标识重复：{}", id),
            Self::ClipNotFound(id) => write!(f, "未找到音频片段规范：{}", id),
            Self::CapacityExceeded { kind, max } => {
                write!(f, "{}数量超出上限：最多允许 {} 个", kind, max)
            }
            Self::InvalidBudget { max_cpu_pct } => {
                write!(
                    f,
                    "处理器占用预算无效：{}%，有效范围为 1..=100",
                    max_cpu_pct
                )
            }
            Self::NonFiniteValue(label) => {
                write!(f, "数值参数无效：{} 必须为有限实数", label)
            }
            Self::InvalidPercent { label, pct } => {
                write!(f, "百分比参数 {} 无效：{}%，有效范围为 0..=100", label, pct)
            }
            Self::InvalidStepFrames(step) => {
                write!(f, "采样步长无效：{} 帧，必须大于 0", step)
            }
        }
    }
}

impl Error for PitchEnvelopeWarpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeCurveKind {
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
    StepHold,
}

impl EnvelopeCurveKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EaseIn => 1,
            Self::EaseOut => 2,
            Self::SCurve => 3,
            Self::StepHold => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpAlgorithm {
    PhaseVocoder,
    PsolaVocal,
    ElastiquePro,
    TransientPreserve,
    TapeVarispeed,
}

impl WarpAlgorithm {
    pub fn as_code(self) -> u8 {
        match self {
            Self::PhaseVocoder => 0,
            Self::PsolaVocal => 1,
            Self::ElastiquePro => 2,
            Self::TransientPreserve => 3,
            Self::TapeVarispeed => 4,
        }
    }

    pub fn supports_formant_lock(self) -> bool {
        !matches!(self, Self::TapeVarispeed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormantMode {
    Bypass,
    AutoPreserve,
    LockedShift,
    SpectralEnvelope,
}

impl FormantMode {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::AutoPreserve => 1,
            Self::LockedShift => 2,
            Self::SpectralEnvelope => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchQuantizeScale {
    Chromatic,
    Major,
    Minor,
    Pentatonic,
    CustomMask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipQualityTier {
    Draft,
    Balanced,
    Studio,
    Mastering,
}

impl ClipQualityTier {
    pub fn latency_multiplier(self) -> u32 {
        match self {
            Self::Draft => 1,
            Self::Balanced => 2,
            Self::Studio => 3,
            Self::Mastering => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchEnvelopeNode {
    pub id: String,
    pub frame: u64,
    pub offset_cents: i32,
    pub formant_offset_cents: i32,
    pub curve_to_next: EnvelopeCurveKind,
    pub vibrato_depth_cents: u16,
}

impl PitchEnvelopeNode {
    pub fn validate(&self, total_frames: u64) -> Result<(), PitchEnvelopeWarpError> {
        if self.id.trim().is_empty() {
            return Err(PitchEnvelopeWarpError::EmptyId("音高包络节点"));
        }
        if self.frame > total_frames {
            return Err(PitchEnvelopeWarpError::NodeOutOfRange {
                node_id: self.id.clone(),
                frame: self.frame,
                total_frames,
            });
        }
        if self.offset_cents.abs() > MAX_PITCH_CENTS {
            return Err(PitchEnvelopeWarpError::InvalidPitchSemitones {
                value_cents: self.offset_cents,
                limit_cents: MAX_PITCH_CENTS,
            });
        }
        if self.formant_offset_cents.abs() > MAX_FORMANT_CENTS {
            return Err(PitchEnvelopeWarpError::InvalidFormantShift {
                value_cents: self.formant_offset_cents,
                limit_cents: MAX_FORMANT_CENTS,
            });
        }
        if self.vibrato_depth_cents > MAX_VIBRATO_CENTS {
            return Err(PitchEnvelopeWarpError::InvalidVibratoDepth {
                value_cents: self.vibrato_depth_cents,
                limit_cents: MAX_VIBRATO_CENTS,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarker {
    pub id: String,
    pub source_frame: u64,
    pub target_frame: u64,
    pub locked: bool,
    pub transient_strength_pct: u8,
}

impl WarpMarker {
    pub fn validate(&self, total_frames: u64) -> Result<(), PitchEnvelopeWarpError> {
        if self.id.trim().is_empty() {
            return Err(PitchEnvelopeWarpError::EmptyId("时间拉伸标记"));
        }
        if self.source_frame > total_frames {
            return Err(PitchEnvelopeWarpError::MarkerOutOfRange {
                marker_id: self.id.clone(),
                source_frame: self.source_frame,
                total_frames,
            });
        }
        if self.transient_strength_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidPercent {
                label: "瞬态强度",
                pct: self.transient_strength_pct,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormantProtectionPolicy {
    pub mode: FormantMode,
    pub preserve_mix_pct: u8,
    pub shift_cents: i32,
    pub envelope_smoothing_ms: u32,
    pub protect_unvoiced_consonants: bool,
    pub breath_guard_pct: u8,
}

impl Default for FormantProtectionPolicy {
    fn default() -> Self {
        Self {
            mode: FormantMode::AutoPreserve,
            preserve_mix_pct: 85,
            shift_cents: 0,
            envelope_smoothing_ms: 24,
            protect_unvoiced_consonants: true,
            breath_guard_pct: 60,
        }
    }
}

impl FormantProtectionPolicy {
    pub fn validate(&self) -> Result<(), PitchEnvelopeWarpError> {
        if self.preserve_mix_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidPercent {
                label: "共振峰保护混合比",
                pct: self.preserve_mix_pct,
            });
        }
        if self.shift_cents.abs() > MAX_FORMANT_CENTS {
            return Err(PitchEnvelopeWarpError::InvalidFormantShift {
                value_cents: self.shift_cents,
                limit_cents: MAX_FORMANT_CENTS,
            });
        }
        if self.envelope_smoothing_ms > MAX_SMOOTHING_MS {
            return Err(PitchEnvelopeWarpError::InvalidSmoothingMs {
                ms: self.envelope_smoothing_ms,
            });
        }
        if self.breath_guard_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidPercent {
                label: "气声保护强度",
                pct: self.breath_guard_pct,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpQualitySpec {
    pub algorithm: WarpAlgorithm,
    pub tier: ClipQualityTier,
    pub window_size: u32,
    pub overlap_pct: u8,
    pub transient_sensitivity_pct: u8,
    pub max_cpu_budget_pct: u8,
}

impl Default for WarpQualitySpec {
    fn default() -> Self {
        Self {
            algorithm: WarpAlgorithm::PsolaVocal,
            tier: ClipQualityTier::Studio,
            window_size: 2_048,
            overlap_pct: 75,
            transient_sensitivity_pct: 65,
            max_cpu_budget_pct: 35,
        }
    }
}

impl WarpQualitySpec {
    pub fn validate(&self) -> Result<(), PitchEnvelopeWarpError> {
        if self.window_size < MIN_WINDOW_SIZE
            || self.window_size > MAX_WINDOW_SIZE
            || !self.window_size.is_power_of_two()
        {
            return Err(PitchEnvelopeWarpError::InvalidWindowSize(self.window_size));
        }
        if self.overlap_pct < MIN_OVERLAP_PCT || self.overlap_pct > MAX_OVERLAP_PCT {
            return Err(PitchEnvelopeWarpError::InvalidOverlapRatio {
                pct: self.overlap_pct,
            });
        }
        if self.transient_sensitivity_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidPercent {
                label: "瞬态灵敏度",
                pct: self.transient_sensitivity_pct,
            });
        }
        if self.max_cpu_budget_pct == 0 || self.max_cpu_budget_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidBudget {
                max_cpu_pct: self.max_cpu_budget_pct,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedFrameSample {
    pub target_frame: u64,
    pub source_frame: f64,
    pub local_warp_ratio: f64,
    pub pitch_offset_cents: f64,
    pub effective_pitch_ratio: f64,
    pub formant_shift_cents: f64,
    pub effective_formant_ratio: f64,
    pub transient_protected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipDiagnosticSummary {
    pub clip_id: String,
    pub node_count: usize,
    pub marker_count: usize,
    pub min_warp_ratio: f64,
    pub max_warp_ratio: f64,
    pub min_pitch_cents: i32,
    pub max_pitch_cents: i32,
    pub estimated_latency_frames: u32,
    pub formant_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClipPitchWarpSpec {
    pub clip_id: String,
    pub sample_rate: u32,
    pub source_frames: u64,
    pub base_pitch_cents: i32,
    pub formant: FormantProtectionPolicy,
    pub warp_quality: WarpQualitySpec,
    pub quantize_scale: PitchQuantizeScale,
    pub quantize_strength_pct: u8,
    pub custom_scale_mask: u16,
    pub pitch_nodes: BTreeMap<u64, PitchEnvelopeNode>,
    pub warp_markers: BTreeMap<u64, WarpMarker>,
}

impl AudioClipPitchWarpSpec {
    pub fn new(
        clip_id: impl Into<String>,
        sample_rate: u32,
        source_frames: u64,
    ) -> Result<Self, PitchEnvelopeWarpError> {
        let clip_id = clip_id.into();
        if clip_id.trim().is_empty() {
            return Err(PitchEnvelopeWarpError::EmptyId("音频片段"));
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(PitchEnvelopeWarpError::InvalidSampleRate(sample_rate));
        }
        if source_frames == 0 {
            return Err(PitchEnvelopeWarpError::InvalidDuration(source_frames));
        }
        let mut warp_markers = BTreeMap::new();
        warp_markers.insert(
            0,
            WarpMarker {
                id: String::from("anchor_start"),
                source_frame: 0,
                target_frame: 0,
                locked: true,
                transient_strength_pct: 0,
            },
        );
        warp_markers.insert(
            source_frames,
            WarpMarker {
                id: String::from("anchor_end"),
                source_frame: source_frames,
                target_frame: source_frames,
                locked: true,
                transient_strength_pct: 0,
            },
        );
        Ok(Self {
            clip_id,
            sample_rate,
            source_frames,
            base_pitch_cents: 0,
            formant: FormantProtectionPolicy::default(),
            warp_quality: WarpQualitySpec::default(),
            quantize_scale: PitchQuantizeScale::Chromatic,
            quantize_strength_pct: 0,
            custom_scale_mask: 0x0FFF,
            pitch_nodes: BTreeMap::new(),
            warp_markers,
        })
    }

    pub fn validate(&self) -> Result<(), PitchEnvelopeWarpError> {
        if self.clip_id.trim().is_empty() {
            return Err(PitchEnvelopeWarpError::EmptyId("音频片段"));
        }
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&self.sample_rate) {
            return Err(PitchEnvelopeWarpError::InvalidSampleRate(self.sample_rate));
        }
        if self.source_frames == 0 {
            return Err(PitchEnvelopeWarpError::InvalidDuration(self.source_frames));
        }
        if self.base_pitch_cents.abs() > MAX_BASE_PITCH_CENTS {
            return Err(PitchEnvelopeWarpError::InvalidPitchSemitones {
                value_cents: self.base_pitch_cents,
                limit_cents: MAX_BASE_PITCH_CENTS,
            });
        }
        if self.quantize_strength_pct > 100 {
            return Err(PitchEnvelopeWarpError::InvalidPercent {
                label: "音高量化强度",
                pct: self.quantize_strength_pct,
            });
        }
        self.formant.validate()?;
        self.warp_quality.validate()?;

        let mut seen_nodes = BTreeSet::new();
        for (key_frame, node) in &self.pitch_nodes {
            if *key_frame != node.frame {
                return Err(PitchEnvelopeWarpError::InvalidFrameRange {
                    start: *key_frame,
                    end: node.frame,
                });
            }
            node.validate(self.source_frames)?;
            if !seen_nodes.insert(node.id.as_str()) {
                return Err(PitchEnvelopeWarpError::DuplicateNodeId(node.id.clone()));
            }
        }

        if self.warp_markers.len() < 2 {
            return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers);
        }
        let mut seen_markers = BTreeSet::new();
        let mut prev: Option<&WarpMarker> = None;
        for (key_target, marker) in &self.warp_markers {
            if *key_target != marker.target_frame {
                return Err(PitchEnvelopeWarpError::InvalidFrameRange {
                    start: *key_target,
                    end: marker.target_frame,
                });
            }
            marker.validate(self.source_frames)?;
            if !seen_markers.insert(marker.id.as_str()) {
                return Err(PitchEnvelopeWarpError::DuplicateMarkerId(marker.id.clone()));
            }
            if let Some(p) = prev {
                if marker.target_frame <= p.target_frame || marker.source_frame <= p.source_frame {
                    return Err(PitchEnvelopeWarpError::NonMonotonicWarpMarker {
                        marker_id: marker.id.clone(),
                    });
                }
                let ratio_milli = compute_ratio_milli(
                    marker.target_frame - p.target_frame,
                    marker.source_frame - p.source_frame,
                )?;
                if !(MIN_WARP_RATIO_MILLI..=MAX_WARP_RATIO_MILLI).contains(&ratio_milli) {
                    return Err(PitchEnvelopeWarpError::InvalidWarpRatio {
                        ratio_milli,
                        min_milli: MIN_WARP_RATIO_MILLI,
                        max_milli: MAX_WARP_RATIO_MILLI,
                    });
                }
            }
            prev = Some(marker);
        }
        Ok(())
    }

    pub fn add_pitch_node(
        &mut self,
        node: PitchEnvelopeNode,
    ) -> Result<(), PitchEnvelopeWarpError> {
        if self.pitch_nodes.len() >= MAX_NODES_PER_CLIP
            && !self.pitch_nodes.contains_key(&node.frame)
        {
            return Err(PitchEnvelopeWarpError::CapacityExceeded {
                kind: "音高包络节点",
                max: MAX_NODES_PER_CLIP,
            });
        }
        node.validate(self.source_frames)?;
        for existing in self.pitch_nodes.values() {
            if existing.id == node.id && existing.frame != node.frame {
                return Err(PitchEnvelopeWarpError::DuplicateNodeId(node.id));
            }
        }
        self.pitch_nodes.insert(node.frame, node);
        Ok(())
    }

    pub fn remove_pitch_node(&mut self, frame: u64) -> Option<PitchEnvelopeNode> {
        self.pitch_nodes.remove(&frame)
    }

    pub fn add_warp_marker(&mut self, marker: WarpMarker) -> Result<(), PitchEnvelopeWarpError> {
        if self.warp_markers.len() >= MAX_MARKERS_PER_CLIP
            && !self.warp_markers.contains_key(&marker.target_frame)
        {
            return Err(PitchEnvelopeWarpError::CapacityExceeded {
                kind: "时间拉伸标记",
                max: MAX_MARKERS_PER_CLIP,
            });
        }
        marker.validate(self.source_frames)?;
        for existing in self.warp_markers.values() {
            if existing.id == marker.id && existing.target_frame != marker.target_frame {
                return Err(PitchEnvelopeWarpError::DuplicateMarkerId(marker.id));
            }
        }
        let prev_entry = self.warp_markers.range(..marker.target_frame).next_back();
        if let Some((_, p)) = prev_entry {
            if marker.source_frame <= p.source_frame {
                return Err(PitchEnvelopeWarpError::NonMonotonicWarpMarker {
                    marker_id: marker.id,
                });
            }
            let ratio_milli = compute_ratio_milli(
                marker.target_frame - p.target_frame,
                marker.source_frame - p.source_frame,
            )?;
            if !(MIN_WARP_RATIO_MILLI..=MAX_WARP_RATIO_MILLI).contains(&ratio_milli) {
                return Err(PitchEnvelopeWarpError::InvalidWarpRatio {
                    ratio_milli,
                    min_milli: MIN_WARP_RATIO_MILLI,
                    max_milli: MAX_WARP_RATIO_MILLI,
                });
            }
        }
        let next_entry = self
            .warp_markers
            .range((marker.target_frame.saturating_add(1))..)
            .next();
        if let Some((_, n)) = next_entry {
            if n.source_frame <= marker.source_frame {
                return Err(PitchEnvelopeWarpError::NonMonotonicWarpMarker {
                    marker_id: marker.id,
                });
            }
            let ratio_milli = compute_ratio_milli(
                n.target_frame - marker.target_frame,
                n.source_frame - marker.source_frame,
            )?;
            if !(MIN_WARP_RATIO_MILLI..=MAX_WARP_RATIO_MILLI).contains(&ratio_milli) {
                return Err(PitchEnvelopeWarpError::InvalidWarpRatio {
                    ratio_milli,
                    min_milli: MIN_WARP_RATIO_MILLI,
                    max_milli: MAX_WARP_RATIO_MILLI,
                });
            }
        }
        self.warp_markers.insert(marker.target_frame, marker);
        Ok(())
    }

    pub fn remove_warp_marker(
        &mut self,
        target_frame: u64,
    ) -> Result<Option<WarpMarker>, PitchEnvelopeWarpError> {
        if self.warp_markers.len() <= 2 && self.warp_markers.contains_key(&target_frame) {
            return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers);
        }
        Ok(self.warp_markers.remove(&target_frame))
    }

    pub fn estimate_latency_frames(&self) -> u32 {
        let hop_divisor = 100u32
            .saturating_sub(self.warp_quality.overlap_pct as u32)
            .max(10);
        let base_hop = self.warp_quality.window_size.saturating_mul(hop_divisor) / 100;
        let smooth_frames = self
            .formant
            .envelope_smoothing_ms
            .saturating_mul(self.sample_rate / 1_000);
        base_hop
            .saturating_mul(self.warp_quality.tier.latency_multiplier())
            .saturating_add(smooth_frames)
    }

    pub fn sample_at_target_frame(
        &self,
        target_frame: u64,
    ) -> Result<EvaluatedFrameSample, PitchEnvelopeWarpError> {
        self.validate()?;
        let first = match self.warp_markers.values().next() {
            Some(m) => m,
            None => return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers),
        };
        let last = match self.warp_markers.values().next_back() {
            Some(m) => m,
            None => return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers),
        };
        let clamped_target = target_frame.clamp(first.target_frame, last.target_frame);

        let (left_m, right_m) = match self.warp_markers.range(..=clamped_target).next_back() {
            Some((_, l)) => match self.warp_markers.range(clamped_target..).next() {
                Some((_, r)) => (l, r),
                None => (l, l),
            },
            None => (first, first),
        };

        let (source_frame, local_warp_ratio, transient_protected) = if left_m.target_frame
            == right_m.target_frame
        {
            (
                left_m.source_frame as f64,
                1.0,
                left_m.transient_strength_pct >= self.warp_quality.transient_sensitivity_pct,
            )
        } else {
            let target_span = (right_m.target_frame - left_m.target_frame) as f64;
            let source_span = (right_m.source_frame - left_m.source_frame) as f64;
            let t = (clamped_target - left_m.target_frame) as f64 / target_span;
            let sf = left_m.source_frame as f64 + t * source_span;
            let ratio = target_span / source_span;
            let near_marker = t < 0.08 || t > 0.92;
            let strong_transient = left_m.transient_strength_pct
                >= self.warp_quality.transient_sensitivity_pct
                || right_m.transient_strength_pct >= self.warp_quality.transient_sensitivity_pct;
            (sf, ratio, near_marker && strong_transient)
        };

        let (env_pitch_cents, env_formant_cents) = self.evaluate_pitch_envelope(source_frame);
        let raw_pitch_cents = self.base_pitch_cents as f64 + env_pitch_cents;
        let pitch_offset_cents = quantize_cents(
            raw_pitch_cents,
            self.quantize_scale,
            self.quantize_strength_pct,
            self.custom_scale_mask,
        )?;
        let effective_pitch_ratio = cents_to_ratio(pitch_offset_cents)?;

        let formant_shift_cents = if !self.warp_quality.algorithm.supports_formant_lock() {
            pitch_offset_cents
        } else {
            let mix = self.formant.preserve_mix_pct as f64 / 100.0;
            match self.formant.mode {
                FormantMode::Bypass => pitch_offset_cents,
                FormantMode::AutoPreserve => {
                    let target_shift = self.formant.shift_cents as f64 + env_formant_cents;
                    pitch_offset_cents * (1.0 - mix) + target_shift * mix
                }
                FormantMode::LockedShift => self.formant.shift_cents as f64 + env_formant_cents,
                FormantMode::SpectralEnvelope => {
                    let guard = if transient_protected && self.formant.protect_unvoiced_consonants {
                        0.0
                    } else {
                        self.formant.shift_cents as f64 + env_formant_cents
                    };
                    pitch_offset_cents * (1.0 - mix) + guard * mix
                }
            }
        };
        let effective_formant_ratio = cents_to_ratio(formant_shift_cents)?;

        Ok(EvaluatedFrameSample {
            target_frame: clamped_target,
            source_frame,
            local_warp_ratio,
            pitch_offset_cents,
            effective_pitch_ratio,
            formant_shift_cents,
            effective_formant_ratio,
            transient_protected,
        })
    }

    pub fn build_pitch_curve(
        &self,
        step_frames: u64,
    ) -> Result<Vec<EvaluatedFrameSample>, PitchEnvelopeWarpError> {
        if step_frames == 0 {
            return Err(PitchEnvelopeWarpError::InvalidStepFrames(step_frames));
        }
        self.validate()?;
        let start = match self.warp_markers.keys().next() {
            Some(v) => *v,
            None => return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers),
        };
        let end = match self.warp_markers.keys().next_back() {
            Some(v) => *v,
            None => return Err(PitchEnvelopeWarpError::InsufficientWarpMarkers),
        };
        let mut samples = Vec::new();
        let mut pos = start;
        while pos < end {
            samples.push(self.sample_at_target_frame(pos)?);
            pos = pos.saturating_add(step_frames);
        }
        samples.push(self.sample_at_target_frame(end)?);
        Ok(samples)
    }

    pub fn diagnostic_summary(&self) -> Result<ClipDiagnosticSummary, PitchEnvelopeWarpError> {
        self.validate()?;
        let mut min_warp = f64::MAX;
        let mut max_warp = 0.0f64;
        let mut prev: Option<&WarpMarker> = None;
        for marker in self.warp_markers.values() {
            if let Some(p) = prev {
                let ratio = (marker.target_frame - p.target_frame) as f64
                    / (marker.source_frame - p.source_frame) as f64;
                if ratio < min_warp {
                    min_warp = ratio;
                }
                if ratio > max_warp {
                    max_warp = ratio;
                }
            }
            prev = Some(marker);
        }
        if min_warp == f64::MAX {
            min_warp = 1.0;
            max_warp = 1.0;
        }
        let (min_pitch, max_pitch) = if self.pitch_nodes.is_empty() {
            (self.base_pitch_cents, self.base_pitch_cents)
        } else {
            let mut mn = i32::MAX;
            let mut mx = i32::MIN;
            for node in self.pitch_nodes.values() {
                let total = self.base_pitch_cents.saturating_add(node.offset_cents);
                if total < mn {
                    mn = total;
                }
                if total > mx {
                    mx = total;
                }
            }
            (mn, mx)
        };
        Ok(ClipDiagnosticSummary {
            clip_id: self.clip_id.clone(),
            node_count: self.pitch_nodes.len(),
            marker_count: self.warp_markers.len(),
            min_warp_ratio: min_warp,
            max_warp_ratio: max_warp,
            min_pitch_cents: min_pitch,
            max_pitch_cents: max_pitch,
            estimated_latency_frames: self.estimate_latency_frames(),
            formant_active: self.warp_quality.algorithm.supports_formant_lock()
                && !matches!(self.formant.mode, FormantMode::Bypass),
        })
    }

    pub fn stable_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        fn mix_bytes(h: &mut u64, bytes: &[u8]) {
            for b in bytes {
                *h ^= *b as u64;
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        mix_bytes(&mut h, self.clip_id.as_bytes());
        mix_bytes(&mut h, &self.sample_rate.to_le_bytes());
        mix_bytes(&mut h, &self.source_frames.to_le_bytes());
        mix_bytes(&mut h, &self.base_pitch_cents.to_le_bytes());
        mix_bytes(&mut h, &[self.formant.mode.as_code()]);
        mix_bytes(&mut h, &[self.formant.preserve_mix_pct]);
        mix_bytes(&mut h, &self.formant.shift_cents.to_le_bytes());
        mix_bytes(&mut h, &[self.warp_quality.algorithm.as_code()]);
        mix_bytes(&mut h, &self.warp_quality.window_size.to_le_bytes());
        mix_bytes(&mut h, &[self.warp_quality.overlap_pct]);
        for node in self.pitch_nodes.values() {
            mix_bytes(&mut h, &node.frame.to_le_bytes());
            mix_bytes(&mut h, &node.offset_cents.to_le_bytes());
            mix_bytes(&mut h, &node.formant_offset_cents.to_le_bytes());
            mix_bytes(&mut h, &[node.curve_to_next.as_code()]);
        }
        for marker in self.warp_markers.values() {
            mix_bytes(&mut h, &marker.source_frame.to_le_bytes());
            mix_bytes(&mut h, &marker.target_frame.to_le_bytes());
            mix_bytes(&mut h, &[u8::from(marker.locked)]);
        }
        h
    }

    fn evaluate_pitch_envelope(&self, source_frame: f64) -> (f64, f64) {
        if self.pitch_nodes.is_empty() {
            return (0.0, 0.0);
        }
        let target_u64 = source_frame.max(0.0).round() as u64;
        let left = self.pitch_nodes.range(..=target_u64).next_back();
        let right = self
            .pitch_nodes
            .range((target_u64.saturating_add(1))..)
            .next();
        match (left, right) {
            (None, Some((_, r))) => (r.offset_cents as f64, r.formant_offset_cents as f64),
            (Some((_, l)), None) => (l.offset_cents as f64, l.formant_offset_cents as f64),
            (Some((_, l)), Some((_, r))) => {
                let span = (r.frame - l.frame) as f64;
                if span <= 0.0 {
                    return (l.offset_cents as f64, l.formant_offset_cents as f64);
                }
                let raw_t = ((source_frame - l.frame as f64) / span).clamp(0.0, 1.0);
                let t = compute_curve_t(raw_t, l.curve_to_next);
                let p = l.offset_cents as f64 + (r.offset_cents - l.offset_cents) as f64 * t;
                let fm = l.formant_offset_cents as f64
                    + (r.formant_offset_cents - l.formant_offset_cents) as f64 * t;
                (p, fm)
            }
            (None, None) => (0.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSpecRegistry {
    clips: BTreeMap<String, AudioClipPitchWarpSpec>,
    max_clips: usize,
    audit_tags: BTreeSet<String>,
}

impl ClipSpecRegistry {
    pub fn new(max_clips: usize) -> Self {
        Self {
            clips: BTreeMap::new(),
            max_clips: max_clips.max(1),
            audit_tags: BTreeSet::new(),
        }
    }

    pub fn register(
        &mut self,
        spec: AudioClipPitchWarpSpec,
    ) -> Result<u64, PitchEnvelopeWarpError> {
        spec.validate()?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(PitchEnvelopeWarpError::DuplicateClipId(spec.clip_id));
        }
        if self.clips.len() >= self.max_clips {
            return Err(PitchEnvelopeWarpError::CapacityExceeded {
                kind: "音频片段规范",
                max: self.max_clips,
            });
        }
        let fp = spec.stable_fingerprint();
        self.clips.insert(spec.clip_id.clone(), spec);
        Ok(fp)
    }

    pub fn get(&self, clip_id: &str) -> Result<&AudioClipPitchWarpSpec, PitchEnvelopeWarpError> {
        self.clips
            .get(clip_id)
            .ok_or_else(|| PitchEnvelopeWarpError::ClipNotFound(String::from(clip_id)))
    }

    pub fn remove(
        &mut self,
        clip_id: &str,
    ) -> Result<AudioClipPitchWarpSpec, PitchEnvelopeWarpError> {
        self.clips
            .remove(clip_id)
            .ok_or_else(|| PitchEnvelopeWarpError::ClipNotFound(String::from(clip_id)))
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.clips.keys().cloned().collect()
    }

    pub fn record_audit_tag(
        &mut self,
        tag: impl Into<String>,
    ) -> Result<bool, PitchEnvelopeWarpError> {
        let tag = tag.into();
        if tag.trim().is_empty() {
            return Err(PitchEnvelopeWarpError::EmptyId("审计标签"));
        }
        Ok(self.audit_tags.insert(tag))
    }

    pub fn audit_tags(&self) -> &BTreeSet<String> {
        &self.audit_tags
    }

    pub fn total_nodes(&self) -> usize {
        self.clips.values().map(|c| c.pitch_nodes.len()).sum()
    }

    pub fn total_markers(&self) -> usize {
        self.clips.values().map(|c| c.warp_markers.len()).sum()
    }
}

pub fn compute_curve_t(raw_t: f64, kind: EnvelopeCurveKind) -> f64 {
    let t = raw_t.clamp(0.0, 1.0);
    match kind {
        EnvelopeCurveKind::Linear => t,
        EnvelopeCurveKind::EaseIn => t * t,
        EnvelopeCurveKind::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
        EnvelopeCurveKind::SCurve => t * t * (3.0 - 2.0 * t),
        EnvelopeCurveKind::StepHold => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
    }
}

pub fn cents_to_ratio(cents: f64) -> Result<f64, PitchEnvelopeWarpError> {
    if !cents.is_finite() {
        return Err(PitchEnvelopeWarpError::NonFiniteValue("音分偏移"));
    }
    Ok(2.0_f64.powf(cents / 1_200.0))
}

pub fn quantize_cents(
    raw_cents: f64,
    scale: PitchQuantizeScale,
    strength_pct: u8,
    custom_mask: u16,
) -> Result<f64, PitchEnvelopeWarpError> {
    if !raw_cents.is_finite() {
        return Err(PitchEnvelopeWarpError::NonFiniteValue("原始音分"));
    }
    if strength_pct > 100 {
        return Err(PitchEnvelopeWarpError::InvalidPercent {
            label: "音高量化强度",
            pct: strength_pct,
        });
    }
    if strength_pct == 0 {
        return Ok(raw_cents);
    }
    let mask: u16 = match scale {
        PitchQuantizeScale::Chromatic => 0x0FFF,
        PitchQuantizeScale::Major => 0b1010_1101_0101,
        PitchQuantizeScale::Minor => 0b1010_1100_1101,
        PitchQuantizeScale::Pentatonic => 0b0010_1001_0101,
        PitchQuantizeScale::CustomMask => {
            if custom_mask == 0 {
                0x0FFF
            } else {
                custom_mask
            }
        }
    };
    let semitone = raw_cents / 100.0;
    let base_semi = semitone.round() as i32;
    let mut best_semi = base_semi;
    let mut best_dist = f64::MAX;
    for offset in -12..=12 {
        let cand = base_semi + offset;
        let pc = cand.rem_euclid(12) as u16;
        if (mask & (1u16 << pc)) != 0 {
            let d = (semitone - cand as f64).abs();
            if d < best_dist {
                best_dist = d;
                best_semi = cand;
            }
        }
    }
    let target_cents = best_semi as f64 * 100.0;
    let mix = strength_pct as f64 / 100.0;
    Ok(raw_cents + (target_cents - raw_cents) * mix)
}

fn compute_ratio_milli(target_span: u64, source_span: u64) -> Result<u32, PitchEnvelopeWarpError> {
    if source_span == 0 || target_span == 0 {
        return Err(PitchEnvelopeWarpError::InvalidFrameRange {
            start: target_span,
            end: source_span,
        });
    }
    let scaled = (target_span as u128).saturating_mul(1_000u128) / (source_span as u128);
    Ok(scaled.min(u32::MAX as u128) as u32)
}

#[cfg(test)]
mod tests;
