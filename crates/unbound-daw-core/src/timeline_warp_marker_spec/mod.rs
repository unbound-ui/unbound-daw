use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
const DEFAULT_MAX_MARKERS: usize = 1024;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CONFIDENCE: f64 = 0.0;
const MAX_CONFIDENCE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum WarpAlgorithm {
    TransientSlice,
    #[default]
    BeatsPreserve,
    ComplexPro,
    RepitchTape,
    TextureGranular,
}

impl WarpAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransientSlice => "瞬态切片",
            Self::BeatsPreserve => "节拍保持",
            Self::ComplexPro => "复合高精度",
            Self::RepitchTape => "磁带变调",
            Self::TextureGranular => "颗粒纹理",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum WarpTransientKind {
    StrongDownbeat,
    OnsetPeak,
    SustainPivot,
    #[default]
    ManualAnchor,
}

impl WarpTransientKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StrongDownbeat => "强拍起音",
            Self::OnsetPeak => "瞬态峰值",
            Self::SustainPivot => "延音支点",
            Self::ManualAnchor => "手动锚点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WarpMarkerError {
    EmptyClipDuration,
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidTempoBpm { tempo_bpm: f64 },
    InvalidStretchRatioBounds,
    InvalidMarkerLimit { max_markers: usize },
    InvalidMarkerId { marker_id: u64 },
    DuplicateMarkerId { marker_id: u64 },
    MarkerNotFound { marker_id: u64 },
    MarkerLocked { marker_id: u64 },
    NonFiniteBeatPosition,
    BeatBelowZero,
    InvalidConfidence { confidence: f64 },
    SourceFrameOutOfRange { frame: u64, duration_frames: u64 },
    BeatPositionOutOfOrder { marker_id: u64 },
    SourceFrameOutOfOrder { marker_id: u64 },
    TooManyMarkers { count: usize, max_count: usize },
    MinimumAnchorsRequired,
    StretchRatioOutOfBounds { segment_index: usize, ratio: f64 },
    BoundaryAnchorLocked { marker_id: u64 },
    InvalidGridDivision,
    InvalidQuantizeStrength,
    InvalidScaleFactor,
    InvalidTransientTolerance,
    ClipLengthUnderflow,
}

impl fmt::Display for WarpMarkerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipDuration => write!(formatter, "音频片段源时长必须大于零"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(formatter, "采样率超出有效范围：{sample_rate_hz} Hz")
            }
            Self::InvalidTempoBpm { tempo_bpm } => {
                write!(formatter, "基准速度超出有效范围：{tempo_bpm:.2} BPM")
            }
            Self::InvalidStretchRatioBounds => {
                write!(
                    formatter,
                    "拉伸倍率上下界无效，须为正有限数且下界不大于上界"
                )
            }
            Self::InvalidMarkerLimit { max_markers } => {
                write!(formatter, "锚点数量上限无效：{max_markers}")
            }
            Self::InvalidMarkerId { marker_id } => {
                write!(formatter, "锚点编号必须大于零：{marker_id}")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(formatter, "锚点编号重复：{marker_id}")
            }
            Self::MarkerNotFound { marker_id } => {
                write!(formatter, "找不到指定锚点编号：{marker_id}")
            }
            Self::MarkerLocked { marker_id } => {
                write!(formatter, "锚点已锁定，无法修改或移除：{marker_id}")
            }
            Self::NonFiniteBeatPosition => write!(formatter, "节拍位置必须为有限数值"),
            Self::BeatBelowZero => write!(formatter, "节拍位置不得小于零"),
            Self::InvalidConfidence { confidence } => {
                write!(formatter, "瞬态置信度必须位于 0 至 1 之间：{confidence:.3}")
            }
            Self::SourceFrameOutOfRange {
                frame,
                duration_frames,
            } => {
                write!(
                    formatter,
                    "源采样位置超出片段范围：{frame} / {duration_frames}"
                )
            }
            Self::BeatPositionOutOfOrder { marker_id } => {
                write!(formatter, "锚点节拍位置必须严格递增，冲突编号：{marker_id}")
            }
            Self::SourceFrameOutOfOrder { marker_id } => {
                write!(
                    formatter,
                    "锚点源采样位置必须严格递增，冲突编号：{marker_id}"
                )
            }
            Self::TooManyMarkers { count, max_count } => {
                write!(formatter, "锚点数量超出上限：{count} / {max_count}")
            }
            Self::MinimumAnchorsRequired => {
                write!(formatter, "至少需要两个有效锚点才能构建拉伸映射")
            }
            Self::StretchRatioOutOfBounds {
                segment_index,
                ratio,
            } => {
                write!(
                    formatter,
                    "第 {segment_index} 段局部拉伸倍率越界：{ratio:.4}"
                )
            }
            Self::BoundaryAnchorLocked { marker_id } => {
                write!(formatter, "首尾边界锚点受保护，不允许移除：{marker_id}")
            }
            Self::InvalidGridDivision => write!(formatter, "节拍网格步长必须为有限正数"),
            Self::InvalidQuantizeStrength => {
                write!(formatter, "量化吸附强度必须位于 0 至 1 之间")
            }
            Self::InvalidScaleFactor => write!(formatter, "整体节拍缩放倍率必须为有限正数"),
            Self::InvalidTransientTolerance => write!(formatter, "瞬态吸附容差必须有效"),
            Self::ClipLengthUnderflow => write!(formatter, "映射后的片段节拍长度必须大于零"),
        }
    }
}

