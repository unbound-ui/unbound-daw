use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct WarpAnchor {
    pub anchor_id: String,
    pub source_frame: u64,
    pub target_beat: f64,
    pub label: Option<String>,
    pub confidence: Option<f64>,
    pub locked: bool,
}

impl WarpAnchor {
    pub fn new(anchor_id: impl Into<String>, source_frame: u64, target_beat: f64) -> Self {
        Self {
            anchor_id: anchor_id.into(),
            source_frame,
            target_beat,
            label: None,
            confidence: None,
            locked: false,
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_confidence(mut self, confidence: f64) -> Self {
        self.confidence = Some(confidence);
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpRatioPolicy {
    pub sample_rate_hz: u32,
    pub bpm: f64,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub max_adjacent_ratio_jump: Option<f64>,
    pub min_anchors: usize,
    pub require_origin_anchor: bool,
    pub clip_length_frames: Option<u64>,
}

impl WarpRatioPolicy {
    pub fn standard_default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            bpm: 120.0,
            min_ratio: 0.25,
            max_ratio: 4.0,
            max_adjacent_ratio_jump: None,
            min_anchors: 2,
            require_origin_anchor: false,
            clip_length_frames: None,
        }
    }

    pub fn validate(&self) -> Result<(), AnchorSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "采样率必须大于 0 Hz",
            ));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "速度（BPM）必须为大于 0 的有限数值",
            ));
        }
        if !self.min_ratio.is_finite() || self.min_ratio <= 0.0 {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "局部变速比下限必须为大于 0 的有限数值",
            ));
        }
        if !self.max_ratio.is_finite() || self.max_ratio < self.min_ratio {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "局部变速比上限必须为有限数值且不小于下限",
            ));
        }
        if let Some(max_jump) = self.max_adjacent_ratio_jump
            && (!max_jump.is_finite() || max_jump < 1.0)
        {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "相邻区间变速比跳变上限必须为不小于 1.0 的有限数值",
            ));
        }
        if self.min_anchors < 2 {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "最少瞬态锚点数量不得小于 2",
            ));
        }
        if let Some(len) = self.clip_length_frames
            && len == 0
        {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::InvalidPolicy,
                None,
                None,
                "音频片段长度帧数必须大于 0",
            ));
        }
        Ok(())
    }

    fn frames_to_seconds(&self, frames: u64) -> f64 {
        frames as f64 / f64::from(self.sample_rate_hz)
    }

    fn beats_to_seconds(&self, beats: f64) -> f64 {
        beats * 60.0 / self.bpm
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorViolationCode {
    InvalidPolicy,
    InsufficientAnchors,
    EmptyAnchorId,
    DuplicateAnchorId,
    NonFiniteTargetBeat,
    NegativeTargetBeat,
    InvalidConfidence,
    SourceFrameOutOfBounds,
    MissingOriginAnchor,
    SourceFrameNotStrictlyIncreasing,
    TargetBeatNotStrictlyIncreasing,
    LocalRatioBelowMin,
    LocalRatioAboveMax,
    AdjacentRatioJumpExceeded,
    MappingInputInvalid,
    MappingOutOfRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorSpecError {
    pub code: AnchorViolationCode,
    pub anchor_index: Option<usize>,
    pub segment_index: Option<usize>,
    pub message_zh: String,
}

impl AnchorSpecError {
    pub fn new(
        code: AnchorViolationCode,
        anchor_index: Option<usize>,
        segment_index: Option<usize>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            code,
            anchor_index,
            segment_index,
            message_zh: message_zh.into(),
        }
    }
}

impl fmt::Display for AnchorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh)
    }
}

