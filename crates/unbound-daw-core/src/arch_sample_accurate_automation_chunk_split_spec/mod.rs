use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimdAlignmentPolicy {
    ExactEventBoundary,
    SnapFloor,
    SnapNearest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSplitConfig {
    pub block_frames: u32,
    pub min_slice_samples: u32,
    pub simd_alignment: u32,
    pub max_slices_per_block: usize,
    pub allow_tail_unaligned: bool,
    pub alignment_policy: SimdAlignmentPolicy,
}

impl ChunkSplitConfig {
    pub fn validate(&self) -> Result<(), ChunkSplitError> {
        if self.block_frames == 0 {
            return Err(ChunkSplitError::InvalidBlockFrames {
                block_frames: self.block_frames,
            });
        }
        if self.min_slice_samples == 0 || self.min_slice_samples > self.block_frames {
            return Err(ChunkSplitError::InvalidMinSliceSamples {
                min_slice_samples: self.min_slice_samples,
                block_frames: self.block_frames,
            });
        }
        if self.simd_alignment == 0 || !self.simd_alignment.is_power_of_two() {
            return Err(ChunkSplitError::InvalidSimdAlignment {
                simd_alignment: self.simd_alignment,
            });
        }
        if !self.allow_tail_unaligned && !self.block_frames.is_multiple_of(self.simd_alignment) {
            return Err(ChunkSplitError::BlockNotSimdAligned {
                block_frames: self.block_frames,
                simd_alignment: self.simd_alignment,
            });
        }
        if self.max_slices_per_block == 0 {
            return Err(ChunkSplitError::InvalidMaxSlices {
                max_slices_per_block: self.max_slices_per_block,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutomationCurveKind {
    Step,
    LinearRamp,
    ExponentialRamp { curvature: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub channel: ChannelId,
    pub parameter: ParameterId,
    pub sample_offset: u32,
    pub value: f64,
    pub curve: AutomationCurveKind,
    pub sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEventKind {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBend { value: i16 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiTriggerEvent {
    pub channel: ChannelId,
    pub sample_offset: u32,
    pub kind: MidiEventKind,
    pub sequence: u64,
    pub hard_split: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterInitialState {
    pub channel: ChannelId,
    pub parameter: ParameterId,
    pub initial_value: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitDiagnosticKind {
    MergedFragmentedBoundary,
    SnappedToSimdBoundary,
    DeduplicatedSameOffsetParameter,
    TruncatedToMaxSlices,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitDiagnostic {
    pub kind: SplitDiagnosticKind,
    pub sample_offset: u32,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChunkSplitError {
    InvalidBlockFrames {
        block_frames: u32,
    },
    InvalidMinSliceSamples {
        min_slice_samples: u32,
        block_frames: u32,
    },
    InvalidSimdAlignment {
        simd_alignment: u32,
    },
    BlockNotSimdAligned {
        block_frames: u32,
        simd_alignment: u32,
    },
    InvalidMaxSlices {
        max_slices_per_block: usize,
    },
    AutomationOffsetOutOfRange {
        parameter: ParameterId,
        offset: u32,
        block_frames: u32,
    },
    MidiOffsetOutOfRange {
        channel: ChannelId,
        offset: u32,
        block_frames: u32,
    },
    NonFiniteParameterValue {
        parameter: ParameterId,
    },
    InvalidCurveCurvature {
        parameter: ParameterId,
    },
    InvalidMidiData {
        channel: ChannelId,
        detail: String,
    },
    InvariantViolation {
        reason: String,
    },
}

impl fmt::Display for ChunkSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockFrames { block_frames } => {
                write!(f, "音频块帧数无效：{}，必须大于零", block_frames)
            }
            Self::InvalidMinSliceSamples {
                min_slice_samples,
                block_frames,
            } => write!(
                f,
                "最小切片样本数无效：{}，必须在 1 至音频块帧数 {} 之间",
                min_slice_samples, block_frames
            ),
            Self::InvalidSimdAlignment { simd_alignment } => {
                write!(f, "向量对齐粒度无效：{}，必须为正的二次幂", simd_alignment)
            }
            Self::BlockNotSimdAligned {
                block_frames,
                simd_alignment,
            } => write!(
                f,
                "音频块帧数 {} 未按向量对齐粒度 {} 整除，且禁止非对齐尾段",
                block_frames, simd_alignment
            ),
            Self::InvalidMaxSlices {
                max_slices_per_block,
            } => write!(
                f,
                "单块最大切片上限无效：{}，必须至少为 1",
                max_slices_per_block
            ),
            Self::AutomationOffsetOutOfRange {
                parameter,
                offset,
                block_frames,
            } => write!(
                f,
                "参数 {} 的自动化偏移 {} 超出当前音频块范围 0..={}",
                parameter.0, offset, block_frames
            ),
            Self::MidiOffsetOutOfRange {
                channel,
                offset,
                block_frames,
            } => write!(
                f,
                "通道 {} 的音乐接口触发偏移 {} 超出有效范围 0..{}",
                channel.0, offset, block_frames
            ),
            Self::NonFiniteParameterValue { parameter } => {
                write!(f, "参数 {} 包含非有限浮点数值", parameter.0)
            }
            Self::InvalidCurveCurvature { parameter } => {
                write!(
                    f,
                    "参数 {} 的指数斜坡曲率无效或超出 [-10.0, 10.0]",
                    parameter.0
                )
            }
            Self::InvalidMidiData { channel, detail } => {
                write!(f, "通道 {} 的音乐接口事件数据非法：{}", channel.0, detail)
            }
            Self::InvariantViolation { reason } => {
                write!(f, "切片计划不变量校验失败：{}", reason)
            }
        }
    }
}

impl Error for ChunkSplitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimdLaneBreakdown {
    pub simd_alignment: u32,
    pub aligned_frames: u32,
    pub scalar_tail_frames: u32,
    pub is_start_aligned: bool,
    pub is_length_aligned: bool,
}

impl SimdLaneBreakdown {
    pub fn compute(start_frame: u32, frame_count: u32, simd_alignment: u32) -> Self {
        let aligned_frames = (frame_count / simd_alignment) * simd_alignment;
        let scalar_tail_frames = frame_count - aligned_frames;
        Self {
            simd_alignment,
            aligned_frames,
            scalar_tail_frames,
            is_start_aligned: start_frame.is_multiple_of(simd_alignment),
            is_length_aligned: scalar_tail_frames == 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterSliceSegment {
    pub channel: ChannelId,
    pub parameter: ParameterId,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: AutomationCurveKind,
    pub has_step_jump_at_start: bool,
    pub has_ramp: bool,
    pub delta_per_sample: f64,
    pub merged_event_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubBlockSlice {
    pub slice_index: usize,
    pub start_frame: u32,
    pub end_frame: u32,
    pub frame_count: u32,
    pub simd: SimdLaneBreakdown,
    pub midi_events: Vec<MidiTriggerEvent>,
    pub parameter_segments: BTreeMap<ParameterId, ParameterSliceSegment>,
}

impl SubBlockSlice {
    pub fn relative_offset(&self, block_offset: u32) -> Option<u32> {
        if block_offset >= self.start_frame && block_offset < self.end_frame {
            Some(block_offset - self.start_frame)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkSplitMetrics {
    pub total_frames: u32,
    pub raw_candidate_boundaries: usize,
    pub merged_boundary_count: usize,
    pub simd_snapped_count: usize,
    pub final_slice_count: usize,
    pub min_actual_slice_frames: u32,
    pub max_actual_slice_frames: u32,
    pub total_automation_points: usize,
    pub total_midi_events: usize,
    pub full_simd_aligned_slices: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChunkSplitPlan {
    pub config: ChunkSplitConfig,
    pub slices: Vec<SubBlockSlice>,
    pub final_parameter_values: BTreeMap<ParameterId, f64>,
    pub metrics: ChunkSplitMetrics,
    pub diagnostics: Vec<SplitDiagnostic>,
}

#[derive(Debug, Clone)]
struct CandidateBoundary {
    offset: u32,
    hard_split: bool,
    channels: BTreeSet<ChannelId>,
    parameters: BTreeSet<ParameterId>,
}

pub fn evaluate_curve_value(
    start_value: f64,
    end_value: f64,
    alpha: f64,
    curve: AutomationCurveKind,
) -> f64 {
    let clamped = alpha.clamp(0.0, 1.0);
    match curve {
        AutomationCurveKind::Step => {
            if clamped >= 1.0 {
                end_value
            } else {
                start_value
            }
        }
        AutomationCurveKind::LinearRamp => start_value + (end_value - start_value) * clamped,
        AutomationCurveKind::ExponentialRamp { curvature } => {
            if curvature.abs() < 1e-9 {
                start_value + (end_value - start_value) * clamped
            } else {
                let denom = curvature.exp() - 1.0;
                if denom.abs() < 1e-12 {
                    start_value + (end_value - start_value) * clamped
                } else {
                    let shaped = ((curvature * clamped).exp() - 1.0) / denom;
                    start_value + (end_value - start_value) * shaped
                }
            }
        }
    }
}

fn validate_midi_event(event: &MidiTriggerEvent, block_frames: u32) -> Result<(), ChunkSplitError> {
    if event.sample_offset >= block_frames {
        return Err(ChunkSplitError::MidiOffsetOutOfRange {
            channel: event.channel,
            offset: event.sample_offset,
            block_frames,
        });
    }
    match event.kind {
        MidiEventKind::NoteOn { note, velocity } | MidiEventKind::NoteOff { note, velocity } => {
            if note > 127 {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("音高编号 {} 超出 0..=127", note),
                });
            }
            if velocity > 127 {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("力度值 {} 超出 0..=127", velocity),
                });
            }
        }
        MidiEventKind::ControlChange { controller, value } => {
            if controller > 127 {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("控制器编号 {} 超出 0..=127", controller),
                });
            }
            if value > 127 {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("控制器数值 {} 超出 0..=127", value),
                });
            }
        }
        MidiEventKind::PitchBend { value } => {
            if !(-8192..=8191).contains(&value) {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("弯音数值 {} 超出 -8192..=8191", value),
                });
            }
        }
        MidiEventKind::ProgramChange { program } => {
            if program > 127 {
                return Err(ChunkSplitError::InvalidMidiData {
                    channel: event.channel,
                    detail: format!("音色编号 {} 超出 0..=127", program),
                });
            }
        }
    }
    Ok(())
}

fn validate_automation_point(
    point: &AutomationPoint,
    block_frames: u32,
) -> Result<(), ChunkSplitError> {
    if point.sample_offset > block_frames {
        return Err(ChunkSplitError::AutomationOffsetOutOfRange {
            parameter: point.parameter,
            offset: point.sample_offset,
            block_frames,
        });
    }
    if !point.value.is_finite() {
        return Err(ChunkSplitError::NonFiniteParameterValue {
            parameter: point.parameter,
        });
    }
    if let AutomationCurveKind::ExponentialRamp { curvature } = point.curve
        && (!curvature.is_finite() || !(-10.0..=10.0).contains(&curvature))
    {
        return Err(ChunkSplitError::InvalidCurveCurvature {
            parameter: point.parameter,
        });
    }
    Ok(())
}

fn align_offset(offset: u32, config: &ChunkSplitConfig) -> u32 {
    let align = config.simd_alignment;
    if align <= 1 {
        return offset;
    }
    match config.alignment_policy {
        SimdAlignmentPolicy::ExactEventBoundary => offset,
        SimdAlignmentPolicy::SnapFloor => (offset / align) * align,
        SimdAlignmentPolicy::SnapNearest => {
            let floor = (offset / align) * align;
            let ceil = floor.saturating_add(align);
            let dist_floor = offset - floor;
            let dist_ceil = ceil.saturating_sub(offset);
            let chosen = if dist_ceil < dist_floor { ceil } else { floor };
            if chosen >= config.block_frames {
                floor
            } else {
                chosen
            }
        }
    }
}

fn sample_timeline_at(
    initial_value: f64,
    points: &[AutomationPoint],
    sample_offset: u32,
    apply_step_at_exact_offset: bool,
) -> (f64, AutomationCurveKind, bool) {
    let mut prev_offset: u32 = 0;
    let mut prev_value = initial_value;
    let mut active_curve = AutomationCurveKind::Step;

    for point in points {
        if point.sample_offset < sample_offset {
            prev_offset = point.sample_offset;
            prev_value = point.value;
            active_curve = point.curve;
        } else if point.sample_offset == sample_offset {
            match point.curve {
                AutomationCurveKind::Step => {
                    if apply_step_at_exact_offset {
                        return (point.value, AutomationCurveKind::Step, true);
                    }
                    return (prev_value, active_curve, false);
                }
                AutomationCurveKind::LinearRamp | AutomationCurveKind::ExponentialRamp { .. } => {
                    return (point.value, point.curve, false);
                }
            }
        } else {
            let span = point.sample_offset - prev_offset;
            if span == 0 {
                return (point.value, point.curve, false);
            }
            match point.curve {
                AutomationCurveKind::Step => {
                    return (prev_value, AutomationCurveKind::Step, false);
                }
                AutomationCurveKind::LinearRamp | AutomationCurveKind::ExponentialRamp { .. } => {
                    let alpha = f64::from(sample_offset - prev_offset) / f64::from(span);
                    let sampled = evaluate_curve_value(prev_value, point.value, alpha, point.curve);
                    return (sampled, point.curve, false);
                }
            }
        }
    }

    (prev_value, AutomationCurveKind::Step, false)
}

fn resolve_segment_curve(
    points: &[AutomationPoint],
    start_frame: u32,
    end_frame: u32,
) -> AutomationCurveKind {
    for point in points {
        if point.sample_offset > start_frame && point.sample_offset >= end_frame {
            return point.curve;
        }
        if point.sample_offset > start_frame && point.sample_offset < end_frame {
            return point.curve;
        }
    }
    AutomationCurveKind::Step
}

fn merge_excess_boundaries(
    cuts: &mut Vec<CandidateBoundary>,
    block_frames: u32,
    max_slices_per_block: usize,
    diagnostics: &mut Vec<SplitDiagnostic>,
) -> usize {
    let max_internal_cuts = max_slices_per_block.saturating_sub(1);
    let mut removed_count = 0usize;

    while cuts.len() > max_internal_cuts {
        let mut best_index: Option<usize> = None;
        let mut best_priority_score: (u8, u32) = (u8::MAX, u32::MAX);

        for idx in 0..cuts.len() {
            let prev = if idx == 0 { 0 } else { cuts[idx - 1].offset };
            let next = if idx + 1 == cuts.len() {
                block_frames
            } else {
                cuts[idx + 1].offset
            };
            let left_span = cuts[idx].offset - prev;
            let right_span = next - cuts[idx].offset;
            let min_adjacent_span = left_span.min(right_span);
            let hard_rank = if cuts[idx].hard_split { 1u8 } else { 0u8 };
            let score = (hard_rank, min_adjacent_span);
            if score < best_priority_score {
                best_priority_score = score;
                best_index = Some(idx);
            }
        }

        if let Some(remove_idx) = best_index {
            let removed = cuts.remove(remove_idx);
            removed_count += 1;
            diagnostics.push(SplitDiagnostic {
                kind: SplitDiagnosticKind::TruncatedToMaxSlices,
                sample_offset: removed.offset,
                message: format!(
                    "切分点 {} 超出单块最大切片上限 {}，已按优先级自动合并",
                    removed.offset, max_slices_per_block
                ),
            });
        } else {
            break;
        }
    }

    removed_count
}

pub fn build_chunk_split_plan(
    config: &ChunkSplitConfig,
    initial_states: &[ParameterInitialState],
    automation_points: &[AutomationPoint],
    midi_events: &[MidiTriggerEvent],
) -> Result<ChunkSplitPlan, ChunkSplitError> {
    config.validate()?;

    let mut parameter_channels: BTreeMap<ParameterId, ChannelId> = BTreeMap::new();
    let mut parameter_initials: BTreeMap<ParameterId, f64> = BTreeMap::new();

    for state in initial_states {
        if !state.initial_value.is_finite() {
            return Err(ChunkSplitError::NonFiniteParameterValue {
                parameter: state.parameter,
            });
        }
        parameter_channels.insert(state.parameter, state.channel);
        parameter_initials.insert(state.parameter, state.initial_value);
    }

    let mut diagnostics: Vec<SplitDiagnostic> = Vec::new();
    let mut dedup_points: BTreeMap<(ParameterId, u32), AutomationPoint> = BTreeMap::new();

    for point in automation_points {
        validate_automation_point(point, config.block_frames)?;
        parameter_channels
            .entry(point.parameter)
            .or_insert(point.channel);
        parameter_initials
            .entry(point.parameter)
            .or_insert(point.value);

        let key = (point.parameter, point.sample_offset);
        if let Some(existing) = dedup_points.get(&key) {
            diagnostics.push(SplitDiagnostic {
                kind: SplitDiagnosticKind::DeduplicatedSameOffsetParameter,
                sample_offset: point.sample_offset,
                message: format!(
                    "参数 {} 在样本偏移 {} 存在重复自动化点，按提交序号保留最新值",
                    point.parameter.0, point.sample_offset
                ),
            });
            if point.sequence >= existing.sequence {
                dedup_points.insert(key, *point);
            }
        } else {
            dedup_points.insert(key, *point);
        }
    }

    let mut sorted_midi: Vec<MidiTriggerEvent> = Vec::with_capacity(midi_events.len());
    for event in midi_events {
        validate_midi_event(event, config.block_frames)?;
        sorted_midi.push(*event);
    }
    sorted_midi.sort_by_key(|ev| (ev.sample_offset, ev.channel, ev.sequence));

    let mut parameter_timelines: BTreeMap<ParameterId, Vec<AutomationPoint>> = BTreeMap::new();
    for param_id in parameter_initials.keys() {
        parameter_timelines.insert(*param_id, Vec::new());
    }
    for point in dedup_points.values() {
        if let Some(list) = parameter_timelines.get_mut(&point.parameter) {
            list.push(*point);
        }
    }

    let mut raw_candidates: BTreeMap<u32, CandidateBoundary> = BTreeMap::new();
    for point in dedup_points.values() {
        if point.sample_offset > 0 && point.sample_offset < config.block_frames {
            let entry = raw_candidates
                .entry(point.sample_offset)
                .or_insert_with(|| CandidateBoundary {
                    offset: point.sample_offset,
                    hard_split: false,
                    channels: BTreeSet::new(),
                    parameters: BTreeSet::new(),
                });
            entry.channels.insert(point.channel);
            entry.parameters.insert(point.parameter);
            if matches!(point.curve, AutomationCurveKind::Step) {
                entry.hard_split = true;
            }
        }
    }
    for event in &sorted_midi {
        if event.sample_offset > 0 && event.sample_offset < config.block_frames {
            let entry = raw_candidates
                .entry(event.sample_offset)
                .or_insert_with(|| CandidateBoundary {
                    offset: event.sample_offset,
                    hard_split: false,
                    channels: BTreeSet::new(),
                    parameters: BTreeSet::new(),
                });
            entry.channels.insert(event.channel);
            if event.hard_split {
                entry.hard_split = true;
            }
        }
    }

    let raw_candidate_boundaries = raw_candidates.len();
    let mut aligned_candidates: BTreeMap<u32, CandidateBoundary> = BTreeMap::new();
    let mut simd_snapped_count = 0usize;

    for (raw_offset, candidate) in raw_candidates {
        let aligned = align_offset(raw_offset, config);
        if aligned != raw_offset {
            simd_snapped_count += 1;
            diagnostics.push(SplitDiagnostic {
                kind: SplitDiagnosticKind::SnappedToSimdBoundary,
                sample_offset: aligned,
                message: format!(
                    "切分点 {} 已按向量对齐策略调整至边界 {}",
                    raw_offset, aligned
                ),
            });
        }
        if aligned > 0 && aligned < config.block_frames {
            let entry = aligned_candidates
                .entry(aligned)
                .or_insert_with(|| CandidateBoundary {
                    offset: aligned,
                    hard_split: false,
                    channels: BTreeSet::new(),
                    parameters: BTreeSet::new(),
                });
            entry.hard_split = entry.hard_split || candidate.hard_split;
            for ch in candidate.channels {
                entry.channels.insert(ch);
            }
            for param in candidate.parameters {
                entry.parameters.insert(param);
            }
        }
    }

    let mut accepted_cuts: Vec<CandidateBoundary> = Vec::new();
    let mut last_cut: u32 = 0;
    let mut merged_boundary_count = 0usize;

    for candidate in aligned_candidates.into_values() {
        let dist_from_prev = candidate.offset - last_cut;
        let dist_to_end = config.block_frames - candidate.offset;
        if dist_from_prev < config.min_slice_samples || dist_to_end < config.min_slice_samples {
            merged_boundary_count += 1;
            diagnostics.push(SplitDiagnostic {
                kind: SplitDiagnosticKind::MergedFragmentedBoundary,
                sample_offset: candidate.offset,
                message: format!(
                    "切分点 {} 距相邻边界不足最小切片阈值 {}，已防碎片化合并",
                    candidate.offset, config.min_slice_samples
                ),
            });
        } else {
            last_cut = candidate.offset;
            accepted_cuts.push(candidate);
        }
    }

    merged_boundary_count += merge_excess_boundaries(
        &mut accepted_cuts,
        config.block_frames,
        config.max_slices_per_block,
        &mut diagnostics,
    );

    let mut boundaries: Vec<u32> = Vec::with_capacity(accepted_cuts.len() + 2);
    boundaries.push(0);
    for cut in &accepted_cuts {
        boundaries.push(cut.offset);
    }
    boundaries.push(config.block_frames);

    let mut slices: Vec<SubBlockSlice> = Vec::with_capacity(boundaries.len() - 1);
    let mut min_actual_slice_frames = u32::MAX;
    let mut max_actual_slice_frames = 0u32;
    let mut full_simd_aligned_slices = 0usize;

    for (slice_index, window) in boundaries.windows(2).enumerate() {
        let start_frame = window[0];
        let end_frame = window[1];
        let frame_count = end_frame - start_frame;

        if frame_count < min_actual_slice_frames {
            min_actual_slice_frames = frame_count;
        }
        if frame_count > max_actual_slice_frames {
            max_actual_slice_frames = frame_count;
        }

        let simd = SimdLaneBreakdown::compute(start_frame, frame_count, config.simd_alignment);
        if simd.is_start_aligned && simd.is_length_aligned {
            full_simd_aligned_slices += 1;
        }

        let slice_midi: Vec<MidiTriggerEvent> = sorted_midi
            .iter()
            .copied()
            .filter(|ev| ev.sample_offset >= start_frame && ev.sample_offset < end_frame)
            .collect();

        let mut parameter_segments: BTreeMap<ParameterId, ParameterSliceSegment> = BTreeMap::new();
        for (param_id, timeline) in &parameter_timelines {
            let initial_val = parameter_initials.get(param_id).copied().unwrap_or(0.0);
            let channel = parameter_channels
                .get(param_id)
                .copied()
                .unwrap_or(ChannelId(0));

            let (start_value, _, has_step_jump_at_start) =
                sample_timeline_at(initial_val, timeline, start_frame, true);
            let (end_value, _, _) = sample_timeline_at(initial_val, timeline, end_frame, false);
            let curve = resolve_segment_curve(timeline, start_frame, end_frame);
            let merged_event_count = timeline
                .iter()
                .filter(|pt| pt.sample_offset >= start_frame && pt.sample_offset < end_frame)
                .count();
            let diff = end_value - start_value;
            let has_ramp = diff.abs() > 1e-12;
            let delta_per_sample = diff / f64::from(frame_count);

            parameter_segments.insert(
                *param_id,
                ParameterSliceSegment {
                    channel,
                    parameter: *param_id,
                    start_value,
                    end_value,
                    curve,
                    has_step_jump_at_start,
                    has_ramp,
                    delta_per_sample,
                    merged_event_count,
                },
            );
        }

        slices.push(SubBlockSlice {
            slice_index,
            start_frame,
            end_frame,
            frame_count,
            simd,
            midi_events: slice_midi,
            parameter_segments,
        });
    }

    let mut final_parameter_values: BTreeMap<ParameterId, f64> = BTreeMap::new();
    for (param_id, timeline) in &parameter_timelines {
        let initial_val = parameter_initials.get(param_id).copied().unwrap_or(0.0);
        let (final_val, _, _) =
            sample_timeline_at(initial_val, timeline, config.block_frames, true);
        final_parameter_values.insert(*param_id, final_val);
    }

    let metrics = ChunkSplitMetrics {
        total_frames: config.block_frames,
        raw_candidate_boundaries,
        merged_boundary_count,
        simd_snapped_count,
        final_slice_count: slices.len(),
        min_actual_slice_frames,
        max_actual_slice_frames,
        total_automation_points: dedup_points.len(),
        total_midi_events: sorted_midi.len(),
        full_simd_aligned_slices,
    };

    let plan = ChunkSplitPlan {
        config: config.clone(),
        slices,
        final_parameter_values,
        metrics,
        diagnostics,
    };

    verify_split_plan_invariants(&plan, sorted_midi.len())?;
    Ok(plan)
}

pub fn verify_split_plan_invariants(
    plan: &ChunkSplitPlan,
    input_midi_count: usize,
) -> Result<(), ChunkSplitError> {
    plan.config.validate()?;

    if plan.slices.is_empty() {
        return Err(ChunkSplitError::InvariantViolation {
            reason: "切片列表为空，无法覆盖音频块".to_string(),
        });
    }
    if plan.slices.len() > plan.config.max_slices_per_block {
        return Err(ChunkSplitError::InvariantViolation {
            reason: format!(
                "切片数量 {} 超过最大上限 {}",
                plan.slices.len(),
                plan.config.max_slices_per_block
            ),
        });
    }

    let mut cursor: u32 = 0;
    let mut accumulated_frames: u32 = 0;
    let mut distributed_midi_count: usize = 0;

    for (idx, slice) in plan.slices.iter().enumerate() {
        if slice.slice_index != idx {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!("切片序号不连续：位置 {} 记录为 {}", idx, slice.slice_index),
            });
        }
        if slice.start_frame < cursor {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 存在重叠：起始帧 {} 小于前一切片结束帧 {}",
                    idx, slice.start_frame, cursor
                ),
            });
        }
        if slice.start_frame > cursor {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 存在覆盖空洞：起始帧 {} 大于前一切片结束帧 {}",
                    idx, slice.start_frame, cursor
                ),
            });
        }
        if slice.end_frame <= slice.start_frame {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 范围非法：[{}, {})",
                    idx, slice.start_frame, slice.end_frame
                ),
            });
        }
        let span = slice.end_frame - slice.start_frame;
        if slice.frame_count != span {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 帧数记录 {} 与区间差值 {} 不一致",
                    idx, slice.frame_count, span
                ),
            });
        }
        if slice.frame_count < plan.config.min_slice_samples {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 长度 {} 小于最小切片粒度阈值 {}",
                    idx, slice.frame_count, plan.config.min_slice_samples
                ),
            });
        }
        if idx > 0
            && !matches!(
                plan.config.alignment_policy,
                SimdAlignmentPolicy::ExactEventBoundary
            )
            && !slice.start_frame.is_multiple_of(plan.config.simd_alignment)
        {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!(
                    "切片 {} 的内部起始边界 {} 未满足向量对齐粒度 {}",
                    idx, slice.start_frame, plan.config.simd_alignment
                ),
            });
        }
        if slice.simd.aligned_frames + slice.simd.scalar_tail_frames != slice.frame_count
            || !slice
                .simd
                .aligned_frames
                .is_multiple_of(plan.config.simd_alignment)
        {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!("切片 {} 的向量主段与标量尾段拆分和不一致", idx),
            });
        }

        let mut prev_midi_key: Option<(u32, ChannelId, u64)> = None;
        for ev in &slice.midi_events {
            if slice.relative_offset(ev.sample_offset).is_none() {
                return Err(ChunkSplitError::InvariantViolation {
                    reason: format!(
                        "切片 {} 包含越界音乐接口事件：偏移 {} 不在 [{}, {}) 内",
                        idx, ev.sample_offset, slice.start_frame, slice.end_frame
                    ),
                });
            }
            let current_key = (ev.sample_offset, ev.channel, ev.sequence);
            if let Some(prev_key) = prev_midi_key
                && current_key < prev_key
            {
                return Err(ChunkSplitError::InvariantViolation {
                    reason: format!("切片 {} 内音乐接口事件未按时间与序号单调排序", idx),
                });
            }
            prev_midi_key = Some(current_key);
        }
        distributed_midi_count += slice.midi_events.len();

        for (param_id, seg) in &slice.parameter_segments {
            if seg.parameter != *param_id {
                return Err(ChunkSplitError::InvariantViolation {
                    reason: format!("切片 {} 参数映射键 {} 与段内标识不一致", idx, param_id.0),
                });
            }
            if !seg.start_value.is_finite()
                || !seg.end_value.is_finite()
                || !seg.delta_per_sample.is_finite()
            {
                return Err(ChunkSplitError::InvariantViolation {
                    reason: format!("切片 {} 参数 {} 存在非有限采样值", idx, param_id.0),
                });
            }
        }

        cursor = slice.end_frame;
        accumulated_frames = accumulated_frames.saturating_add(slice.frame_count);
    }

    if cursor != plan.config.block_frames || accumulated_frames != plan.config.block_frames {
        return Err(ChunkSplitError::InvariantViolation {
            reason: format!(
                "切片累计覆盖帧数 {} 与音频块总帧数 {} 不一致",
                accumulated_frames, plan.config.block_frames
            ),
        });
    }

    if distributed_midi_count != input_midi_count {
        return Err(ChunkSplitError::InvariantViolation {
            reason: format!(
                "切片分配的音乐接口事件总数 {} 与输入总数 {} 不一致",
                distributed_midi_count, input_midi_count
            ),
        });
    }

    for (param_id, val) in &plan.final_parameter_values {
        if !val.is_finite() {
            return Err(ChunkSplitError::InvariantViolation {
                reason: format!("参数 {} 的块尾终态值非有限数", param_id.0),
            });
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