impl Error for WarpMarkerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpMarkerConfig {
    pub sample_rate_hz: u32,
    pub base_tempo_bpm: f64,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub max_markers: usize,
    pub algorithm: WarpAlgorithm,
}

impl WarpMarkerConfig {
    pub fn new(
        sample_rate_hz: u32,
        base_tempo_bpm: f64,
        min_stretch_ratio: f64,
        max_stretch_ratio: f64,
        max_markers: usize,
        algorithm: WarpAlgorithm,
    ) -> Result<Self, WarpMarkerError> {
        let config = Self {
            sample_rate_hz,
            base_tempo_bpm,
            min_stretch_ratio,
            max_stretch_ratio,
            max_markers,
            algorithm,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn standard_48k(base_tempo_bpm: f64) -> Result<Self, WarpMarkerError> {
        Self::new(
            48_000,
            base_tempo_bpm,
            DEFAULT_MIN_STRETCH_RATIO,
            DEFAULT_MAX_STRETCH_RATIO,
            DEFAULT_MAX_MARKERS,
            WarpAlgorithm::BeatsPreserve,
        )
    }

    pub fn validate(&self) -> Result<(), WarpMarkerError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(WarpMarkerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.base_tempo_bpm.is_finite()
            || self.base_tempo_bpm < MIN_TEMPO_BPM
            || self.base_tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(WarpMarkerError::InvalidTempoBpm {
                tempo_bpm: self.base_tempo_bpm,
            });
        }
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || self.min_stretch_ratio <= 0.0
            || self.max_stretch_ratio <= 0.0
            || self.min_stretch_ratio > self.max_stretch_ratio
        {
            return Err(WarpMarkerError::InvalidStretchRatioBounds);
        }
        if self.max_markers < 2 {
            return Err(WarpMarkerError::InvalidMarkerLimit {
                max_markers: self.max_markers,
            });
        }
        Ok(())
    }

    pub fn frames_per_beat_at_base(&self) -> Result<f64, WarpMarkerError> {
        self.validate()?;
        Ok(f64::from(self.sample_rate_hz) * SECONDS_PER_MINUTE / self.base_tempo_bpm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpMarker {
    pub id: u64,
    pub source_frame: u64,
    pub target_beat: f64,
    pub kind: WarpTransientKind,
    pub locked: bool,
    pub transient_confidence: f64,
}

impl WarpMarker {
    pub fn new(
        id: u64,
        source_frame: u64,
        target_beat: f64,
        kind: WarpTransientKind,
        locked: bool,
        transient_confidence: f64,
    ) -> Result<Self, WarpMarkerError> {
        let marker = Self {
            id,
            source_frame,
            target_beat,
            kind,
            locked,
            transient_confidence,
        };
        marker.validate_fields()?;
        Ok(marker)
    }

    pub fn validate_fields(&self) -> Result<(), WarpMarkerError> {
        if self.id == 0 {
            return Err(WarpMarkerError::InvalidMarkerId { marker_id: self.id });
        }
        if !self.target_beat.is_finite() {
            return Err(WarpMarkerError::NonFiniteBeatPosition);
        }
        if self.target_beat < 0.0 {
            return Err(WarpMarkerError::BeatBelowZero);
        }
        if !self.transient_confidence.is_finite()
            || self.transient_confidence < MIN_CONFIDENCE
            || self.transient_confidence > MAX_CONFIDENCE
        {
            return Err(WarpMarkerError::InvalidConfidence {
                confidence: self.transient_confidence,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSegment {
    pub index: usize,
    pub start_marker_id: u64,
    pub end_marker_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub stretch_ratio: f64,
    pub effective_bpm: f64,
}

impl WarpSegment {
    pub fn frame_to_beat(&self, frame: u64) -> f64 {
        let frame_span = (self.end_frame - self.start_frame) as f64;
        if frame_span <= 0.0 {
            return self.start_beat;
        }
        let ratio = (frame as f64 - self.start_frame as f64) / frame_span;
        self.start_beat + ratio * (self.end_beat - self.start_beat)
    }

    pub fn beat_to_frame(&self, beat: f64) -> f64 {
        let beat_span = self.end_beat - self.start_beat;
        if beat_span <= 0.0 {
            return self.start_frame as f64;
        }
        let ratio = (beat - self.start_beat) / beat_span;
        self.start_frame as f64 + ratio * (self.end_frame - self.start_frame) as f64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMapSummary {
    pub marker_count: usize,
    pub segment_count: usize,
    pub total_beats: f64,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub min_effective_bpm: f64,
    pub max_effective_bpm: f64,
    pub algorithm_label_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMap {
    config: WarpMarkerConfig,
    source_duration_frames: u64,
    markers: Vec<WarpMarker>,
}

impl WarpMap {
    pub fn new(
        config: WarpMarkerConfig,
        source_duration_frames: u64,
        markers: Vec<WarpMarker>,
    ) -> Result<Self, WarpMarkerError> {
        let map = Self {
            config,
            source_duration_frames,
            markers,
        };
        map.validate_invariants()?;
        Ok(map)
    }

    pub fn linear_default(
        config: WarpMarkerConfig,
        source_duration_frames: u64,
    ) -> Result<Self, WarpMarkerError> {
        let frames_per_beat = config.frames_per_beat_at_base()?;
        if source_duration_frames == 0 {
            return Err(WarpMarkerError::EmptyClipDuration);
        }
        let end_beat = source_duration_frames as f64 / frames_per_beat;
        if !end_beat.is_finite() || end_beat <= 0.0 {
            return Err(WarpMarkerError::ClipLengthUnderflow);
        }
        let start = WarpMarker::new(1, 0, 0.0, WarpTransientKind::StrongDownbeat, true, 1.0)?;
        let end = WarpMarker::new(
            2,
            source_duration_frames,
            end_beat,
            WarpTransientKind::SustainPivot,
            true,
            1.0,
        )?;
        Self::new(config, source_duration_frames, vec![start, end])
    }

    pub fn config(&self) -> WarpMarkerConfig {
        self.config
    }

    pub fn source_duration_frames(&self) -> u64 {
        self.source_duration_frames
    }

    pub fn markers(&self) -> &[WarpMarker] {
        &self.markers
    }

    pub fn validate_invariants(&self) -> Result<(), WarpMarkerError> {
        self.config.validate()?;
        if self.source_duration_frames == 0 {
            return Err(WarpMarkerError::EmptyClipDuration);
        }
        if self.markers.len() < 2 {
            return Err(WarpMarkerError::MinimumAnchorsRequired);
        }
        if self.markers.len() > self.config.max_markers {
            return Err(WarpMarkerError::TooManyMarkers {
                count: self.markers.len(),
                max_count: self.config.max_markers,
            });
        }

        let frames_per_beat = self.config.frames_per_beat_at_base()?;
        let mut seen_ids = BTreeSet::new();

        for (index, marker) in self.markers.iter().enumerate() {
            marker.validate_fields()?;
            if !seen_ids.insert(marker.id) {
                return Err(WarpMarkerError::DuplicateMarkerId {
                    marker_id: marker.id,
                });
            }
            if marker.source_frame > self.source_duration_frames {
                return Err(WarpMarkerError::SourceFrameOutOfRange {
                    frame: marker.source_frame,
                    duration_frames: self.source_duration_frames,
                });
            }
            if index > 0 {
                let prev = &self.markers[index - 1];
                if marker.source_frame <= prev.source_frame {
                    return Err(WarpMarkerError::SourceFrameOutOfOrder {
                        marker_id: marker.id,
                    });
                }
                if marker.target_beat <= prev.target_beat {
                    return Err(WarpMarkerError::BeatPositionOutOfOrder {
                        marker_id: marker.id,
                    });
                }
                let src_frames = (marker.source_frame - prev.source_frame) as f64;
                let dst_frames_at_base = (marker.target_beat - prev.target_beat) * frames_per_beat;
                let ratio = dst_frames_at_base / src_frames;
                if !ratio.is_finite()
                    || ratio < self.config.min_stretch_ratio
                    || ratio > self.config.max_stretch_ratio
                {
                    return Err(WarpMarkerError::StretchRatioOutOfBounds {
                        segment_index: index - 1,
                        ratio,
                    });
                }
            }
        }

        Ok(())
    }

    pub fn segments(&self) -> Vec<WarpSegment> {
        let frames_per_beat =
            f64::from(self.config.sample_rate_hz) * SECONDS_PER_MINUTE / self.config.base_tempo_bpm;
        let mut result = Vec::with_capacity(self.markers.len().saturating_sub(1));
        for (index, pair) in self.markers.windows(2).enumerate() {
            let start = pair[0];
            let end = pair[1];
            let src_frames = (end.source_frame - start.source_frame) as f64;
            let dst_frames_at_base = (end.target_beat - start.target_beat) * frames_per_beat;
            let stretch_ratio = if src_frames > 0.0 {
                dst_frames_at_base / src_frames
            } else {
                1.0
            };
            let effective_bpm = if stretch_ratio > 0.0 {
                self.config.base_tempo_bpm / stretch_ratio
            } else {
                self.config.base_tempo_bpm
            };
            result.push(WarpSegment {
                index,
                start_marker_id: start.id,
                end_marker_id: end.id,
                start_frame: start.source_frame,
                end_frame: end.source_frame,
                start_beat: start.target_beat,
                end_beat: end.target_beat,
                stretch_ratio,
                effective_bpm,
            });
        }
        result
    }

    pub fn source_to_beat(&self, source_frame: u64) -> Result<f64, WarpMarkerError> {
        if source_frame > self.source_duration_frames {
            return Err(WarpMarkerError::SourceFrameOutOfRange {
                frame: source_frame,
                duration_frames: self.source_duration_frames,
            });
        }
        let first = &self.markers[0];
        let last = &self.markers[self.markers.len() - 1];
        if source_frame <= first.source_frame {
            if source_frame == first.source_frame {
                return Ok(first.target_beat);
            }
            let seg = self.segment_at_index(0);
            return Ok(seg.frame_to_beat(source_frame));
        }
        if source_frame >= last.source_frame {
            if source_frame == last.source_frame {
                return Ok(last.target_beat);
            }
            let seg = self.segment_at_index(self.markers.len() - 2);
            return Ok(seg.frame_to_beat(source_frame));
        }
        let pos = self
            .markers
            .partition_point(|marker| marker.source_frame <= source_frame);
        let seg = self.segment_at_index(pos - 1);
        Ok(seg.frame_to_beat(source_frame))
    }

    pub fn beat_to_source(&self, beat: f64) -> Result<f64, WarpMarkerError> {
        if !beat.is_finite() {
            return Err(WarpMarkerError::NonFiniteBeatPosition);
        }
        if beat < 0.0 {
            return Err(WarpMarkerError::BeatBelowZero);
        }
        let first = &self.markers[0];
        let last = &self.markers[self.markers.len() - 1];
        if beat <= first.target_beat {
            return Ok(first.source_frame as f64);
        }
        if beat >= last.target_beat {
            return Ok(last.source_frame as f64);
        }
        let pos = self
            .markers
            .partition_point(|marker| marker.target_beat <= beat);
        let seg = self.segment_at_index(pos - 1);
        Ok(seg.beat_to_frame(beat))
    }

    pub fn insert_marker(&mut self, marker: WarpMarker) -> Result<(), WarpMarkerError> {
        marker.validate_fields()?;
        if self.markers.len() >= self.config.max_markers {
            return Err(WarpMarkerError::TooManyMarkers {
                count: self.markers.len() + 1,
                max_count: self.config.max_markers,
            });
        }
        if self.markers.iter().any(|existing| existing.id == marker.id) {
            return Err(WarpMarkerError::DuplicateMarkerId {
                marker_id: marker.id,
            });
        }
        let insert_idx = self
            .markers
            .partition_point(|existing| existing.source_frame < marker.source_frame);
        let mut candidate = self.markers.clone();
        candidate.insert(insert_idx, marker);
        let check_map = Self {
            config: self.config,
            source_duration_frames: self.source_duration_frames,
            markers: candidate,
        };
        check_map.validate_invariants()?;
        self.markers = check_map.markers;
        Ok(())
    }

    pub fn move_marker_beat(
        &mut self,
        marker_id: u64,
        new_beat: f64,
    ) -> Result<(), WarpMarkerError> {
        if !new_beat.is_finite() {
            return Err(WarpMarkerError::NonFiniteBeatPosition);
        }
        if new_beat < 0.0 {
            return Err(WarpMarkerError::BeatBelowZero);
        }
        let Some(index) = self
            .markers
            .iter()
            .position(|marker| marker.id == marker_id)
        else {
            return Err(WarpMarkerError::MarkerNotFound { marker_id });
        };
        if self.markers[index].locked {
            return Err(WarpMarkerError::MarkerLocked { marker_id });
        }
        let mut candidate = self.markers.clone();
        candidate[index].target_beat = new_beat;
        let check_map = Self {
            config: self.config,
            source_duration_frames: self.source_duration_frames,
            markers: candidate,
        };
        check_map.validate_invariants()?;
        self.markers = check_map.markers;
        Ok(())
    }

    pub fn remove_marker(&mut self, marker_id: u64) -> Result<WarpMarker, WarpMarkerError> {
        let Some(index) = self
            .markers
            .iter()
            .position(|marker| marker.id == marker_id)
        else {
            return Err(WarpMarkerError::MarkerNotFound { marker_id });
        };
        if index == 0 || index + 1 == self.markers.len() {
            return Err(WarpMarkerError::BoundaryAnchorLocked { marker_id });
        }
        if self.markers[index].locked {
            return Err(WarpMarkerError::MarkerLocked { marker_id });
        }
        let mut candidate = self.markers.clone();
        let removed = candidate.remove(index);
        let check_map = Self {
            config: self.config,
            source_duration_frames: self.source_duration_frames,
            markers: candidate,
        };
        check_map.validate_invariants()?;
        self.markers = check_map.markers;
        Ok(removed)
    }

    pub fn quantize_markers_to_grid(
        &mut self,
        grid_division_beats: f64,
        strength: f64,
        skip_locked: bool,
    ) -> Result<usize, WarpMarkerError> {
        if !grid_division_beats.is_finite() || grid_division_beats <= 0.0 {
            return Err(WarpMarkerError::InvalidGridDivision);
        }
        if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
            return Err(WarpMarkerError::InvalidQuantizeStrength);
        }
        if strength == 0.0 || self.markers.len() <= 2 {
            return Ok(0);
        }
        let mut candidate = self.markers.clone();
        let mut adjusted = 0usize;
        let last_index = candidate.len() - 1;
        for (index, marker) in candidate.iter_mut().enumerate() {
            if index == 0 || index == last_index {
                continue;
            }
            if skip_locked && marker.locked {
                continue;
            }
            let nearest_grid =
                (marker.target_beat / grid_division_beats).round() * grid_division_beats;
            let shifted = marker.target_beat + (nearest_grid - marker.target_beat) * strength;
            if (shifted - marker.target_beat).abs() > 1e-12 {
                marker.target_beat = shifted;
                adjusted += 1;
            }
        }
        if adjusted == 0 {
            return Ok(0);
        }
        let check_map = Self {
            config: self.config,
            source_duration_frames: self.source_duration_frames,
            markers: candidate,
        };
        check_map.validate_invariants()?;
        self.markers = check_map.markers;
        Ok(adjusted)
    }

    pub fn scale_all_beats(&mut self, factor: f64) -> Result<(), WarpMarkerError> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(WarpMarkerError::InvalidScaleFactor);
        }
        let mut candidate = self.markers.clone();
        for marker in &mut candidate {
            marker.target_beat *= factor;
        }
        let check_map = Self {
            config: self.config,
            source_duration_frames: self.source_duration_frames,
            markers: candidate,
        };
        check_map.validate_invariants()?;
        self.markers = check_map.markers;
        Ok(())
    }

    pub fn max_stretch_deviation(&self) -> f64 {
        self.segments()
            .into_iter()
            .map(|seg| (seg.stretch_ratio - 1.0).abs())
            .fold(0.0, f64::max)
    }

    pub fn digest_summary(&self) -> WarpMapSummary {
        let segs = self.segments();
        let first_beat = self.markers[0].target_beat;
        let last_beat = self.markers[self.markers.len() - 1].target_beat;
        let mut min_ratio = f64::INFINITY;
        let mut max_ratio = f64::NEG_INFINITY;
        let mut min_bpm = f64::INFINITY;
        let mut max_bpm = f64::NEG_INFINITY;
        for seg in &segs {
            if seg.stretch_ratio < min_ratio {
                min_ratio = seg.stretch_ratio;
            }
            if seg.stretch_ratio > max_ratio {
                max_ratio = seg.stretch_ratio;
            }
            if seg.effective_bpm < min_bpm {
                min_bpm = seg.effective_bpm;
            }
            if seg.effective_bpm > max_bpm {
                max_bpm = seg.effective_bpm;
            }
        }
        WarpMapSummary {
            marker_count: self.markers.len(),
            segment_count: segs.len(),
            total_beats: last_beat - first_beat,
            min_stretch_ratio: min_ratio,
            max_stretch_ratio: max_ratio,
            min_effective_bpm: min_bpm,
            max_effective_bpm: max_bpm,
            algorithm_label_zh: self.config.algorithm.label_zh(),
        }
    }

    fn segment_at_index(&self, index: usize) -> WarpSegment {
        let start = self.markers[index];
        let end = self.markers[index + 1];
        let frames_per_beat =
            f64::from(self.config.sample_rate_hz) * SECONDS_PER_MINUTE / self.config.base_tempo_bpm;
        let src_frames = (end.source_frame - start.source_frame) as f64;
        let dst_frames_at_base = (end.target_beat - start.target_beat) * frames_per_beat;
        let stretch_ratio = if src_frames > 0.0 {
            dst_frames_at_base / src_frames
        } else {
            1.0
        };
        let effective_bpm = if stretch_ratio > 0.0 {
            self.config.base_tempo_bpm / stretch_ratio
        } else {
            self.config.base_tempo_bpm
        };
        WarpSegment {
            index,
            start_marker_id: start.id,
            end_marker_id: end.id,
            start_frame: start.source_frame,
            end_frame: end.source_frame,
            start_beat: start.target_beat,
            end_beat: end.target_beat,
            stretch_ratio,
            effective_bpm,
        }
    }
}

pub fn snap_frame_to_nearest_transient(
    candidate_frame: u64,
    transients: &[u64],
    tolerance_frames: u64,
) -> Result<Option<u64>, WarpMarkerError> {
    if tolerance_frames == 0 {
        return Err(WarpMarkerError::InvalidTransientTolerance);
    }
    let mut best_frame = None;
    let mut best_dist = u64::MAX;
    for &transient in transients {
        let dist = candidate_frame.abs_diff(transient);
        if dist <= tolerance_frames && dist < best_dist {
            best_dist = dist;
            best_frame = Some(transient);
        }
    }
    Ok(best_frame)
}

#[cfg(test)]
mod tests;
