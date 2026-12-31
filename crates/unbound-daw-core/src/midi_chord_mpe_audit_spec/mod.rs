use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const PPQ: u64 = 960;
pub const MAX_LEGACY_PPQ: u32 = 9600;
pub const MIN_PITCH_BEND_SEMITONES: f64 = -48.0;
pub const MAX_PITCH_BEND_SEMITONES: f64 = 48.0;
pub const MIN_NORMALIZED_EXPR: f64 = 0.0;
pub const MAX_NORMALIZED_EXPR: f64 = 1.0;
pub const DEFAULT_PITCH_BEND_SEMITONES: f64 = 0.0;
pub const DEFAULT_SLIDE_VALUE: f64 = 0.5;
pub const DEFAULT_PRESSURE_VALUE: f64 = 0.0;
pub const MAX_KEYFRAMES_PER_LANE: usize = 256;
pub const COMPILED_MPE_POINTS: usize = 64;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_TIMING_OFFSET_TICKS: i64 = 480;
pub const MAX_SUPPORTED_TICK: u64 = 1_000_000_000;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const PITCH_CLASS_MASK_LIMIT: u16 = 0x0fff;
const TIME_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowConstraintMode {
    Off,
    HighlightOnly,
    SnapToScale,
    ChordToneFollow,
}

impl FollowConstraintMode {
    pub const fn as_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::HighlightOnly => "仅高亮",
            Self::SnapToScale => "吸附音阶",
            Self::ChordToneFollow => "跟随和弦音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExpressionLaneKind {
    PitchBend,
    Slide,
    Pressure,
}

impl ExpressionLaneKind {
    pub const ALL: [Self; 3] = [Self::PitchBend, Self::Slide, Self::Pressure];

    pub const fn value_bounds(self) -> (f64, f64) {
        match self {
            Self::PitchBend => (MIN_PITCH_BEND_SEMITONES, MAX_PITCH_BEND_SEMITONES),
            Self::Slide | Self::Pressure => (MIN_NORMALIZED_EXPR, MAX_NORMALIZED_EXPR),
        }
    }

    pub const fn default_value(self) -> f64 {
        match self {
            Self::PitchBend => DEFAULT_PITCH_BEND_SEMITONES,
            Self::Slide => DEFAULT_SLIDE_VALUE,
            Self::Pressure => DEFAULT_PRESSURE_VALUE,
        }
    }