impl std::error::Error for AnchorSpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpSegment {
    pub segment_index: usize,
    pub start_anchor_id: String,
    pub end_anchor_id: String,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub target_start_beat: f64,
    pub target_end_beat: f64,
    pub source_duration_sec: f64,
    pub target_duration_sec: f64,
    pub local_speed_ratio: f64,
    pub stretch_factor: f64,
    pub ratio_jump_from_prev: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MappingResult {
    pub segment_index: usize,
    pub normalized_t: f64,
    pub local_speed_ratio: f64,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WarpMapSummary {
    pub anchor_count: usize,
    pub segment_count: usize,
    pub locked_anchor_count: usize,
    pub total_source_frames: u64,
    pub total_target_beats: f64,
    pub min_local_ratio: f64,
    pub max_local_ratio: f64,
    pub mean_local_ratio: f64,
    pub max_adjacent_ratio_jump: f64,
    pub segment_ratio_histogram: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedWarpMap {
    policy: WarpRatioPolicy,
    anchors: Vec<WarpAnchor>,
    segments: Vec<WarpSegment>,
    index_by_id: BTreeMap<String, usize>,
    locked_ids: BTreeSet<String>,
}

pub fn validate_warp_anchors(
    anchors: &[WarpAnchor],
    policy: &WarpRatioPolicy,
) -> Result<ValidatedWarpMap, Vec<AnchorSpecError>> {
    let mut errors = Vec::new();
    if let Err(err) = policy.validate() {
        errors.push(err);
        return Err(errors);
    }

    if anchors.len() < policy.min_anchors {
        errors.push(AnchorSpecError::new(
            AnchorViolationCode::InsufficientAnchors,
            None,
            None,
            format!(
                "瞬态锚点数量不足：当前 {} 个，至少需要 {} 个",
                anchors.len(),
                policy.min_anchors
            ),
        ));
    }

    let mut index_by_id = BTreeMap::new();
    let mut locked_ids = BTreeSet::new();

    for (idx, anchor) in anchors.iter().enumerate() {
        let trimmed_id = anchor.anchor_id.trim();
        if trimmed_id.is_empty() {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::EmptyAnchorId,
                Some(idx),
                None,
                format!("第 {} 个瞬态锚点标识为空", idx + 1),
            ));
        } else if index_by_id.contains_key(trimmed_id) {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::DuplicateAnchorId,
                Some(idx),
                None,
                format!("第 {} 个瞬态锚点标识重复：{}", idx + 1, trimmed_id),
            ));
        } else {
            index_by_id.insert(trimmed_id.to_owned(), idx);
        }

        if anchor.locked && !trimmed_id.is_empty() {
            locked_ids.insert(trimmed_id.to_owned());
        }

        if !anchor.target_beat.is_finite() {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::NonFiniteTargetBeat,
                Some(idx),
                None,
                format!("第 {} 个瞬态锚点的目标拍点不是有限数值", idx + 1),
            ));
        } else if anchor.target_beat < 0.0 {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::NegativeTargetBeat,
                Some(idx),
                None,
                format!(
                    "第 {} 个瞬态锚点的目标拍点不得为负数：{}",
                    idx + 1,
                    anchor.target_beat
                ),
            ));
        }

        if let Some(conf) = anchor.confidence
            && (!conf.is_finite() || !(0.0..=1.0).contains(&conf))
        {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::InvalidConfidence,
                Some(idx),
                None,
                format!(
                    "第 {} 个瞬态锚点置信度超出 [0.0, 1.0] 范围：{}",
                    idx + 1,
                    conf
                ),
            ));
        }

        if let Some(clip_len) = policy.clip_length_frames
            && anchor.source_frame > clip_len
        {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::SourceFrameOutOfBounds,
                Some(idx),
                None,
                format!(
                    "第 {} 个瞬态锚点源采样帧 {} 超出片段总长度 {}",
                    idx + 1,
                    anchor.source_frame,
                    clip_len
                ),
            ));
        }
    }

    if policy.require_origin_anchor
        && let Some(first) = anchors.first()
        && (first.source_frame != 0 || first.target_beat != 0.0)
    {
        errors.push(AnchorSpecError::new(
            AnchorViolationCode::MissingOriginAnchor,
            Some(0),
            None,
            "首锚点必须位于源采样帧 0 且目标拍点 0.0 的原点位置",
        ));
    }

    let mut segments = Vec::with_capacity(anchors.len().saturating_sub(1));
    let mut prev_ratio: Option<f64> = None;

    for seg_idx in 0..anchors.len().saturating_sub(1) {
        let start = &anchors[seg_idx];
        let end = &anchors[seg_idx + 1];

        let src_ok = end.source_frame > start.source_frame;
        if !src_ok {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::SourceFrameNotStrictlyIncreasing,
                Some(seg_idx + 1),
                Some(seg_idx),
                format!(
                    "第 {} 段源采样帧未严格递增：{} -> {}",
                    seg_idx + 1,
                    start.source_frame,
                    end.source_frame
                ),
            ));
        }

        let beat_finite = start.target_beat.is_finite() && end.target_beat.is_finite();
        let beat_ok = beat_finite && end.target_beat > start.target_beat;
        if beat_finite && !beat_ok {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::TargetBeatNotStrictlyIncreasing,
                Some(seg_idx + 1),
                Some(seg_idx),
                format!(
                    "第 {} 段目标拍点未严格递增：{} -> {}",
                    seg_idx + 1,
                    start.target_beat,
                    end.target_beat
                ),
            ));
        }

        if !src_ok || !beat_ok {
            prev_ratio = None;
            continue;
        }

        let src_frames_delta = end.source_frame - start.source_frame;
        let beat_delta = end.target_beat - start.target_beat;
        let source_duration_sec = policy.frames_to_seconds(src_frames_delta);
        let target_duration_sec = policy.beats_to_seconds(beat_delta);

        if target_duration_sec <= 0.0 || !target_duration_sec.is_finite() {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::TargetBeatNotStrictlyIncreasing,
                Some(seg_idx + 1),
                Some(seg_idx),
                format!("第 {} 段目标时长无效，无法计算局部变速比", seg_idx + 1),
            ));
            prev_ratio = None;
            continue;
        }

        let local_speed_ratio = source_duration_sec / target_duration_sec;
        let stretch_factor = target_duration_sec / source_duration_sec;

        if !local_speed_ratio.is_finite() || local_speed_ratio < policy.min_ratio {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::LocalRatioBelowMin,
                None,
                Some(seg_idx),
                format!(
                    "第 {} 段局部变速比 {:.4}x 低于下限 {:.4}x",
                    seg_idx + 1,
                    local_speed_ratio,
                    policy.min_ratio
                ),
            ));
        }
        if !local_speed_ratio.is_finite() || local_speed_ratio > policy.max_ratio {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::LocalRatioAboveMax,
                None,
                Some(seg_idx),
                format!(
                    "第 {} 段局部变速比 {:.4}x 高于上限 {:.4}x",
                    seg_idx + 1,
                    local_speed_ratio,
                    policy.max_ratio
                ),
            ));
        }

        let ratio_jump_from_prev = prev_ratio.map(|prev| {
            if local_speed_ratio >= prev {
                local_speed_ratio / prev
            } else {
                prev / local_speed_ratio
            }
        });

        if let (Some(max_jump), Some(jump)) = (policy.max_adjacent_ratio_jump, ratio_jump_from_prev)
            && jump > max_jump
        {
            errors.push(AnchorSpecError::new(
                AnchorViolationCode::AdjacentRatioJumpExceeded,
                None,
                Some(seg_idx),
                format!(
                    "第 {} 段与上一段的变速比跳变倍率 {:.4}x 超过上限 {:.4}x",
                    seg_idx + 1,
                    jump,
                    max_jump
                ),
            ));
        }

        prev_ratio = Some(local_speed_ratio);

        segments.push(WarpSegment {
            segment_index: seg_idx,
            start_anchor_id: start.anchor_id.trim().to_owned(),
            end_anchor_id: end.anchor_id.trim().to_owned(),
            source_start_frame: start.source_frame,
            source_end_frame: end.source_frame,
            target_start_beat: start.target_beat,
            target_end_beat: end.target_beat,
            source_duration_sec,
            target_duration_sec,
            local_speed_ratio,
            stretch_factor,
            ratio_jump_from_prev,
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(ValidatedWarpMap {
        policy: policy.clone(),
        anchors: anchors.to_vec(),
        segments,
        index_by_id,
        locked_ids,
    })
}

impl ValidatedWarpMap {
    pub fn policy(&self) -> &WarpRatioPolicy {
        &self.policy
    }

    pub fn anchors(&self) -> &[WarpAnchor] {
        &self.anchors
    }

    pub fn segments(&self) -> &[WarpSegment] {
        &self.segments
    }

    pub fn anchor_by_id(&self, anchor_id: &str) -> Option<&WarpAnchor> {
        let idx = self.index_by_id.get(anchor_id.trim())?;
        self.anchors.get(*idx)
    }

    pub fn locked_anchor_ids(&self) -> &BTreeSet<String> {
        &self.locked_ids
    }

    pub fn source_bounds(&self) -> (u64, u64) {
        match (self.anchors.first(), self.anchors.last()) {
            (Some(first), Some(last)) => (first.source_frame, last.source_frame),
            _ => (0, 0),
        }
    }

    pub fn target_beat_bounds(&self) -> (f64, f64) {
        match (self.anchors.first(), self.anchors.last()) {
            (Some(first), Some(last)) => (first.target_beat, last.target_beat),
            _ => (0.0, 0.0),
        }
    }

    pub fn map_source_frame_to_beat(
        &self,
        source_frame: f64,
    ) -> Result<MappingResult, AnchorSpecError> {
        if !source_frame.is_finite() {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingInputInvalid,
                None,
                None,
                "正向时间映射的源采样帧不是有限数值",
            ));
        }

        let (min_frame, max_frame) = self.source_bounds();
        let min_f = min_frame as f64;
        let max_f = max_frame as f64;
        if source_frame < min_f || source_frame > max_f {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingOutOfRange,
                None,
                None,
                format!(
                    "源采样帧 {:.3} 超出瞬态锚点有效区间 [{}, {}]",
                    source_frame, min_frame, max_frame
                ),
            ));
        }

        let seg_idx = self.locate_segment_by_source_frame(source_frame);
        let seg = &self.segments[seg_idx];
        let src_span = (seg.source_end_frame - seg.source_start_frame) as f64;
        let normalized_t = (source_frame - seg.source_start_frame as f64) / src_span;
        let beat =
            seg.target_start_beat + normalized_t * (seg.target_end_beat - seg.target_start_beat);

        Ok(MappingResult {
            segment_index: seg.segment_index,
            normalized_t,
            local_speed_ratio: seg.local_speed_ratio,
            value: beat,
        })
    }

    pub fn map_target_beat_to_source_frame(
        &self,
        target_beat: f64,
    ) -> Result<MappingResult, AnchorSpecError> {
        if !target_beat.is_finite() {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingInputInvalid,
                None,
                None,
                "反向时间映射的目标拍点不是有限数值",
            ));
        }

        let (min_beat, max_beat) = self.target_beat_bounds();
        if target_beat < min_beat || target_beat > max_beat {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingOutOfRange,
                None,
                None,
                format!(
                    "目标拍点 {:.4} 超出瞬态锚点有效区间 [{:.4}, {:.4}]",
                    target_beat, min_beat, max_beat
                ),
            ));
        }

        let seg_idx = self.locate_segment_by_target_beat(target_beat);
        let seg = &self.segments[seg_idx];
        let beat_span = seg.target_end_beat - seg.target_start_beat;
        let normalized_t = (target_beat - seg.target_start_beat) / beat_span;
        let src_span = (seg.source_end_frame - seg.source_start_frame) as f64;
        let frame = seg.source_start_frame as f64 + normalized_t * src_span;

        Ok(MappingResult {
            segment_index: seg.segment_index,
            normalized_t,
            local_speed_ratio: seg.local_speed_ratio,
            value: frame,
        })
    }

    pub fn map_source_frame_to_beat_clamped(
        &self,
        source_frame: f64,
    ) -> Result<MappingResult, AnchorSpecError> {
        if !source_frame.is_finite() {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingInputInvalid,
                None,
                None,
                "正向时间映射的源采样帧不是有限数值",
            ));
        }
        let (min_frame, max_frame) = self.source_bounds();
        let clamped = source_frame.clamp(min_frame as f64, max_frame as f64);
        self.map_source_frame_to_beat(clamped)
    }

    pub fn map_target_beat_to_source_frame_clamped(
        &self,
        target_beat: f64,
    ) -> Result<MappingResult, AnchorSpecError> {
        if !target_beat.is_finite() {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingInputInvalid,
                None,
                None,
                "反向时间映射的目标拍点不是有限数值",
            ));
        }
        let (min_beat, max_beat) = self.target_beat_bounds();
        let clamped = target_beat.clamp(min_beat, max_beat);
        self.map_target_beat_to_source_frame(clamped)
    }

    pub fn verify_round_trip(
        &self,
        source_frame: f64,
        tolerance_frames: f64,
    ) -> Result<f64, AnchorSpecError> {
        if !tolerance_frames.is_finite() || tolerance_frames < 0.0 {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingInputInvalid,
                None,
                None,
                "往返映射容差必须为非负有限数值",
            ));
        }
        let forward = self.map_source_frame_to_beat(source_frame)?;
        let inverse = self.map_target_beat_to_source_frame(forward.value)?;
        let delta = (inverse.value - source_frame).abs();
        if delta > tolerance_frames {
            return Err(AnchorSpecError::new(
                AnchorViolationCode::MappingOutOfRange,
                None,
                Some(forward.segment_index),
                format!(
                    "双向时间映射往返误差 {:.6} 帧超过容差 {:.6} 帧",
                    delta, tolerance_frames
                ),
            ));
        }
        Ok(delta)
    }

    pub fn summarize(&self) -> WarpMapSummary {
        let (min_frame, max_frame) = self.source_bounds();
        let (min_beat, max_beat) = self.target_beat_bounds();

        let mut min_local_ratio = f64::INFINITY;
        let mut max_local_ratio = 0.0_f64;
        let mut sum_ratio = 0.0_f64;
        let mut max_jump = 1.0_f64;
        let mut histogram: BTreeMap<String, usize> = BTreeMap::new();

        for seg in &self.segments {
            if seg.local_speed_ratio < min_local_ratio {
                min_local_ratio = seg.local_speed_ratio;
            }
            if seg.local_speed_ratio > max_local_ratio {
                max_local_ratio = seg.local_speed_ratio;
            }
            sum_ratio += seg.local_speed_ratio;
            if let Some(jump) = seg.ratio_jump_from_prev
                && jump > max_jump
            {
                max_jump = jump;
            }
            let bucket = classify_ratio_bucket(seg.local_speed_ratio);
            *histogram.entry(bucket.to_owned()).or_insert(0) += 1;
        }

        let seg_count = self.segments.len();
        let mean_local_ratio = if seg_count > 0 {
            sum_ratio / seg_count as f64
        } else {
            1.0
        };
        if !min_local_ratio.is_finite() {
            min_local_ratio = 1.0;
        }

        WarpMapSummary {
            anchor_count: self.anchors.len(),
            segment_count: seg_count,
            locked_anchor_count: self.locked_ids.len(),
            total_source_frames: max_frame.saturating_sub(min_frame),
            total_target_beats: max_beat - min_beat,
            min_local_ratio,
            max_local_ratio,
            mean_local_ratio,
            max_adjacent_ratio_jump: max_jump,
            segment_ratio_histogram: histogram,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let s = self.summarize();
        format!(
            "弹性伸缩瞬态锚点摘要：锚点 {} 个（锁定 {} 个），区间 {} 段，源长度 {} 帧，目标跨度 {:.3} 拍，局部变速比范围 [{:.3}x, {:.3}x]，均值 {:.3}x，最大相邻跳变 {:.3}x",
            s.anchor_count,
            s.locked_anchor_count,
            s.segment_count,
            s.total_source_frames,
            s.total_target_beats,
            s.min_local_ratio,
            s.max_local_ratio,
            s.mean_local_ratio,
            s.max_adjacent_ratio_jump
        )
    }

    fn locate_segment_by_source_frame(&self, source_frame: f64) -> usize {
        let mut low = 0usize;
        let mut high = self.segments.len() - 1;
        while low < high {
            let mid = low + (high - low) / 2;
            let seg = &self.segments[mid];
            if source_frame > seg.source_end_frame as f64 {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }

    fn locate_segment_by_target_beat(&self, target_beat: f64) -> usize {
        let mut low = 0usize;
        let mut high = self.segments.len() - 1;
        while low < high {
            let mid = low + (high - low) / 2;
            let seg = &self.segments[mid];
            if target_beat > seg.target_end_beat {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }
}

pub fn format_errors_zh(errors: &[AnchorSpecError]) -> String {
    let mut lines = Vec::with_capacity(errors.len());
    for (i, err) in errors.iter().enumerate() {
        lines.push(format!("{}. {}", i + 1, err.message_zh));
    }
    lines.join("\n")
}

fn classify_ratio_bucket(ratio: f64) -> &'static str {
    if ratio < 0.75 {
        "显著拉长(<0.75x)"
    } else if ratio < 0.99 {
        "轻度拉长(0.75x-0.99x)"
    } else if ratio <= 1.01 {
        "接近原速(0.99x-1.01x)"
    } else if ratio <= 1.5 {
        "轻度压缩(1.01x-1.50x)"
    } else {
        "显著压缩(>1.50x)"
    }
}

#[cfg(test)]
mod tests;