    pub const fn as_zh(self) -> &'static str {
        match self {
            Self::PitchBend => "单音俯仰弯音",
            Self::Slide => "纵向滑音",
            Self::Pressure => "单音触后压力",
        }
    }

    pub const fn tag_byte(self) -> u8 {
        match self {
            Self::PitchBend => 1,
            Self::Slide => 2,
            Self::Pressure => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationMode {
    Linear,
    Exponential,
    SCurve,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditIssueKind {
    SegmentOutOfRange,
    SegmentOutOfOrder,
    SegmentOverlap,
    NoteOutOfRange,
    NoteOutOfOrder,
    NoteOverlapSameChannelPitch,
    MpeKeyframeOutOfRange,
    MpeKeyframeOutOfOrder,
    MpeValueOutOfRange,
    MpeLaneOverflow,
    MpeChannelMismatch,
    MpeMissingNote,
    MpeMissingSegment,
    ScalePitchViolation,
    ChordToneViolation,
    QuantizeOffsetExceeded,
    PitchSnapExceeded,
    InvalidMask,
    InvalidPitchBendRange,
}

impl AuditIssueKind {
    pub const fn tag_byte(self) -> u8 {
        match self {
            Self::SegmentOutOfRange => 1,
            Self::SegmentOutOfOrder => 2,
            Self::SegmentOverlap => 3,
            Self::NoteOutOfRange => 4,
            Self::NoteOutOfOrder => 5,
            Self::NoteOverlapSameChannelPitch => 6,
            Self::MpeKeyframeOutOfRange => 7,
            Self::MpeKeyframeOutOfOrder => 8,
            Self::MpeValueOutOfRange => 9,
            Self::MpeLaneOverflow => 10,
            Self::MpeChannelMismatch => 11,
            Self::MpeMissingNote => 12,
            Self::MpeMissingSegment => 13,
            Self::ScalePitchViolation => 14,
            Self::ChordToneViolation => 15,
            Self::QuantizeOffsetExceeded => 16,
            Self::PitchSnapExceeded => 17,
            Self::InvalidMask => 18,
            Self::InvalidPitchBendRange => 19,
        }
    }

    pub const fn as_zh(self) -> &'static str {
        match self {
            Self::SegmentOutOfRange => "和弦轨段落时间或音级超界",
            Self::SegmentOutOfOrder => "和弦轨段落乱序",
            Self::SegmentOverlap => "和弦轨段落重叠",
            Self::NoteOutOfRange => "音符参数或时间超界",
            Self::NoteOutOfOrder => "音符起音时间乱序",
            Self::NoteOverlapSameChannelPitch => "同通道同音高音符重叠",
            Self::MpeKeyframeOutOfRange => "表情关键帧时间或偏移超界",
            Self::MpeKeyframeOutOfOrder => "表情关键帧乱序",
            Self::MpeValueOutOfRange => "表情关键帧数值超界或非有限值",
            Self::MpeLaneOverflow => "表情泳道关键帧数量超限",
            Self::MpeChannelMismatch => "表情通道与所属音符不一致",
            Self::MpeMissingNote => "表情泳道引用了不存在的音符",
            Self::MpeMissingSegment => "音符起音位置缺少和弦轨覆盖",
            Self::ScalePitchViolation => "音符音高不在当前音阶约束内",
            Self::ChordToneViolation => "音符音高不在当前和弦内音中",
            Self::QuantizeOffsetExceeded => "音符量化偏移超出阈值",
            Self::PitchSnapExceeded => "音符音高吸附偏差超出阈值",
            Self::InvalidMask => "和弦或音阶掩码非法",
            Self::InvalidPitchBendRange => "弯音范围配置非法",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    UnsupportedPpq { actual: u64 },
    UnsupportedLegacyPpq { actual: u32 },
    OffsetOutOfRange { raw_tick: i64, limit_ticks: i64 },
    InvalidPolicy { reason: String },
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPpq { actual } => {
                write!(f, "不支持的时间基准 PPQ={}，仅允许 {}", actual, PPQ)
            }
            Self::UnsupportedLegacyPpq { actual } => {
                write!(
                    f,
                    "不支持的历史时间基准 PPQ={}，有效范围为 1..={}",
                    actual, MAX_LEGACY_PPQ
                )
            }
            Self::OffsetOutOfRange {
                raw_tick,
                limit_ticks,
            } => {
                write!(
                    f,
                    "刻值换算溢出或超出范围：原始刻值 {}，参考上限 ±{}",
                    raw_tick, limit_ticks
                )
            }
            Self::InvalidPolicy { reason } => {
                write!(f, "校验策略非法：{}", reason)
            }
        }
    }
}

impl Error for AuditError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackSegment {
    pub segment_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub bass_pc: u8,
    pub chord_mask: u16,
    pub scale_mask: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub quantized_start_tick: u64,
    pub snapped_pitch: u8,
}

impl MidiNoteEvent {
    pub const fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeKeyframe {
    pub time_norm: f64,
    pub tick_offset: u64,
    pub value: f64,
    pub interpolation: InterpolationMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeNoteLaneRecord {
    pub note_id: u64,
    pub channel: u8,
    pub lane: ExpressionLaneKind,
    pub pitch_bend_range_semitones: f64,
    pub keyframes: Vec<MpeKeyframe>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditPolicy {
    pub ppq: u64,
    pub constraint_mode: FollowConstraintMode,
    pub max_timeline_tick: u64,
    pub max_quantize_offset_ticks: u64,
    pub max_pitch_snap_semitones: u8,
    pub max_keyframes_per_lane: usize,
    pub require_sorted_segments: bool,
    pub require_sorted_notes: bool,
    pub detect_note_overlap: bool,
    pub require_mpe_channel_match: bool,
}

impl Default for AuditPolicy {
    fn default() -> Self {
        Self {
            ppq: PPQ,
            constraint_mode: FollowConstraintMode::SnapToScale,
            max_quantize_offset_ticks: MAX_TIMING_OFFSET_TICKS as u64,
            max_timeline_tick: MAX_SUPPORTED_TICK,
            max_pitch_snap_semitones: 2,
            max_keyframes_per_lane: MAX_KEYFRAMES_PER_LANE,
            require_sorted_segments: true,
            require_sorted_notes: true,
            detect_note_overlap: true,
            require_mpe_channel_match: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub kind: AuditIssueKind,
    pub entity_id: u64,
    pub tick: u64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantizeDeviationSummary {
    pub total_notes: usize,
    pub shifted_notes: usize,
    pub max_abs_offset_ticks: u64,
    pub sum_abs_offset_ticks: u128,
    pub mean_abs_offset_ticks: f64,
    pub histogram_by_bucket: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchSnapSummary {
    pub total_notes: usize,
    pub snapped_notes: usize,
    pub max_abs_semitones: u8,
    pub sum_abs_semitones: u64,
    pub mean_abs_semitones: f64,
    pub distribution_by_delta: BTreeMap<i16, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneAuditStats {
    pub lane_count: usize,
    pub keyframe_count: usize,
    pub out_of_range_values: usize,
    pub out_of_order_keyframes: usize,
    pub overflow_lanes: usize,
    pub has_finite_sample: bool,
    pub min_value: f64,
    pub max_value: f64,
}

impl Default for LaneAuditStats {
    fn default() -> Self {
        Self {
            lane_count: 0,
            keyframe_count: 0,
            out_of_range_values: 0,
            out_of_order_keyframes: 0,
            overflow_lanes: 0,
            has_finite_sample: false,
            min_value: 0.0,
            max_value: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditBatchReport {
    pub ppq: u64,
    pub constraint_mode: FollowConstraintMode,
    pub segment_count: usize,
    pub note_count: usize,
    pub mpe_lane_count: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub findings: Vec<AuditFinding>,
    pub findings_by_kind: BTreeMap<AuditIssueKind, usize>,
    pub per_segment_note_counts: BTreeMap<u64, usize>,
    pub per_lane_stats: BTreeMap<ExpressionLaneKind, LaneAuditStats>,
    pub per_note_mpe_counts: BTreeMap<u64, BTreeMap<ExpressionLaneKind, usize>>,
    pub quantize_summary: QuantizeDeviationSummary,
    pub pitch_snap_summary: PitchSnapSummary,
    pub digest_fnv1a64: u64,
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, AuditError> {
    if source_ppq == 0 || source_ppq > MAX_LEGACY_PPQ {
        return Err(AuditError::UnsupportedLegacyPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| AuditError::OffsetOutOfRange {
        raw_tick,
        limit_ticks: MAX_TIMING_OFFSET_TICKS,
    })
}

pub fn lookup_active_segment(
    segments: &[ChordTrackSegment],
    tick: u64,
) -> Option<&ChordTrackSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn pitch_class_allowed(
    segment: &ChordTrackSegment,
    midi_note: u8,
    mode: FollowConstraintMode,
) -> bool {
    let pc = midi_note % 12;
    let bit = 1_u16 << pc;
    match mode {
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => true,
        FollowConstraintMode::SnapToScale => (segment.scale_mask & bit) != 0,
        FollowConstraintMode::ChordToneFollow => (segment.chord_mask & bit) != 0,
    }
}

pub fn compute_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn feed_u8(hash: &mut u64, value: u8) {
    *hash ^= u64::from(value);
    *hash = hash.wrapping_mul(FNV1A_64_PRIME);
}

fn feed_str(hash: &mut u64, value: &str) {
    feed_u64(hash, value.len() as u64);
    for byte in value.as_bytes() {
        feed_u8(hash, *byte);
    }
}

fn feed_f64_bits(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    feed_u64(hash, normalized.to_bits());
}

fn compute_report_digest(report: &AuditBatchReport) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    feed_u64(&mut hash, report.ppq);
    feed_str(&mut hash, report.constraint_mode.as_zh());
    feed_u64(&mut hash, report.segment_count as u64);
    feed_u64(&mut hash, report.note_count as u64);
    feed_u64(&mut hash, report.mpe_lane_count as u64);
    feed_u64(&mut hash, report.error_count as u64);
    feed_u64(&mut hash, report.warning_count as u64);
    feed_u64(&mut hash, report.info_count as u64);
    for finding in &report.findings {
        let sev = match finding.severity {
            AuditSeverity::Info => 1_u8,
            AuditSeverity::Warning => 2_u8,
            AuditSeverity::Error => 3_u8,
        };
        feed_u8(&mut hash, sev);
        feed_u8(&mut hash, finding.kind.tag_byte());
        feed_u64(&mut hash, finding.entity_id);
        feed_u64(&mut hash, finding.tick);
        feed_str(&mut hash, &finding.message);
    }
    for (kind, count) in &report.findings_by_kind {
        feed_u8(&mut hash, kind.tag_byte());
        feed_u64(&mut hash, *count as u64);
    }
    for (seg_id, count) in &report.per_segment_note_counts {
        feed_u64(&mut hash, *seg_id);
        feed_u64(&mut hash, *count as u64);
    }
    for (lane, stats) in &report.per_lane_stats {
        feed_u8(&mut hash, lane.tag_byte());
        feed_u64(&mut hash, stats.lane_count as u64);
        feed_u64(&mut hash, stats.keyframe_count as u64);
        feed_u64(&mut hash, stats.out_of_range_values as u64);
        feed_u64(&mut hash, stats.out_of_order_keyframes as u64);
        feed_u64(&mut hash, stats.overflow_lanes as u64);
        feed_u8(&mut hash, u8::from(stats.has_finite_sample));
        feed_f64_bits(&mut hash, stats.min_value);
        feed_f64_bits(&mut hash, stats.max_value);
    }
    for (note_id, lane_map) in &report.per_note_mpe_counts {
        feed_u64(&mut hash, *note_id);
        for (lane, count) in lane_map {
            feed_u8(&mut hash, lane.tag_byte());
            feed_u64(&mut hash, *count as u64);
        }
    }
    feed_u64(&mut hash, report.quantize_summary.max_abs_offset_ticks);
    feed_u64(&mut hash, report.quantize_summary.shifted_notes as u64);
    for (bucket, count) in &report.quantize_summary.histogram_by_bucket {
        feed_str(&mut hash, bucket);
        feed_u64(&mut hash, *count as u64);
    }
    feed_u8(&mut hash, report.pitch_snap_summary.max_abs_semitones);
    feed_u64(&mut hash, report.pitch_snap_summary.snapped_notes as u64);
    for (delta, count) in &report.pitch_snap_summary.distribution_by_delta {
        feed_u64(&mut hash, (*delta as i64) as u64);
        feed_u64(&mut hash, *count as u64);
    }
    hash
}

fn push_finding(
    findings: &mut Vec<AuditFinding>,
    findings_by_kind: &mut BTreeMap<AuditIssueKind, usize>,
    severity: AuditSeverity,
    kind: AuditIssueKind,
    entity_id: u64,
    tick: u64,
    message: String,
) {
    *findings_by_kind.entry(kind).or_insert(0) += 1;
    findings.push(AuditFinding {
        severity,
        kind,
        entity_id,
        tick,
        message,
    });
}

fn quantize_bucket_label(abs_offset: u64) -> &'static str {
    if abs_offset == 0 {
        "0_刻"
    } else if abs_offset <= 60 {
        "1_60_刻"
    } else if abs_offset <= 120 {
        "61_120_刻"
    } else if abs_offset <= 240 {
        "121_240_刻"
    } else if abs_offset <= 480 {
        "241_480_刻"
    } else {
        "超过480刻"
    }
}

fn validate_policy(policy: &AuditPolicy) -> Result<(), AuditError> {
    if policy.ppq != PPQ {
        return Err(AuditError::UnsupportedPpq { actual: policy.ppq });
    }
    if policy.max_timeline_tick == 0 {
        return Err(AuditError::InvalidPolicy {
            reason: "最大时间轴刻值必须大于 0".to_string(),
        });
    }
    if policy.max_keyframes_per_lane == 0 || policy.max_keyframes_per_lane > MAX_KEYFRAMES_PER_LANE
    {
        return Err(AuditError::InvalidPolicy {
            reason: format!("单泳道关键帧上限必须在 1..={} 之间", MAX_KEYFRAMES_PER_LANE),
        });
    }
    Ok(())
}

fn audit_segments(
    segments: &[ChordTrackSegment],
    policy: &AuditPolicy,
    findings: &mut Vec<AuditFinding>,
    findings_by_kind: &mut BTreeMap<AuditIssueKind, usize>,
) -> Vec<ChordTrackSegment> {
    let mut prev_start: Option<u64> = None;
    let mut sorted_segments = Vec::with_capacity(segments.len());

    for seg in segments {
        if seg.start_tick >= seg.end_tick || seg.end_tick > policy.max_timeline_tick {
            push_finding(
                findings,
                findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::SegmentOutOfRange,
                seg.segment_id,
                seg.start_tick,
                format!(
                    "和弦轨段落 {}（{}）区间 {}..{} 非法或超出上限 {}",
                    seg.segment_id,
                    seg.label,
                    seg.start_tick,
                    seg.end_tick,
                    policy.max_timeline_tick
                ),
            );
        }
        if seg.root_pc > 11 || seg.bass_pc > 11 {
            push_finding(
                findings,
                findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::SegmentOutOfRange,
                seg.segment_id,
                seg.start_tick,
                format!(
                    "和弦轨段落 {} 根音 {} 或低音 {} 超出 0..=11 范围",
                    seg.segment_id, seg.root_pc, seg.bass_pc
                ),
            );
        }
        if seg.chord_mask == 0
            || seg.scale_mask == 0
            || (seg.chord_mask & !PITCH_CLASS_MASK_LIMIT) != 0
            || (seg.scale_mask & !PITCH_CLASS_MASK_LIMIT) != 0
        {
            push_finding(
                findings,
                findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::InvalidMask,
                seg.segment_id,
                seg.start_tick,
                format!(
                    "和弦轨段落 {} 掩码非法：和弦掩码={:#x}，音阶掩码={:#x}",
                    seg.segment_id, seg.chord_mask, seg.scale_mask
                ),
            );
        }
        if policy.require_sorted_segments
            && let Some(prev) = prev_start
            && seg.start_tick < prev
        {
            push_finding(
                findings,
                findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::SegmentOutOfOrder,
                seg.segment_id,
                seg.start_tick,
                format!(
                    "和弦轨段落 {} 起点 {} 早于前一段落起点 {}",
                    seg.segment_id, seg.start_tick, prev
                ),
            );
        }
        prev_start = Some(seg.start_tick);
        sorted_segments.push(seg.clone());
    }

    sorted_segments.sort_by_key(|seg| (seg.start_tick, seg.end_tick, seg.segment_id));
    let mut prev_end: Option<(u64, u64)> = None;
    for seg in &sorted_segments {
        if let Some((last_end, last_id)) = prev_end
            && seg.start_tick < last_end
        {
            push_finding(
                findings,
                findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::SegmentOverlap,
                seg.segment_id,
                seg.start_tick,
                format!(
                    "和弦轨段落 {}（起点 {}）与段落 {}（终点 {}）重叠",
                    seg.segment_id, seg.start_tick, last_id, last_end
                ),
            );
        }
        prev_end = Some((seg.end_tick, seg.segment_id));
    }

    sorted_segments
}

fn find_active_segment_linear<'a>(
    sorted_segments: &'a [ChordTrackSegment],
    tick: u64,
) -> Option<&'a ChordTrackSegment> {
    sorted_segments
        .iter()
        .find(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn audit_chord_mpe_batch(
    segments: &[ChordTrackSegment],
    notes: &[MidiNoteEvent],
    mpe_lanes: &[MpeNoteLaneRecord],
    policy: &AuditPolicy,
) -> Result<AuditBatchReport, AuditError> {
    validate_policy(policy)?;

    let mut findings: Vec<AuditFinding> = Vec::new();
    let mut findings_by_kind: BTreeMap<AuditIssueKind, usize> = BTreeMap::new();
    let mut per_segment_note_counts: BTreeMap<u64, usize> = BTreeMap::new();
    let mut per_lane_stats: BTreeMap<ExpressionLaneKind, LaneAuditStats> = BTreeMap::new();
    let mut per_note_mpe_counts: BTreeMap<u64, BTreeMap<ExpressionLaneKind, usize>> =
        BTreeMap::new();
    let mut quantize_histogram: BTreeMap<String, usize> = BTreeMap::new();
    let mut pitch_snap_dist: BTreeMap<i16, usize> = BTreeMap::new();

    for lane in ExpressionLaneKind::ALL {
        per_lane_stats.insert(lane, LaneAuditStats::default());
    }

    let sorted_segments = audit_segments(segments, policy, &mut findings, &mut findings_by_kind);
    for seg in &sorted_segments {
        per_segment_note_counts.entry(seg.segment_id).or_insert(0);
    }

    let mut note_lookup: BTreeMap<u64, &MidiNoteEvent> = BTreeMap::new();
    let mut active_end_by_ch_pitch: BTreeMap<(u8, u8), (u64, u64)> = BTreeMap::new();
    let mut prev_note_start: Option<u64> = None;

    let mut shifted_notes = 0_usize;
    let mut max_abs_offset = 0_u64;
    let mut sum_abs_offset = 0_u128;

    let mut snapped_notes = 0_usize;
    let mut max_abs_snap = 0_u8;
    let mut sum_abs_snap = 0_u64;

    for note in notes {
        note_lookup.insert(note.note_id, note);
        let end_tick = note.end_tick();

        if note.channel > MAX_MIDI_CHANNEL
            || note.pitch > MAX_MIDI_NOTE
            || note.snapped_pitch > MAX_MIDI_NOTE
            || note.velocity > MAX_MIDI_VELOCITY
            || note.duration_ticks == 0
            || end_tick > policy.max_timeline_tick
        {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::NoteOutOfRange,
                note.note_id,
                note.start_tick,
                format!(
                    "音符 {} 参数超界：通道={}，音高={}，吸附音高={}，力度={}，起止={}..{}",
                    note.note_id,
                    note.channel,
                    note.pitch,
                    note.snapped_pitch,
                    note.velocity,
                    note.start_tick,
                    end_tick
                ),
            );
        }

        if policy.require_sorted_notes
            && let Some(prev) = prev_note_start
            && note.start_tick < prev
        {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Warning,
                AuditIssueKind::NoteOutOfOrder,
                note.note_id,
                note.start_tick,
                format!(
                    "音符 {} 起音刻 {} 早于上一音符起音刻 {}",
                    note.note_id, note.start_tick, prev
                ),
            );
        }
        prev_note_start = Some(note.start_tick);

        if policy.detect_note_overlap {
            let key = (note.channel, note.pitch);
            if let Some((last_end, last_id)) = active_end_by_ch_pitch.get(&key)
                && note.start_tick < *last_end
            {
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Warning,
                    AuditIssueKind::NoteOverlapSameChannelPitch,
                    note.note_id,
                    note.start_tick,
                    format!(
                        "通道 {} 音高 {} 上音符 {}（起音 {}）与音符 {}（结束 {}）重叠",
                        note.channel, note.pitch, note.note_id, note.start_tick, last_id, last_end
                    ),
                );
            }
            active_end_by_ch_pitch.insert(key, (end_tick, note.note_id));
        }

        let abs_offset = note.start_tick.abs_diff(note.quantized_start_tick);
        if abs_offset > 0 {
            shifted_notes += 1;
        }
        if abs_offset > max_abs_offset {
            max_abs_offset = abs_offset;
        }
        sum_abs_offset += u128::from(abs_offset);
        *quantize_histogram
            .entry(quantize_bucket_label(abs_offset).to_string())
            .or_insert(0) += 1;

        if abs_offset > policy.max_quantize_offset_ticks {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Warning,
                AuditIssueKind::QuantizeOffsetExceeded,
                note.note_id,
                note.start_tick,
                format!(
                    "音符 {} 量化偏移 {} 刻超过阈值 {} 刻",
                    note.note_id, abs_offset, policy.max_quantize_offset_ticks
                ),
            );
        }

        let snap_delta = i16::from(note.snapped_pitch) - i16::from(note.pitch);
        let abs_snap = note.snapped_pitch.abs_diff(note.pitch);
        if abs_snap > 0 {
            snapped_notes += 1;
        }
        if abs_snap > max_abs_snap {
            max_abs_snap = abs_snap;
        }
        sum_abs_snap += u64::from(abs_snap);
        *pitch_snap_dist.entry(snap_delta).or_insert(0) += 1;

        if abs_snap > policy.max_pitch_snap_semitones {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Warning,
                AuditIssueKind::PitchSnapExceeded,
                note.note_id,
                note.start_tick,
                format!(
                    "音符 {} 音高吸附偏差 {} 半音超过阈值 {} 半音",
                    note.note_id, abs_snap, policy.max_pitch_snap_semitones
                ),
            );
        }

        let active_seg = lookup_active_segment(&sorted_segments, note.start_tick)
            .or_else(|| find_active_segment_linear(&sorted_segments, note.start_tick));

        if let Some(seg) = active_seg {
            *per_segment_note_counts.entry(seg.segment_id).or_insert(0) += 1;
            if !pitch_class_allowed(seg, note.snapped_pitch, policy.constraint_mode) {
                let kind = match policy.constraint_mode {
                    FollowConstraintMode::ChordToneFollow => AuditIssueKind::ChordToneViolation,
                    _ => AuditIssueKind::ScalePitchViolation,
                };
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Error,
                    kind,
                    note.note_id,
                    note.start_tick,
                    format!(
                        "音符 {} 吸附音高 {}（音级 {}）违反段落 {}（{}）的{}约束",
                        note.note_id,
                        note.snapped_pitch,
                        note.snapped_pitch % 12,
                        seg.segment_id,
                        seg.label,
                        policy.constraint_mode.as_zh()
                    ),
                );
            }
        } else {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Info,
                AuditIssueKind::MpeMissingSegment,
                note.note_id,
                note.start_tick,
                format!(
                    "音符 {} 起音刻 {} 未被任何和弦轨段落覆盖",
                    note.note_id, note.start_tick
                ),
            );
        }
    }

    let mut seen_note_lanes: BTreeSet<(u64, ExpressionLaneKind)> = BTreeSet::new();
    for record in mpe_lanes {
        let stats = per_lane_stats.entry(record.lane).or_default();
        stats.lane_count += 1;
        stats.keyframe_count += record.keyframes.len();

        let note_entry = per_note_mpe_counts.entry(record.note_id).or_default();
        *note_entry.entry(record.lane).or_insert(0) += record.keyframes.len();

        if record.channel > MAX_MIDI_CHANNEL {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::MpeChannelMismatch,
                record.note_id,
                0,
                format!(
                    "音符 {} 的{}泳道通道 {} 超出 0..={} 范围",
                    record.note_id,
                    record.lane.as_zh(),
                    record.channel,
                    MAX_MIDI_CHANNEL
                ),
            );
        }

        if record.lane == ExpressionLaneKind::PitchBend
            && (!record.pitch_bend_range_semitones.is_finite()
                || record.pitch_bend_range_semitones <= 0.0
                || record.pitch_bend_range_semitones > MAX_PITCH_BEND_SEMITONES)
        {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::InvalidPitchBendRange,
                record.note_id,
                0,
                format!(
                    "音符 {} 的俯仰弯音范围 {} 非法，应位于 (0, {}] 半音内",
                    record.note_id, record.pitch_bend_range_semitones, MAX_PITCH_BEND_SEMITONES
                ),
            );
        }

        let note_ref = note_lookup.get(&record.note_id).copied();
        let note_duration = note_ref.map_or(policy.max_timeline_tick, |n| n.duration_ticks);
        let note_start = note_ref.map_or(0, |n| n.start_tick);

        if let Some(n) = note_ref {
            if policy.require_mpe_channel_match && n.channel != record.channel {
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Error,
                    AuditIssueKind::MpeChannelMismatch,
                    record.note_id,
                    n.start_tick,
                    format!(
                        "音符 {} 的{}泳道通道 {} 与音符通道 {} 不一致",
                        record.note_id,
                        record.lane.as_zh(),
                        record.channel,
                        n.channel
                    ),
                );
            }
        } else {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::MpeMissingNote,
                record.note_id,
                0,
                format!(
                    "{}泳道引用了不存在的音符标识 {}",
                    record.lane.as_zh(),
                    record.note_id
                ),
            );
        }

        if !seen_note_lanes.insert((record.note_id, record.lane)) {
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Warning,
                AuditIssueKind::MpeLaneOverflow,
                record.note_id,
                note_start,
                format!(
                    "音符 {} 存在重复的{}泳道记录",
                    record.note_id,
                    record.lane.as_zh()
                ),
            );
        }

        if record.keyframes.len() > policy.max_keyframes_per_lane {
            stats.overflow_lanes += 1;
            push_finding(
                &mut findings,
                &mut findings_by_kind,
                AuditSeverity::Error,
                AuditIssueKind::MpeLaneOverflow,
                record.note_id,
                note_start,
                format!(
                    "音符 {} 的{}泳道关键帧数量 {} 超过上限 {}",
                    record.note_id,
                    record.lane.as_zh(),
                    record.keyframes.len(),
                    policy.max_keyframes_per_lane
                ),
            );
        }

        let (min_bound, max_bound) = match record.lane {
            ExpressionLaneKind::PitchBend
                if record.pitch_bend_range_semitones.is_finite()
                    && record.pitch_bend_range_semitones > 0.0 =>
            {
                let limit = record
                    .pitch_bend_range_semitones
                    .min(MAX_PITCH_BEND_SEMITONES);
                (-limit, limit)
            }
            other => other.value_bounds(),
        };

        let mut prev_time: Option<f64> = None;
        let mut prev_tick_offset: Option<u64> = None;

        for (idx, kf) in record.keyframes.iter().enumerate() {
            if !kf.time_norm.is_finite()
                || kf.time_norm < 0.0
                || kf.time_norm > 1.0
                || kf.tick_offset > note_duration
            {
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Error,
                    AuditIssueKind::MpeKeyframeOutOfRange,
                    record.note_id,
                    note_start.saturating_add(kf.tick_offset),
                    format!(
                        "音符 {} {}泳道第 {} 个关键帧时间 {} 或偏移 {} 刻超出范围 0..={}",
                        record.note_id,
                        record.lane.as_zh(),
                        idx,
                        kf.time_norm,
                        kf.tick_offset,
                        note_duration
                    ),
                );
            }

            if kf.time_norm.is_finite() {
                if let Some(prev_t) = prev_time
                    && kf.time_norm + TIME_EPSILON < prev_t
                {
                    stats.out_of_order_keyframes += 1;
                    push_finding(
                        &mut findings,
                        &mut findings_by_kind,
                        AuditSeverity::Error,
                        AuditIssueKind::MpeKeyframeOutOfOrder,
                        record.note_id,
                        note_start.saturating_add(kf.tick_offset),
                        format!(
                            "音符 {} {}泳道第 {} 个关键帧归一化时间 {} 早于前一点 {}",
                            record.note_id,
                            record.lane.as_zh(),
                            idx,
                            kf.time_norm,
                            prev_t
                        ),
                    );
                }
                prev_time = Some(kf.time_norm);
            }

            if let Some(prev_off) = prev_tick_offset
                && kf.tick_offset < prev_off
            {
                stats.out_of_order_keyframes += 1;
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Error,
                    AuditIssueKind::MpeKeyframeOutOfOrder,
                    record.note_id,
                    note_start.saturating_add(kf.tick_offset),
                    format!(
                        "音符 {} {}泳道第 {} 个关键帧刻偏移 {} 早于前一点 {}",
                        record.note_id,
                        record.lane.as_zh(),
                        idx,
                        kf.tick_offset,
                        prev_off
                    ),
                );
            }
            prev_tick_offset = Some(kf.tick_offset);

            if !kf.value.is_finite() || kf.value < min_bound || kf.value > max_bound {
                stats.out_of_range_values += 1;
                push_finding(
                    &mut findings,
                    &mut findings_by_kind,
                    AuditSeverity::Error,
                    AuditIssueKind::MpeValueOutOfRange,
                    record.note_id,
                    note_start.saturating_add(kf.tick_offset),
                    format!(
                        "音符 {} {}泳道第 {} 个关键帧值 {} 超出 [{}, {}]",
                        record.note_id,
                        record.lane.as_zh(),
                        idx,
                        kf.value,
                        min_bound,
                        max_bound
                    ),
                );
            } else if !stats.has_finite_sample {
                stats.has_finite_sample = true;
                stats.min_value = kf.value;
                stats.max_value = kf.value;
            } else {
                if kf.value < stats.min_value {
                    stats.min_value = kf.value;
                }
                if kf.value > stats.max_value {
                    stats.max_value = kf.value;
                }
            }
        }
    }

    let mut error_count = 0_usize;
    let mut warning_count = 0_usize;
    let mut info_count = 0_usize;
    for finding in &findings {
        match finding.severity {
            AuditSeverity::Error => error_count += 1,
            AuditSeverity::Warning => warning_count += 1,
            AuditSeverity::Info => info_count += 1,
        }
    }

    let note_count = notes.len();
    let mean_abs_offset_ticks = if note_count == 0 {
        0.0
    } else {
        sum_abs_offset as f64 / note_count as f64
    };
    let mean_abs_semitones = if note_count == 0 {
        0.0
    } else {
        sum_abs_snap as f64 / note_count as f64
    };

    let mut report = AuditBatchReport {
        ppq: policy.ppq,
        constraint_mode: policy.constraint_mode,
        segment_count: segments.len(),
        note_count,
        mpe_lane_count: mpe_lanes.len(),
        error_count,
        warning_count,
        info_count,
        findings,
        findings_by_kind,
        per_segment_note_counts,
        per_lane_stats,
        per_note_mpe_counts,
        quantize_summary: QuantizeDeviationSummary {
            total_notes: note_count,
            shifted_notes,
            max_abs_offset_ticks: max_abs_offset,
            sum_abs_offset_ticks: sum_abs_offset,
            mean_abs_offset_ticks,
            histogram_by_bucket: quantize_histogram,
        },
        pitch_snap_summary: PitchSnapSummary {
            total_notes: note_count,
            snapped_notes,
            max_abs_semitones: max_abs_snap,
            sum_abs_semitones: sum_abs_snap,
            mean_abs_semitones,
            distribution_by_delta: pitch_snap_dist,
        },
        digest_fnv1a64: 0,
    };
    report.digest_fnv1a64 = compute_report_digest(&report);
    Ok(report)
}

#[cfg(test)]
mod tests;
