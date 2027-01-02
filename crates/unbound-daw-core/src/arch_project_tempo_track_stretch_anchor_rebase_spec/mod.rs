use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const STANDARD_PPQ: u64 = 960;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const EPSILON_BPM: f64 = 1e-9;
const EPSILON_SEC: f64 = 1e-12;
const SIMPSON_SUBINTERVALS: usize = 32;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

pub fn standard_ppq() -> u64 {
    STANDARD_PPQ
}

pub fn min_supported_bpm() -> f64 {
    MIN_BPM
}

pub fn max_supported_bpm() -> f64 {
    MAX_BPM
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum TempoCurveKind {
    Step,
    LinearRamp,
    ExponentialRamp,
    SCurveSmooth,
}

impl TempoCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Step => "阶跃恒速",
            Self::LinearRamp => "线性渐变",
            Self::ExponentialRamp => "指数渐变",
            Self::SCurveSmooth => "S型平滑渐变",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Step => 1,
            Self::LinearRamp => 2,
            Self::ExponentialRamp => 3,
            Self::SCurveSmooth => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TempoNode {
    pub tick: u64,
    pub bpm: f64,
    pub curve_to_next: TempoCurveKind,
}

impl TempoNode {
    pub fn new(
        tick: u64,
        bpm: f64,
        curve_to_next: TempoCurveKind,
    ) -> Result<Self, AnchorRebaseError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(AnchorRebaseError::InvalidBpm {
                tick,
                bpm,
                min_bpm: MIN_BPM,
                max_bpm: MAX_BPM,
            });
        }
        Ok(Self {
            tick,
            bpm,
            curve_to_next,
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct TempoTrack {
    ppq: u64,
    nodes: Vec<TempoNode>,
}

impl TempoTrack {
    pub fn constant(bpm: f64) -> Result<Self, AnchorRebaseError> {
        let node = TempoNode::new(0, bpm, TempoCurveKind::Step)?;
        Self::new(STANDARD_PPQ, vec![node])
    }

    pub fn new(ppq: u64, nodes: Vec<TempoNode>) -> Result<Self, AnchorRebaseError> {
        if ppq == 0 {
            return Err(AnchorRebaseError::InvalidPpq { ppq });
        }
        if nodes.is_empty() {
            return Err(AnchorRebaseError::EmptyTempoTrack);
        }
        if nodes[0].tick != 0 {
            return Err(AnchorRebaseError::MissingInitialTempoNode {
                first_tick: nodes[0].tick,
            });
        }
        let mut prev_tick: Option<u64> = None;
        for node in &nodes {
            if !node.bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&node.bpm) {
                return Err(AnchorRebaseError::InvalidBpm {
                    tick: node.tick,
                    bpm: node.bpm,
                    min_bpm: MIN_BPM,
                    max_bpm: MAX_BPM,
                });
            }
            if let Some(prev) = prev_tick
                && node.tick <= prev
            {
                return Err(AnchorRebaseError::NonMonotonicTempoNodes {
                    prev_tick: prev,
                    curr_tick: node.tick,
                });
            }
            prev_tick = Some(node.tick);
        }
        Ok(Self { ppq, nodes })
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn nodes(&self) -> &[TempoNode] {
        &self.nodes
    }

    pub fn bpm_at_tick(&self, tick: u64) -> f64 {
        let idx = self.segment_index_for_tick(tick);
        let n0 = self.nodes[idx];
        if idx + 1 >= self.nodes.len() {
            return n0.bpm;
        }
        let n1 = self.nodes[idx + 1];
        if tick <= n0.tick {
            return n0.bpm;
        }
        if tick >= n1.tick {
            return n1.bpm;
        }
        let span = (n1.tick - n0.tick) as f64;
        let u = (tick - n0.tick) as f64 / span;
        interpolate_bpm(n0.bpm, n1.bpm, u, n0.curve_to_next)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> f64 {
        let mut acc_sec = 0.0;
        let ppq_f = self.ppq as f64;
        for idx in 0..self.nodes.len() {
            let n0 = self.nodes[idx];
            if tick <= n0.tick {
                break;
            }
            if idx + 1 < self.nodes.len() {
                let n1 = self.nodes[idx + 1];
                if tick >= n1.tick {
                    let beats = (n1.tick - n0.tick) as f64 / ppq_f;
                    acc_sec += integrate_segment_seconds(beats, n0.bpm, n1.bpm, n0.curve_to_next);
                } else {
                    let total_beats = (n1.tick - n0.tick) as f64 / ppq_f;
                    let sub_beats = (tick - n0.tick) as f64 / ppq_f;
                    let u = sub_beats / total_beats;
                    acc_sec += integrate_partial_segment_seconds(
                        total_beats,
                        u,
                        n0.bpm,
                        n1.bpm,
                        n0.curve_to_next,
                    );
                    break;
                }
            } else {
                let beats = (tick - n0.tick) as f64 / ppq_f;
                acc_sec += (60.0 * beats) / n0.bpm;
            }
        }
        acc_sec
    }

    pub fn seconds_to_tick(&self, target_sec: f64) -> Result<u64, AnchorRebaseError> {
        if !target_sec.is_finite() || target_sec < 0.0 {
            return Err(AnchorRebaseError::InvalidTimelineSeconds {
                seconds: target_sec,
            });
        }
        if target_sec <= EPSILON_SEC {
            return Ok(0);
        }
        let ppq_f = self.ppq as f64;
        let mut acc_sec = 0.0;
        for idx in 0..self.nodes.len() {
            let n0 = self.nodes[idx];
            if idx + 1 < self.nodes.len() {
                let n1 = self.nodes[idx + 1];
                let total_beats = (n1.tick - n0.tick) as f64 / ppq_f;
                let seg_sec =
                    integrate_segment_seconds(total_beats, n0.bpm, n1.bpm, n0.curve_to_next);
                if target_sec <= acc_sec + seg_sec + EPSILON_SEC {
                    let local_sec = (target_sec - acc_sec).max(0.0).min(seg_sec);
                    let u = invert_segment_fraction(
                        total_beats,
                        local_sec,
                        n0.bpm,
                        n1.bpm,
                        n0.curve_to_next,
                    );
                    let delta_ticks = (u * (n1.tick - n0.tick) as f64).round() as u64;
                    return Ok(n0.tick.saturating_add(delta_ticks).min(n1.tick));
                }
                acc_sec += seg_sec;
            } else {
                let rem_sec = (target_sec - acc_sec).max(0.0);
                let rem_beats = rem_sec * n0.bpm / 60.0;
                let rem_ticks = (rem_beats * ppq_f).round();
                if !rem_ticks.is_finite() || rem_ticks < 0.0 || rem_ticks > u64::MAX as f64 {
                    return Err(AnchorRebaseError::TimelineTickOverflow {
                        seconds: target_sec,
                    });
                }
                return Ok(n0.tick.saturating_add(rem_ticks as u64));
            }
        }
        Ok(0)
    }

    pub fn tick_to_samples(
        &self,
        tick: u64,
        sample_rate_hz: u32,
        rounding: SubSampleRoundingMode,
    ) -> Result<u64, AnchorRebaseError> {
        validate_sample_rate(sample_rate_hz)?;
        let sec = self.tick_to_seconds(tick);
        seconds_to_samples(sec, sample_rate_hz, rounding)
    }

    pub fn samples_to_tick(
        &self,
        sample: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, AnchorRebaseError> {
        validate_sample_rate(sample_rate_hz)?;
        let sec = sample as f64 / sample_rate_hz as f64;
        self.seconds_to_tick(sec)
    }

    pub fn scale_all_bpm(&self, factor: f64) -> Result<Self, AnchorRebaseError> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(AnchorRebaseError::InvalidTempoScaleFactor { factor });
        }
        let mut scaled = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            scaled.push(TempoNode::new(
                node.tick,
                node.bpm * factor,
                node.curve_to_next,
            )?);
        }
        Self::new(self.ppq, scaled)
    }

    pub fn upsert_node(&self, new_node: TempoNode) -> Result<Self, AnchorRebaseError> {
        let mut map = BTreeMap::new();
        for node in &self.nodes {
            map.insert(node.tick, *node);
        }
        map.insert(new_node.tick, new_node);
        let merged: Vec<TempoNode> = map.into_values().collect();
        Self::new(self.ppq, merged)
    }

    pub fn remove_node_at_tick(&self, tick: u64) -> Result<Self, AnchorRebaseError> {
        if tick == 0 {
            return Err(AnchorRebaseError::CannotRemoveInitialTempoNode);
        }
        let mut filtered = Vec::with_capacity(self.nodes.len());
        let mut found = false;
        for node in &self.nodes {
            if node.tick == tick {
                found = true;
            } else {
                filtered.push(*node);
            }
        }
        if !found {
            return Err(AnchorRebaseError::TempoNodeNotFound { tick });
        }
        Self::new(self.ppq, filtered)
    }

    pub fn diff_change_span(&self, other: &Self) -> Result<TempoChangeSpan, AnchorRebaseError> {
        if self.ppq != other.ppq {
            return Err(AnchorRebaseError::PpqMismatch {
                left_ppq: self.ppq,
                right_ppq: other.ppq,
            });
        }
        let mut all_ticks = BTreeSet::new();
        let mut left_map = BTreeMap::new();
        let mut right_map = BTreeMap::new();
        for n in &self.nodes {
            all_ticks.insert(n.tick);
            left_map.insert(n.tick, *n);
        }
        for n in &other.nodes {
            all_ticks.insert(n.tick);
            right_map.insert(n.tick, *n);
        }
        let mut first_changed_tick: Option<u64> = None;
        let mut last_edited_node_tick: Option<u64> = None;
        let mut added_nodes = 0usize;
        let mut removed_nodes = 0usize;
        let mut modified_nodes = 0usize;
        for tick in &all_ticks {
            match (left_map.get(tick), right_map.get(tick)) {
                (Some(a), Some(b)) => {
                    let bpm_changed = (a.bpm - b.bpm).abs() > EPSILON_BPM;
                    let curve_changed = a.curve_to_next != b.curve_to_next;
                    if bpm_changed || curve_changed {
                        modified_nodes += 1;
                        if first_changed_tick.is_none() {
                            first_changed_tick = Some(*tick);
                        }
                        last_edited_node_tick = Some(*tick);
                    }
                }
                (None, Some(_)) => {
                    added_nodes += 1;
                    if first_changed_tick.is_none() {
                        first_changed_tick = Some(*tick);
                    }
                    last_edited_node_tick = Some(*tick);
                }
                (Some(_), None) => {
                    removed_nodes += 1;
                    if first_changed_tick.is_none() {
                        first_changed_tick = Some(*tick);
                    }
                    last_edited_node_tick = Some(*tick);
                }
                (None, None) => {}
            }
        }
        let downstream_shifted = first_changed_tick.is_some();
        Ok(TempoChangeSpan {
            first_changed_tick,
            last_edited_node_tick,
            added_nodes,
            removed_nodes,
            modified_nodes,
            downstream_shifted,
        })
    }

    fn segment_index_for_tick(&self, tick: u64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.nodes.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.nodes[mid].tick <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u64(self.ppq);
        hasher.write_u64(self.nodes.len() as u64);
        for n in &self.nodes {
            hasher.write_u64(n.tick);
            hasher.write_f64(n.bpm);
            hasher.write_u8(n.curve_to_next.tag());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TempoChangeSpan {
    pub first_changed_tick: Option<u64>,
    pub last_edited_node_tick: Option<u64>,
    pub added_nodes: usize,
    pub removed_nodes: usize,
    pub modified_nodes: usize,
    pub downstream_shifted: bool,
}

impl TempoChangeSpan {
    pub fn has_changes(&self) -> bool {
        self.added_nodes > 0 || self.removed_nodes > 0 || self.modified_nodes > 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ClipTimebaseMode {
    MusicalBeats,
    LinearTime,
    HybridBoundaryLocked,
}

impl ClipTimebaseMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MusicalBeats => "音乐节拍时基",
            Self::LinearTime => "线性时间时基",
            Self::HybridBoundaryLocked => "混合边界锁定",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::MusicalBeats => 1,
            Self::LinearTime => 2,
            Self::HybridBoundaryLocked => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AnchorPinPolicy {
    BeatLocked,
    TimeLocked,
    SourceRatioLocked,
    TransientMagnetSnap,
}

impl AnchorPinPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeatLocked => "节拍锁定",
            Self::TimeLocked => "绝对时间锁定",
            Self::SourceRatioLocked => "源比例锁定",
            Self::TransientMagnetSnap => "瞬态磁吸对齐",
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::BeatLocked => 1,
            Self::TimeLocked => 2,
            Self::SourceRatioLocked => 3,
            Self::TransientMagnetSnap => 4,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StretchAlgorithmProfile {
    ElastiquePro,
    ElastiqueEfficient,
    TapeVarispeed,
    PercussiveSlice,
    Custom {
        min_ratio: f64,
        max_ratio: f64,
        warn_min_ratio: f64,
        warn_max_ratio: f64,
    },
}

impl StretchAlgorithmProfile {
    pub fn bounds(self) -> Result<StretchRatioBounds, AnchorRebaseError> {
        let b = match self {
            Self::ElastiquePro => StretchRatioBounds {
                min_ratio: 0.25,
                max_ratio: 4.0,
                warn_min_ratio: 0.5,
                warn_max_ratio: 2.0,
            },
            Self::ElastiqueEfficient => StretchRatioBounds {
                min_ratio: 0.35,
                max_ratio: 3.0,
                warn_min_ratio: 0.6,
                warn_max_ratio: 1.8,
            },
            Self::TapeVarispeed => StretchRatioBounds {
                min_ratio: 0.125,
                max_ratio: 8.0,
                warn_min_ratio: 0.25,
                warn_max_ratio: 4.0,
            },
            Self::PercussiveSlice => StretchRatioBounds {
                min_ratio: 0.4,
                max_ratio: 2.5,
                warn_min_ratio: 0.7,
                warn_max_ratio: 1.5,
            },
            Self::Custom {
                min_ratio,
                max_ratio,
                warn_min_ratio,
                warn_max_ratio,
            } => StretchRatioBounds {
                min_ratio,
                max_ratio,
                warn_min_ratio,
                warn_max_ratio,
            },
        };
        if !b.min_ratio.is_finite()
            || !b.max_ratio.is_finite()
            || !b.warn_min_ratio.is_finite()
            || !b.warn_max_ratio.is_finite()
            || b.min_ratio <= 0.0
            || b.min_ratio > b.warn_min_ratio
            || b.warn_min_ratio > b.warn_max_ratio
            || b.warn_max_ratio > b.max_ratio
        {
            return Err(AnchorRebaseError::InvalidStretchBounds {
                min_ratio: b.min_ratio,
                max_ratio: b.max_ratio,
            });
        }
        Ok(b)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ElastiquePro => "Elastique 专业模式",
            Self::ElastiqueEfficient => "Elastique 高效模式",
            Self::TapeVarispeed => "磁带变速模式",
            Self::PercussiveSlice => "打击乐瞬态切片",
            Self::Custom { .. } => "自定义伸缩配置",
        }
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        match *self {
            Self::ElastiquePro => hasher.write_u8(1),
            Self::ElastiqueEfficient => hasher.write_u8(2),
            Self::TapeVarispeed => hasher.write_u8(3),
            Self::PercussiveSlice => hasher.write_u8(4),
            Self::Custom {
                min_ratio,
                max_ratio,
                warn_min_ratio,
                warn_max_ratio,
            } => {
                hasher.write_u8(5);
                hasher.write_f64(min_ratio);
                hasher.write_f64(max_ratio);
                hasher.write_f64(warn_min_ratio);
                hasher.write_f64(warn_max_ratio);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct StretchRatioBounds {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub warn_min_ratio: f64,
    pub warn_max_ratio: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct StretchAnchor {
    pub anchor_id: u64,
    pub source_sample: u64,
    pub musical_tick: u64,
    pub timeline_sec: f64,
    pub timeline_sample: u64,
    pub pin_policy: AnchorPinPolicy,
    pub locked: bool,
    pub transient_confidence_bps: u16,
    pub label: String,
}

impl StretchAnchor {
    pub fn new(
        anchor_id: u64,
        source_sample: u64,
        musical_tick: u64,
        tempo: &TempoTrack,
        sample_rate_hz: u32,
        pin_policy: AnchorPinPolicy,
        locked: bool,
        transient_confidence_bps: u16,
        label: impl Into<String>,
    ) -> Result<Self, AnchorRebaseError> {
        validate_sample_rate(sample_rate_hz)?;
        if transient_confidence_bps > 10_000 {
            return Err(AnchorRebaseError::InvalidConfidenceBps {
                anchor_id,
                confidence_bps: transient_confidence_bps,
            });
        }
        let timeline_sec = tempo.tick_to_seconds(musical_tick);
        let timeline_sample = seconds_to_samples(
            timeline_sec,
            sample_rate_hz,
            SubSampleRoundingMode::NearestSample,
        )?;
        Ok(Self {
            anchor_id,
            source_sample,
            musical_tick,
            timeline_sec,
            timeline_sample,
            pin_policy,
            locked,
            transient_confidence_bps,
            label: label.into(),
        })
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u64(self.anchor_id);
        hasher.write_u64(self.source_sample);
        hasher.write_u64(self.musical_tick);
        hasher.write_f64(self.timeline_sec);
        hasher.write_u64(self.timeline_sample);
        hasher.write_u8(self.pin_policy.tag());
        hasher.write_u8(if self.locked { 1 } else { 0 });
        hasher.write_u64(self.transient_confidence_bps as u64);
        hasher.write_bytes(self.label.as_bytes());
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct AudioClipStretchMap {
    pub clip_id: u64,
    pub track_id: u64,
    pub clip_name: String,
    pub timebase_mode: ClipTimebaseMode,
    pub algorithm: StretchAlgorithmProfile,
    pub source_total_samples: u64,
    pub clip_start_tick: u64,
    pub clip_end_tick: u64,
    pub clip_start_sec: f64,
    pub clip_end_sec: f64,
    pub anchors: Vec<StretchAnchor>,
}

impl AudioClipStretchMap {
    pub fn validate(&self) -> Result<(), AnchorRebaseError> {
        self.algorithm.bounds()?;
        if self.source_total_samples == 0 {
            return Err(AnchorRebaseError::InvalidSourceLength {
                clip_id: self.clip_id,
                source_total_samples: self.source_total_samples,
            });
        }
        if self.clip_end_tick <= self.clip_start_tick {
            return Err(AnchorRebaseError::InvalidClipTickRange {
                clip_id: self.clip_id,
                start_tick: self.clip_start_tick,
                end_tick: self.clip_end_tick,
            });
        }
        if !self.clip_start_sec.is_finite()
            || !self.clip_end_sec.is_finite()
            || self.clip_start_sec < 0.0
            || self.clip_end_sec <= self.clip_start_sec
        {
            return Err(AnchorRebaseError::InvalidClipTimeRange {
                clip_id: self.clip_id,
                start_sec: self.clip_start_sec,
                end_sec: self.clip_end_sec,
            });
        }
        if self.anchors.len() < 2 {
            return Err(AnchorRebaseError::InsufficientAnchors {
                clip_id: self.clip_id,
                anchor_count: self.anchors.len(),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut prev_src: Option<u64> = None;
        let mut prev_sec: Option<f64> = None;
        for anchor in &self.anchors {
            if !seen_ids.insert(anchor.anchor_id) {
                return Err(AnchorRebaseError::DuplicateAnchorId {
                    clip_id: self.clip_id,
                    anchor_id: anchor.anchor_id,
                });
            }
            if anchor.source_sample > self.source_total_samples {
                return Err(AnchorRebaseError::AnchorSourceOutOfBounds {
                    clip_id: self.clip_id,
                    anchor_id: anchor.anchor_id,
                    source_sample: anchor.source_sample,
                    source_total_samples: self.source_total_samples,
                });
            }
            if anchor.transient_confidence_bps > 10_000 {
                return Err(AnchorRebaseError::InvalidConfidenceBps {
                    anchor_id: anchor.anchor_id,
                    confidence_bps: anchor.transient_confidence_bps,
                });
            }
            if !anchor.timeline_sec.is_finite() || anchor.timeline_sec < 0.0 {
                return Err(AnchorRebaseError::InvalidTimelineSeconds {
                    seconds: anchor.timeline_sec,
                });
            }
            if let Some(ps) = prev_src
                && anchor.source_sample <= ps
            {
                return Err(AnchorRebaseError::NonMonotonicSourceAnchors {
                    clip_id: self.clip_id,
                    prev_sample: ps,
                    curr_sample: anchor.source_sample,
                });
            }
            if let Some(pt) = prev_sec
                && anchor.timeline_sec <= pt
            {
                return Err(AnchorRebaseError::AnchorTimelineInverted {
                    clip_id: self.clip_id,
                    anchor_id: anchor.anchor_id,
                    prev_sec: pt,
                    curr_sec: anchor.timeline_sec,
                });
            }
            prev_src = Some(anchor.source_sample);
            prev_sec = Some(anchor.timeline_sec);
        }
        Ok(())
    }

    pub fn segment_metrics(
        &self,
        sample_rate_hz: u32,
    ) -> Result<Vec<SegmentStretchMetrics>, AnchorRebaseError> {
        validate_sample_rate(sample_rate_hz)?;
        let bounds = self.algorithm.bounds()?;
        let sr_f = sample_rate_hz as f64;
        let mut metrics = Vec::with_capacity(self.anchors.len().saturating_sub(1));
        for pair in self.anchors.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let src_samples = b.source_sample.saturating_sub(a.source_sample);
            let src_sec = src_samples as f64 / sr_f;
            let tl_sec = (b.timeline_sec - a.timeline_sec).max(0.0);
            let ratio = if src_sec > EPSILON_SEC {
                tl_sec / src_sec
            } else {
                1.0
            };
            let within_optimal = ratio >= bounds.warn_min_ratio && ratio <= bounds.warn_max_ratio;
            let within_hard_limits = ratio >= bounds.min_ratio && ratio <= bounds.max_ratio;
            let artifact_risk_bps = compute_segment_artifact_risk_bps(ratio, bounds);
            metrics.push(SegmentStretchMetrics {
                start_anchor_id: a.anchor_id,
                end_anchor_id: b.anchor_id,
                source_samples: src_samples,
                timeline_sec: tl_sec,
                stretch_ratio: ratio,
                within_optimal,
                within_hard_limits,
                artifact_risk_bps,
            });
        }
        Ok(metrics)
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u64(self.clip_id);
        hasher.write_u64(self.track_id);
        hasher.write_bytes(self.clip_name.as_bytes());
        hasher.write_u8(self.timebase_mode.tag());
        self.algorithm.hash_into(hasher);
        hasher.write_u64(self.source_total_samples);
        hasher.write_u64(self.clip_start_tick);
        hasher.write_u64(self.clip_end_tick);
        hasher.write_f64(self.clip_start_sec);
        hasher.write_f64(self.clip_end_sec);
        hasher.write_u64(self.anchors.len() as u64);
        for anchor in &self.anchors {
            anchor.hash_into(hasher);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SegmentStretchMetrics {
    pub start_anchor_id: u64,
    pub end_anchor_id: u64,
    pub source_samples: u64,
    pub timeline_sec: f64,
    pub stretch_ratio: f64,
    pub within_optimal: bool,
    pub within_hard_limits: bool,
    pub artifact_risk_bps: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RatioClampMode {
    StrictReject,
    ClampAndWarn,
    FlagArtifactOnly,
}

impl RatioClampMode {
    fn tag(self) -> u8 {
        match self {
            Self::StrictReject => 1,
            Self::ClampAndWarn => 2,
            Self::FlagArtifactOnly => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum AnchorCollapseStrategy {
    StrictReject,
    EnforceMinGap,
    MergeLowerConfidence,
}

impl AnchorCollapseStrategy {
    fn tag(self) -> u8 {
        match self {
            Self::StrictReject => 1,
            Self::EnforceMinGap => 2,
            Self::MergeLowerConfidence => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum SubSampleRoundingMode {
    NearestSample,
    FloorSample,
    ZeroCrossingBias,
}

impl SubSampleRoundingMode {
    fn tag(self) -> u8 {
        match self {
            Self::NearestSample => 1,
            Self::FloorSample => 2,
            Self::ZeroCrossingBias => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GridQuantizeSpec {
    pub enabled: bool,
    pub grid_ticks: u64,
    pub snap_tolerance_ticks: u64,
    pub snap_strength_bps: u16,
    pub respect_locked_anchors: bool,
}

impl GridQuantizeSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            grid_ticks: STANDARD_PPQ / 4,
            snap_tolerance_ticks: 60,
            snap_strength_bps: 10_000,
            respect_locked_anchors: true,
        }
    }

    pub fn sixteenth_note_snap(
        tolerance_ticks: u64,
        strength_bps: u16,
    ) -> Result<Self, AnchorRebaseError> {
        let spec = Self {
            enabled: true,
            grid_ticks: STANDARD_PPQ / 4,
            snap_tolerance_ticks: tolerance_ticks,
            snap_strength_bps: strength_bps,
            respect_locked_anchors: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), AnchorRebaseError> {
        if self.enabled && self.grid_ticks == 0 {
            return Err(AnchorRebaseError::InvalidGridSpec {
                grid_ticks: self.grid_ticks,
                strength_bps: self.snap_strength_bps,
            });
        }
        if self.snap_strength_bps > 10_000 {
            return Err(AnchorRebaseError::InvalidGridSpec {
                grid_ticks: self.grid_ticks,
                strength_bps: self.snap_strength_bps,
            });
        }
        Ok(())
    }

    pub fn apply_to_tick(&self, tick: u64, locked: bool) -> (u64, bool) {
        if !self.enabled || self.grid_ticks == 0 || self.snap_strength_bps == 0 {
            return (tick, false);
        }
        if locked && self.respect_locked_anchors {
            return (tick, false);
        }
        let rem = tick % self.grid_ticks;
        let lower = tick - rem;
        let upper = lower.saturating_add(self.grid_ticks);
        let dist_lower = tick - lower;
        let dist_upper = upper - tick;
        let nearest = if dist_lower <= dist_upper {
            lower
        } else {
            upper
        };
        let dist = dist_lower.min(dist_upper);
        if dist == 0 || dist > self.snap_tolerance_ticks {
            return (tick, false);
        }
        let delta = nearest as i128 - tick as i128;
        let pulled = (delta * self.snap_strength_bps as i128) / 10_000;
        let result = (tick as i128 + pulled).max(0) as u64;
        (result, result != tick)
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u8(if self.enabled { 1 } else { 0 });
        hasher.write_u64(self.grid_ticks);
        hasher.write_u64(self.snap_tolerance_ticks);
        hasher.write_u64(self.snap_strength_bps as u64);
        hasher.write_u8(if self.respect_locked_anchors { 1 } else { 0 });
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RebasePolicy {
    pub ratio_clamp_mode: RatioClampMode,
    pub collapse_strategy: AnchorCollapseStrategy,
    pub rounding_mode: SubSampleRoundingMode,
    pub min_anchor_gap_samples: u64,
    pub grid_quantize: GridQuantizeSpec,
    pub max_undo_depth: usize,
}

impl RebasePolicy {
    pub fn studio_default() -> Self {
        Self {
            ratio_clamp_mode: RatioClampMode::FlagArtifactOnly,
            collapse_strategy: AnchorCollapseStrategy::EnforceMinGap,
            rounding_mode: SubSampleRoundingMode::NearestSample,
            min_anchor_gap_samples: 64,
            grid_quantize: GridQuantizeSpec::disabled(),
            max_undo_depth: 64,
        }
    }

    pub fn strict_mastering() -> Self {
        Self {
            ratio_clamp_mode: RatioClampMode::StrictReject,
            collapse_strategy: AnchorCollapseStrategy::StrictReject,
            rounding_mode: SubSampleRoundingMode::ZeroCrossingBias,
            min_anchor_gap_samples: 128,
            grid_quantize: GridQuantizeSpec::disabled(),
            max_undo_depth: 128,
        }
    }

    pub fn validate(&self) -> Result<(), AnchorRebaseError> {
        self.grid_quantize.validate()?;
        if self.min_anchor_gap_samples == 0 {
            return Err(AnchorRebaseError::InvalidMinAnchorGap {
                min_gap_samples: self.min_anchor_gap_samples,
            });
        }
        if self.max_undo_depth == 0 {
            return Err(AnchorRebaseError::InvalidUndoDepth {
                depth: self.max_undo_depth,
            });
        }
        Ok(())
    }

    fn hash_into(&self, hasher: &mut Fnv1a64) {
        hasher.write_u8(self.ratio_clamp_mode.tag());
        hasher.write_u8(self.collapse_strategy.tag());
        hasher.write_u8(self.rounding_mode.tag());
        hasher.write_u64(self.min_anchor_gap_samples);
        self.grid_quantize.hash_into(hasher);
        hasher.write_u64(self.max_undo_depth as u64);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RebaseWarningKind {
    StretchRatioOutsideOptimal,
    StretchRatioClampedToLimit,
    StretchRatioExceedsHardLimit,
    AnchorGapEnforced,
    LowConfidenceAnchorMerged,
    SubSampleDriftDetected,
}

impl RebaseWarningKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StretchRatioOutsideOptimal => "伸缩比超出最佳音质区间",
            Self::StretchRatioClampedToLimit => "伸缩比已按算法极限钳制",
            Self::StretchRatioExceedsHardLimit => "伸缩比超出算法硬极限（仅标记告警）",
            Self::AnchorGapEnforced => "锚点间距过近已按最小间隔推开",
            Self::LowConfidenceAnchorMerged => "折叠冲突已合并低置信度锚点",
            Self::SubSampleDriftDetected => "检测到亚采样舍入微偏移",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RebaseWarning {
    pub clip_id: u64,
    pub anchor_id: Option<u64>,
    pub kind: RebaseWarningKind,
    pub detail_zh: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AnchorRebaseDelta {
    pub anchor_id: u64,
    pub old_tick: u64,
    pub new_tick: u64,
    pub old_sec: f64,
    pub new_sec: f64,
    pub old_sample: u64,
    pub new_sample: u64,
    pub sub_sample_drift: f64,
    pub snapped_to_grid: bool,
    pub ratio_clamped: bool,
    pub merged_removed: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ClipRebaseReport {
    pub clip_id: u64,
    pub affected_by_tempo_change: bool,
    pub old_clip_start_sec: f64,
    pub new_clip_start_sec: f64,
    pub old_clip_end_sec: f64,
    pub new_clip_end_sec: f64,
    pub deltas: Vec<AnchorRebaseDelta>,
    pub segments: Vec<SegmentStretchMetrics>,
    pub max_stretch_ratio: f64,
    pub min_stretch_ratio: f64,
    pub max_artifact_risk_bps: u16,
    pub warnings: Vec<RebaseWarning>,
    pub rebased_clip: AudioClipStretchMap,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ProjectRebasePlan {
    pub sample_rate_hz: u32,
    pub change_span: TempoChangeSpan,
    pub clip_reports: BTreeMap<u64, ClipRebaseReport>,
    pub warning_counts: BTreeMap<RebaseWarningKind, usize>,
    pub total_anchors_rebased: usize,
    pub total_anchors_snapped: usize,
    pub total_anchors_clamped: usize,
    pub total_anchors_merged: usize,
    pub overall_health_score_bps: u16,
}

impl ProjectRebasePlan {
    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "变速轨重定位计划：采样率 {} Hz，新增节点 {}，删除节点 {}，修改节点 {}",
            self.sample_rate_hz,
            self.change_span.added_nodes,
            self.change_span.removed_nodes,
            self.change_span.modified_nodes
        ));
        lines.push(format!(
            "涉及片段 {} 个，重定位锚点 {} 个（磁吸 {} / 钳制 {} / 合并 {}），综合健康分 {} bps",
            self.clip_reports.len(),
            self.total_anchors_rebased,
            self.total_anchors_snapped,
            self.total_anchors_clamped,
            self.total_anchors_merged,
            self.overall_health_score_bps
        ));
        if self.warning_counts.is_empty() {
            lines.push("告警汇总：无告警".to_string());
        } else {
            let mut parts = Vec::new();
            for (kind, count) in &self.warning_counts {
                parts.push(format!("{}×{}", kind.label_zh(), count));
            }
            lines.push(format!("告警汇总：{}", parts.join("，")));
        }
        lines.join("\n")
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RebaseAuditEntry {
    pub revision: u64,
    pub operation_zh: String,
    pub affected_clips: usize,
    pub warning_count: usize,
    pub fingerprint: u64,
}

#[derive(Clone, PartialEq, Debug)]
struct WorkspaceSnapshot {
    tempo_track: TempoTrack,
    clips: BTreeMap<u64, AudioClipStretchMap>,
    revision: u64,
}

#[derive(Clone, Debug)]
pub struct ProjectTempoAnchorWorkspace {
    sample_rate_hz: u32,
    tempo_track: TempoTrack,
    clips: BTreeMap<u64, AudioClipStretchMap>,
    policy: RebasePolicy,
    revision: u64,
    undo_stack: Vec<WorkspaceSnapshot>,
    redo_stack: Vec<WorkspaceSnapshot>,
    audit_log: Vec<RebaseAuditEntry>,
}

impl ProjectTempoAnchorWorkspace {
    pub fn new(
        sample_rate_hz: u32,
        tempo_track: TempoTrack,
        policy: RebasePolicy,
    ) -> Result<Self, AnchorRebaseError> {
        validate_sample_rate(sample_rate_hz)?;
        policy.validate()?;
        Ok(Self {
            sample_rate_hz,
            tempo_track,
            clips: BTreeMap::new(),
            policy,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn tempo_track(&self) -> &TempoTrack {
        &self.tempo_track
    }

    pub fn policy(&self) -> RebasePolicy {
        self.policy
    }

    pub fn set_policy(&mut self, policy: RebasePolicy) -> Result<(), AnchorRebaseError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clips(&self) -> &BTreeMap<u64, AudioClipStretchMap> {
        &self.clips
    }

    pub fn audit_log(&self) -> &[RebaseAuditEntry] {
        &self.audit_log
    }

    pub fn register_clip(&mut self, clip: AudioClipStretchMap) -> Result<(), AnchorRebaseError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(AnchorRebaseError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn unregister_clip(
        &mut self,
        clip_id: u64,
    ) -> Result<AudioClipStretchMap, AnchorRebaseError> {
        match self.clips.remove(&clip_id) {
            Some(clip) => Ok(clip),
            None => Err(AnchorRebaseError::ClipNotFound { clip_id }),
        }
    }

    pub fn preview_tempo_rebase(
        &self,
        new_tempo: &TempoTrack,
    ) -> Result<ProjectRebasePlan, AnchorRebaseError> {
        let change_span = self.tempo_track.diff_change_span(new_tempo)?;
        let mut clip_reports = BTreeMap::new();
        let mut warning_counts: BTreeMap<RebaseWarningKind, usize> = BTreeMap::new();
        let mut total_anchors_rebased = 0usize;
        let mut total_anchors_snapped = 0usize;
        let mut total_anchors_clamped = 0usize;
        let mut total_anchors_merged = 0usize;
        let mut max_risk_bps = 0u16;

        for (clip_id, clip) in &self.clips {
            let report = rebase_single_clip(
                clip,
                &self.tempo_track,
                new_tempo,
                &change_span,
                self.sample_rate_hz,
                self.policy,
            )?;
            total_anchors_rebased += report.deltas.len();
            for d in &report.deltas {
                if d.snapped_to_grid {
                    total_anchors_snapped += 1;
                }
                if d.ratio_clamped {
                    total_anchors_clamped += 1;
                }
                if d.merged_removed {
                    total_anchors_merged += 1;
                }
            }
            for w in &report.warnings {
                let entry = warning_counts.entry(w.kind).or_insert(0);
                *entry += 1;
            }
            if report.max_artifact_risk_bps > max_risk_bps {
                max_risk_bps = report.max_artifact_risk_bps;
            }
            clip_reports.insert(*clip_id, report);
        }

        let total_warnings: usize = warning_counts.values().copied().sum();
        let penalty = (max_risk_bps as u32 / 2)
            .saturating_add((total_warnings as u32).saturating_mul(150))
            .min(10_000);
        let overall_health_score_bps = 10_000u16.saturating_sub(penalty as u16);

        Ok(ProjectRebasePlan {
            sample_rate_hz: self.sample_rate_hz,
            change_span,
            clip_reports,
            warning_counts,
            total_anchors_rebased,
            total_anchors_snapped,
            total_anchors_clamped,
            total_anchors_merged,
            overall_health_score_bps,
        })
    }

    pub fn commit_tempo_rebase(
        &mut self,
        new_tempo: TempoTrack,
        base_revision: u64,
        operation_zh: impl Into<String>,
    ) -> Result<ProjectRebasePlan, AnchorRebaseError> {
        if self.revision != base_revision {
            return Err(AnchorRebaseError::RevisionConflict {
                base_revision,
                current_revision: self.revision,
            });
        }
        let plan = self.preview_tempo_rebase(&new_tempo)?;
        let snapshot = WorkspaceSnapshot {
            tempo_track: self.tempo_track.clone(),
            clips: self.clips.clone(),
            revision: self.revision,
        };
        if self.undo_stack.len() >= self.policy.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();

        self.tempo_track = new_tempo;
        for (clip_id, report) in &plan.clip_reports {
            self.clips.insert(*clip_id, report.rebased_clip.clone());
        }
        self.revision = self.revision.saturating_add(1);

        let affected_clips = plan
            .clip_reports
            .values()
            .filter(|r| r.affected_by_tempo_change)
            .count();
        let warning_count: usize = plan.warning_counts.values().copied().sum();
        let fingerprint = self.compute_fingerprint();
        self.audit_log.push(RebaseAuditEntry {
            revision: self.revision,
            operation_zh: operation_zh.into(),
            affected_clips,
            warning_count,
            fingerprint,
        });
        Ok(plan)
    }

    pub fn undo(&mut self) -> Result<u64, AnchorRebaseError> {
        let prev = match self.undo_stack.pop() {
            Some(s) => s,
            None => return Err(AnchorRebaseError::UndoStackEmpty),
        };
        let current = WorkspaceSnapshot {
            tempo_track: self.tempo_track.clone(),
            clips: self.clips.clone(),
            revision: self.revision,
        };
        self.redo_stack.push(current);
        self.tempo_track = prev.tempo_track;
        self.clips = prev.clips;
        self.revision = prev.revision;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, AnchorRebaseError> {
        let next = match self.redo_stack.pop() {
            Some(s) => s,
            None => return Err(AnchorRebaseError::RedoStackEmpty),
        };
        let current = WorkspaceSnapshot {
            tempo_track: self.tempo_track.clone(),
            clips: self.clips.clone(),
            revision: self.revision,
        };
        self.undo_stack.push(current);
        self.tempo_track = next.tempo_track;
        self.clips = next.clips;
        self.revision = next.revision;
        Ok(self.revision)
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.sample_rate_hz as u64);
        hasher.write_u64(self.revision);
        self.tempo_track.hash_into(&mut hasher);
        self.policy.hash_into(&mut hasher);
        hasher.write_u64(self.clips.len() as u64);
        for clip in self.clips.values() {
            clip.hash_into(&mut hasher);
        }
        hasher.finish()
    }
}

fn rebase_single_clip(
    clip: &AudioClipStretchMap,
    _old_tempo: &TempoTrack,
    new_tempo: &TempoTrack,
    change_span: &TempoChangeSpan,
    sample_rate_hz: u32,
    policy: RebasePolicy,
) -> Result<ClipRebaseReport, AnchorRebaseError> {
    clip.validate()?;
    let bounds = clip.algorithm.bounds()?;
    let affected = match change_span.first_changed_tick {
        Some(t0) => clip.clip_end_tick >= t0,
        None => false,
    };

    let (new_clip_start_tick, new_clip_end_tick, new_clip_start_sec, new_clip_end_sec) =
        match clip.timebase_mode {
            ClipTimebaseMode::MusicalBeats => {
                let s_sec = new_tempo.tick_to_seconds(clip.clip_start_tick);
                let e_sec = new_tempo.tick_to_seconds(clip.clip_end_tick);
                (clip.clip_start_tick, clip.clip_end_tick, s_sec, e_sec)
            }
            ClipTimebaseMode::LinearTime | ClipTimebaseMode::HybridBoundaryLocked => {
                let s_tick = new_tempo.seconds_to_tick(clip.clip_start_sec)?;
                let e_tick = new_tempo.seconds_to_tick(clip.clip_end_sec)?;
                (
                    s_tick,
                    e_tick.max(s_tick.saturating_add(1)),
                    clip.clip_start_sec,
                    clip.clip_end_sec,
                )
            }
        };

    let first_src = clip.anchors[0].source_sample;
    let last_src = clip.anchors[clip.anchors.len() - 1].source_sample;
    let src_span = last_src.saturating_sub(first_src).max(1) as f64;
    let new_tl_span = (new_clip_end_sec - new_clip_start_sec).max(EPSILON_SEC);
    let sr_f = sample_rate_hz as f64;
    let min_gap_sec = policy.min_anchor_gap_samples as f64 / sr_f;

    let mut warnings = Vec::new();
    let mut provisional: Vec<(StretchAnchor, AnchorRebaseDelta)> =
        Vec::with_capacity(clip.anchors.len());

    for anchor in &clip.anchors {
        let effective_policy = match clip.timebase_mode {
            ClipTimebaseMode::LinearTime => AnchorPinPolicy::TimeLocked,
            ClipTimebaseMode::MusicalBeats | ClipTimebaseMode::HybridBoundaryLocked => {
                anchor.pin_policy
            }
        };
        let (mut new_tick, mut new_sec, snapped) = match effective_policy {
            AnchorPinPolicy::BeatLocked => {
                let t = anchor.musical_tick;
                let s = new_tempo.tick_to_seconds(t);
                (t, s, false)
            }
            AnchorPinPolicy::TimeLocked => {
                let s = anchor.timeline_sec;
                let t = new_tempo.seconds_to_tick(s)?;
                (t, s, false)
            }
            AnchorPinPolicy::SourceRatioLocked => {
                let ratio = (anchor.source_sample.saturating_sub(first_src)) as f64 / src_span;
                let s = new_clip_start_sec + ratio * new_tl_span;
                let t = new_tempo.seconds_to_tick(s)?;
                (t, s, false)
            }
            AnchorPinPolicy::TransientMagnetSnap => {
                let (snapped_tick, did_snap) = policy
                    .grid_quantize
                    .apply_to_tick(anchor.musical_tick, anchor.locked);
                let s = new_tempo.tick_to_seconds(snapped_tick);
                (snapped_tick, s, did_snap)
            }
        };

        if clip.timebase_mode == ClipTimebaseMode::HybridBoundaryLocked {
            if new_sec < new_clip_start_sec {
                new_sec = new_clip_start_sec;
                new_tick = new_tempo.seconds_to_tick(new_sec)?;
            } else if new_sec > new_clip_end_sec {
                new_sec = new_clip_end_sec;
                new_tick = new_tempo.seconds_to_tick(new_sec)?;
            }
        }

        let new_sample = seconds_to_samples(new_sec, sample_rate_hz, policy.rounding_mode)?;
        let exact_sample = new_sec * sr_f;
        let drift = (new_sample as f64 - exact_sample).abs();
        if drift > 0.49 {
            warnings.push(RebaseWarning {
                clip_id: clip.clip_id,
                anchor_id: Some(anchor.anchor_id),
                kind: RebaseWarningKind::SubSampleDriftDetected,
                detail_zh: format!(
                    "锚点 {} 亚采样舍入偏移 {:.3} 采样点",
                    anchor.anchor_id, drift
                ),
            });
        }

        let updated = StretchAnchor {
            anchor_id: anchor.anchor_id,
            source_sample: anchor.source_sample,
            musical_tick: new_tick,
            timeline_sec: new_sec,
            timeline_sample: new_sample,
            pin_policy: anchor.pin_policy,
            locked: anchor.locked,
            transient_confidence_bps: anchor.transient_confidence_bps,
            label: anchor.label.clone(),
        };
        let delta = AnchorRebaseDelta {
            anchor_id: anchor.anchor_id,
            old_tick: anchor.musical_tick,
            new_tick,
            old_sec: anchor.timeline_sec,
            new_sec,
            old_sample: anchor.timeline_sample,
            new_sample,
            sub_sample_drift: drift,
            snapped_to_grid: snapped,
            ratio_clamped: false,
            merged_removed: false,
        };
        provisional.push((updated, delta));
    }

    let mut resolved_anchors: Vec<StretchAnchor> = Vec::with_capacity(provisional.len());
    let mut resolved_deltas: Vec<AnchorRebaseDelta> = Vec::with_capacity(provisional.len());

    for (mut anchor, mut delta) in provisional {
        if let Some(prev) = resolved_anchors.last() {
            let gap_sec = anchor.timeline_sec - prev.timeline_sec;
            if gap_sec < min_gap_sec {
                match policy.collapse_strategy {
                    AnchorCollapseStrategy::StrictReject => {
                        return Err(AnchorRebaseError::AnchorCollapseViolation {
                            clip_id: clip.clip_id,
                            prev_anchor_id: prev.anchor_id,
                            curr_anchor_id: anchor.anchor_id,
                            gap_sec,
                            min_gap_sec,
                        });
                    }
                    AnchorCollapseStrategy::EnforceMinGap => {
                        let pushed_sec = prev.timeline_sec + min_gap_sec;
                        let pushed_tick = new_tempo.seconds_to_tick(pushed_sec)?;
                        let pushed_sample =
                            seconds_to_samples(pushed_sec, sample_rate_hz, policy.rounding_mode)?;
                        anchor.timeline_sec = pushed_sec;
                        anchor.musical_tick = pushed_tick;
                        anchor.timeline_sample = pushed_sample;
                        delta.new_sec = pushed_sec;
                        delta.new_tick = pushed_tick;
                        delta.new_sample = pushed_sample;
                        warnings.push(RebaseWarning {
                            clip_id: clip.clip_id,
                            anchor_id: Some(anchor.anchor_id),
                            kind: RebaseWarningKind::AnchorGapEnforced,
                            detail_zh: format!(
                                "锚点 {} 与前序锚点 {} 间距不足，已推开至 {:.6} 秒",
                                anchor.anchor_id, prev.anchor_id, pushed_sec
                            ),
                        });
                    }
                    AnchorCollapseStrategy::MergeLowerConfidence => {
                        let prev_conf = prev.transient_confidence_bps;
                        let curr_conf = anchor.transient_confidence_bps;
                        if curr_conf <= prev_conf {
                            delta.merged_removed = true;
                            warnings.push(RebaseWarning {
                                clip_id: clip.clip_id,
                                anchor_id: Some(anchor.anchor_id),
                                kind: RebaseWarningKind::LowConfidenceAnchorMerged,
                                detail_zh: format!(
                                    "锚点 {}（置信度 {}）与前序高置信度锚点 {} 折叠，已合并移除",
                                    anchor.anchor_id, curr_conf, prev.anchor_id
                                ),
                            });
                            resolved_deltas.push(delta);
                            continue;
                        } else if let Some(prev_removed) = resolved_anchors.pop() {
                            if let Some(prev_delta) = resolved_deltas
                                .iter_mut()
                                .rev()
                                .find(|d| d.anchor_id == prev_removed.anchor_id)
                            {
                                prev_delta.merged_removed = true;
                            }
                            warnings.push(RebaseWarning {
                                clip_id: clip.clip_id,
                                anchor_id: Some(prev_removed.anchor_id),
                                kind: RebaseWarningKind::LowConfidenceAnchorMerged,
                                detail_zh: format!(
                                    "前序锚点 {}（置信度 {}）被高置信度锚点 {} 取代合并",
                                    prev_removed.anchor_id, prev_conf, anchor.anchor_id
                                ),
                            });
                        }
                    }
                }
            }
        }
        resolved_anchors.push(anchor);
        resolved_deltas.push(delta);
    }

    if resolved_anchors.len() < 2 {
        return Err(AnchorRebaseError::InsufficientAnchors {
            clip_id: clip.clip_id,
            anchor_count: resolved_anchors.len(),
        });
    }

    for idx in 1..resolved_anchors.len() {
        let prev_src = resolved_anchors[idx - 1].source_sample;
        let curr_src = resolved_anchors[idx].source_sample;
        let src_sec = curr_src.saturating_sub(prev_src) as f64 / sr_f;
        if src_sec <= EPSILON_SEC {
            continue;
        }
        let prev_sec = resolved_anchors[idx - 1].timeline_sec;
        let curr_sec = resolved_anchors[idx].timeline_sec;
        let ratio = (curr_sec - prev_sec) / src_sec;
        if ratio < bounds.min_ratio || ratio > bounds.max_ratio {
            let curr_id = resolved_anchors[idx].anchor_id;
            match policy.ratio_clamp_mode {
                RatioClampMode::StrictReject => {
                    return Err(AnchorRebaseError::StretchRatioOutOfBounds {
                        clip_id: clip.clip_id,
                        start_anchor_id: resolved_anchors[idx - 1].anchor_id,
                        end_anchor_id: curr_id,
                        ratio,
                        min_ratio: bounds.min_ratio,
                        max_ratio: bounds.max_ratio,
                    });
                }
                RatioClampMode::ClampAndWarn => {
                    let clamped_ratio = ratio.clamp(bounds.min_ratio, bounds.max_ratio);
                    let clamped_sec = prev_sec + clamped_ratio * src_sec;
                    let clamped_tick = new_tempo.seconds_to_tick(clamped_sec)?;
                    let clamped_sample =
                        seconds_to_samples(clamped_sec, sample_rate_hz, policy.rounding_mode)?;
                    let shift = clamped_sec - curr_sec;
                    resolved_anchors[idx].timeline_sec = clamped_sec;
                    resolved_anchors[idx].musical_tick = clamped_tick;
                    resolved_anchors[idx].timeline_sample = clamped_sample;
                    if let Some(d) = resolved_deltas.iter_mut().find(|d| d.anchor_id == curr_id) {
                        d.new_sec = clamped_sec;
                        d.new_tick = clamped_tick;
                        d.new_sample = clamped_sample;
                        d.ratio_clamped = true;
                    }
                    if shift > 0.0 {
                        for later in (idx + 1)..resolved_anchors.len() {
                            if resolved_anchors[later].timeline_sec
                                <= resolved_anchors[later - 1].timeline_sec + min_gap_sec
                            {
                                let next_sec =
                                    resolved_anchors[later - 1].timeline_sec + min_gap_sec;
                                let next_tick = new_tempo.seconds_to_tick(next_sec)?;
                                let next_sample = seconds_to_samples(
                                    next_sec,
                                    sample_rate_hz,
                                    policy.rounding_mode,
                                )?;
                                let later_id = resolved_anchors[later].anchor_id;
                                resolved_anchors[later].timeline_sec = next_sec;
                                resolved_anchors[later].musical_tick = next_tick;
                                resolved_anchors[later].timeline_sample = next_sample;
                                if let Some(d) =
                                    resolved_deltas.iter_mut().find(|d| d.anchor_id == later_id)
                                {
                                    d.new_sec = next_sec;
                                    d.new_tick = next_tick;
                                    d.new_sample = next_sample;
                                }
                            }
                        }
                    }
                    warnings.push(RebaseWarning {
                        clip_id: clip.clip_id,
                        anchor_id: Some(curr_id),
                        kind: RebaseWarningKind::StretchRatioClampedToLimit,
                        detail_zh: format!(
                            "锚点段 ({} -> {}) 伸缩比 {:.3} 越界，已钳制为 {:.3}",
                            resolved_anchors[idx - 1].anchor_id,
                            curr_id,
                            ratio,
                            clamped_ratio
                        ),
                    });
                }
                RatioClampMode::FlagArtifactOnly => {
                    warnings.push(RebaseWarning {
                        clip_id: clip.clip_id,
                        anchor_id: Some(curr_id),
                        kind: RebaseWarningKind::StretchRatioExceedsHardLimit,
                        detail_zh: format!(
                            "锚点段 ({} -> {}) 伸缩比 {:.3} 超出硬极限 [{:.3}, {:.3}]",
                            resolved_anchors[idx - 1].anchor_id,
                            curr_id,
                            ratio,
                            bounds.min_ratio,
                            bounds.max_ratio
                        ),
                    });
                }
            }
        } else if ratio < bounds.warn_min_ratio || ratio > bounds.warn_max_ratio {
            warnings.push(RebaseWarning {
                clip_id: clip.clip_id,
                anchor_id: Some(resolved_anchors[idx].anchor_id),
                kind: RebaseWarningKind::StretchRatioOutsideOptimal,
                detail_zh: format!(
                    "锚点段 ({} -> {}) 伸缩比 {:.3} 超出最佳区间 [{:.3}, {:.3}]",
                    resolved_anchors[idx - 1].anchor_id,
                    resolved_anchors[idx].anchor_id,
                    ratio,
                    bounds.warn_min_ratio,
                    bounds.warn_max_ratio
                ),
            });
        }
    }

    let last_anchor_sec = match resolved_anchors.last() {
        Some(a) => a.timeline_sec,
        None => new_clip_end_sec,
    };
    let final_end_sec = new_clip_end_sec.max(last_anchor_sec);
    let final_end_tick = new_tempo
        .seconds_to_tick(final_end_sec)?
        .max(new_clip_end_tick);

    let rebased_clip = AudioClipStretchMap {
        clip_id: clip.clip_id,
        track_id: clip.track_id,
        clip_name: clip.clip_name.clone(),
        timebase_mode: clip.timebase_mode,
        algorithm: clip.algorithm,
        source_total_samples: clip.source_total_samples,
        clip_start_tick: new_clip_start_tick,
        clip_end_tick: final_end_tick,
        clip_start_sec: new_clip_start_sec,
        clip_end_sec: final_end_sec,
        anchors: resolved_anchors,
    };

    let segments = rebased_clip.segment_metrics(sample_rate_hz)?;
    let mut min_ratio = f64::INFINITY;
    let mut max_ratio = 0.0f64;
    let mut max_artifact_risk_bps = 0u16;
    for seg in &segments {
        if seg.stretch_ratio < min_ratio {
            min_ratio = seg.stretch_ratio;
        }
        if seg.stretch_ratio > max_ratio {
            max_ratio = seg.stretch_ratio;
        }
        if seg.artifact_risk_bps > max_artifact_risk_bps {
            max_artifact_risk_bps = seg.artifact_risk_bps;
        }
    }
    if !min_ratio.is_finite() {
        min_ratio = 1.0;
    }

    Ok(ClipRebaseReport {
        clip_id: clip.clip_id,
        affected_by_tempo_change: affected,
        old_clip_start_sec: clip.clip_start_sec,
        new_clip_start_sec,
        old_clip_end_sec: clip.clip_end_sec,
        new_clip_end_sec: final_end_sec,
        deltas: resolved_deltas,
        segments,
        max_stretch_ratio: max_ratio,
        min_stretch_ratio: min_ratio,
        max_artifact_risk_bps,
        warnings,
        rebased_clip,
    })
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AnchorRebaseError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AnchorRebaseError::InvalidSampleRate {
            sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    Ok(())
}

fn seconds_to_samples(
    seconds: f64,
    sample_rate_hz: u32,
    rounding: SubSampleRoundingMode,
) -> Result<u64, AnchorRebaseError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(AnchorRebaseError::InvalidTimelineSeconds { seconds });
    }
    let raw = seconds * sample_rate_hz as f64;
    let rounded = match rounding {
        SubSampleRoundingMode::NearestSample => raw.round(),
        SubSampleRoundingMode::FloorSample => raw.floor(),
        SubSampleRoundingMode::ZeroCrossingBias => {
            let f = raw.floor();
            let frac = raw - f;
            if frac >= 0.75 { f + 1.0 } else { f }
        }
    };
    if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
        return Err(AnchorRebaseError::TimelineSampleOverflow { seconds });
    }
    Ok(rounded as u64)
}

fn interpolate_bpm(bpm0: f64, bpm1: f64, u: f64, curve: TempoCurveKind) -> f64 {
    let uc = u.clamp(0.0, 1.0);
    match curve {
        TempoCurveKind::Step => bpm0,
        TempoCurveKind::LinearRamp => bpm0 + (bpm1 - bpm0) * uc,
        TempoCurveKind::ExponentialRamp => {
            if (bpm1 - bpm0).abs() <= EPSILON_BPM {
                bpm0
            } else {
                bpm0 * (bpm1 / bpm0).powf(uc)
            }
        }
        TempoCurveKind::SCurveSmooth => {
            let s = uc * uc * (3.0 - 2.0 * uc);
            bpm0 + (bpm1 - bpm0) * s
        }
    }
}

fn integrate_segment_seconds(beats: f64, bpm0: f64, bpm1: f64, curve: TempoCurveKind) -> f64 {
    integrate_partial_segment_seconds(beats, 1.0, bpm0, bpm1, curve)
}

fn integrate_partial_segment_seconds(
    total_beats: f64,
    u_end: f64,
    bpm0: f64,
    bpm1: f64,
    curve: TempoCurveKind,
) -> f64 {
    let ue = u_end.clamp(0.0, 1.0);
    if total_beats <= 0.0 || ue <= 0.0 {
        return 0.0;
    }
    match curve {
        TempoCurveKind::Step => (60.0 * total_beats * ue) / bpm0,
        TempoCurveKind::LinearRamp => {
            let b_end = bpm0 + (bpm1 - bpm0) * ue;
            let diff = bpm1 - bpm0;
            if diff.abs() <= EPSILON_BPM {
                (60.0 * total_beats * ue) / bpm0
            } else {
                (60.0 * total_beats / diff) * (b_end / bpm0).ln()
            }
        }
        TempoCurveKind::ExponentialRamp => {
            if (bpm1 - bpm0).abs() <= EPSILON_BPM {
                (60.0 * total_beats * ue) / bpm0
            } else {
                let ln_ratio = (bpm1 / bpm0).ln();
                let b_end = bpm0 * (bpm1 / bpm0).powf(ue);
                (60.0 * total_beats / ln_ratio) * (1.0 / bpm0 - 1.0 / b_end)
            }
        }
        TempoCurveKind::SCurveSmooth => {
            let n = SIMPSON_SUBINTERVALS;
            let h = ue / n as f64;
            let mut sum = 1.0 / interpolate_bpm(bpm0, bpm1, 0.0, curve)
                + 1.0 / interpolate_bpm(bpm0, bpm1, ue, curve);
            for k in 1..n {
                let uk = h * k as f64;
                let weight = if k % 2 == 0 { 2.0 } else { 4.0 };
                sum += weight / interpolate_bpm(bpm0, bpm1, uk, curve);
            }
            60.0 * total_beats * (h / 3.0) * sum
        }
    }
}

fn invert_segment_fraction(
    total_beats: f64,
    local_sec: f64,
    bpm0: f64,
    bpm1: f64,
    curve: TempoCurveKind,
) -> f64 {
    if total_beats <= 0.0 || local_sec <= 0.0 {
        return 0.0;
    }
    match curve {
        TempoCurveKind::Step => ((local_sec * bpm0) / (60.0 * total_beats)).clamp(0.0, 1.0),
        TempoCurveKind::LinearRamp => {
            let diff = bpm1 - bpm0;
            if diff.abs() <= EPSILON_BPM {
                ((local_sec * bpm0) / (60.0 * total_beats)).clamp(0.0, 1.0)
            } else {
                let exp_term = (local_sec * diff / (60.0 * total_beats)).exp();
                ((bpm0 * (exp_term - 1.0)) / diff).clamp(0.0, 1.0)
            }
        }
        TempoCurveKind::ExponentialRamp => {
            if (bpm1 - bpm0).abs() <= EPSILON_BPM {
                ((local_sec * bpm0) / (60.0 * total_beats)).clamp(0.0, 1.0)
            } else {
                let ln_ratio = (bpm1 / bpm0).ln();
                let inv_b_end = (1.0 / bpm0) - (local_sec * ln_ratio) / (60.0 * total_beats);
                if inv_b_end <= 0.0 {
                    1.0
                } else {
                    let b_end = 1.0 / inv_b_end;
                    ((b_end / bpm0).ln() / ln_ratio).clamp(0.0, 1.0)
                }
            }
        }
        TempoCurveKind::SCurveSmooth => {
            let mut lo = 0.0f64;
            let mut hi = 1.0f64;
            for _ in 0..48 {
                let mid = 0.5 * (lo + hi);
                let sec = integrate_partial_segment_seconds(total_beats, mid, bpm0, bpm1, curve);
                if sec < local_sec {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
    }
}

fn compute_segment_artifact_risk_bps(ratio: f64, bounds: StretchRatioBounds) -> u16 {
    if !ratio.is_finite() || ratio <= 0.0 {
        return 10_000;
    }
    if ratio >= bounds.warn_min_ratio && ratio <= bounds.warn_max_ratio {
        let dist = (ratio - 1.0).abs();
        let norm = (dist * 1500.0).round() as u32;
        return norm.min(2500) as u16;
    }
    if ratio >= bounds.min_ratio && ratio <= bounds.max_ratio {
        let excess = if ratio < bounds.warn_min_ratio {
            (bounds.warn_min_ratio - ratio) / (bounds.warn_min_ratio - bounds.min_ratio).max(1e-6)
        } else {
            (ratio - bounds.warn_max_ratio) / (bounds.max_ratio - bounds.warn_max_ratio).max(1e-6)
        };
        let score = 3000.0 + excess.clamp(0.0, 1.0) * 4500.0;
        return (score.round() as u32).min(8000) as u16;
    }
    10_000
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= byte as u64;
        self.state = self.state.wrapping_mul(FNV1A_PRIME);
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, val: u64) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_f64(&mut self, val: f64) {
        let normalized = if val == 0.0 { 0.0f64 } else { val };
        self.write_u64(normalized.to_bits());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum AnchorRebaseError {
    InvalidPpq {
        ppq: u64,
    },
    EmptyTempoTrack,
    MissingInitialTempoNode {
        first_tick: u64,
    },
    InvalidBpm {
        tick: u64,
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    NonMonotonicTempoNodes {
        prev_tick: u64,
        curr_tick: u64,
    },
    InvalidTempoScaleFactor {
        factor: f64,
    },
    CannotRemoveInitialTempoNode,
    TempoNodeNotFound {
        tick: u64,
    },
    PpqMismatch {
        left_ppq: u64,
        right_ppq: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    InvalidTimelineSeconds {
        seconds: f64,
    },
    TimelineTickOverflow {
        seconds: f64,
    },
    TimelineSampleOverflow {
        seconds: f64,
    },
    InvalidStretchBounds {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidSourceLength {
        clip_id: u64,
        source_total_samples: u64,
    },
    InvalidClipTickRange {
        clip_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidClipTimeRange {
        clip_id: u64,
        start_sec: f64,
        end_sec: f64,
    },
    InsufficientAnchors {
        clip_id: u64,
        anchor_count: usize,
    },
    DuplicateAnchorId {
        clip_id: u64,
        anchor_id: u64,
    },
    AnchorSourceOutOfBounds {
        clip_id: u64,
        anchor_id: u64,
        source_sample: u64,
        source_total_samples: u64,
    },
    InvalidConfidenceBps {
        anchor_id: u64,
        confidence_bps: u16,
    },
    NonMonotonicSourceAnchors {
        clip_id: u64,
        prev_sample: u64,
        curr_sample: u64,
    },
    AnchorTimelineInverted {
        clip_id: u64,
        anchor_id: u64,
        prev_sec: f64,
        curr_sec: f64,
    },
    InvalidGridSpec {
        grid_ticks: u64,
        strength_bps: u16,
    },
    InvalidMinAnchorGap {
        min_gap_samples: u64,
    },
    InvalidUndoDepth {
        depth: usize,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    RevisionConflict {
        base_revision: u64,
        current_revision: u64,
    },
    UndoStackEmpty,
    RedoStackEmpty,
    AnchorCollapseViolation {
        clip_id: u64,
        prev_anchor_id: u64,
        curr_anchor_id: u64,
        gap_sec: f64,
        min_gap_sec: f64,
    },
    StretchRatioOutOfBounds {
        clip_id: u64,
        start_anchor_id: u64,
        end_anchor_id: u64,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
}

impl fmt::Display for AnchorRebaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(f, "无效的每四分音符刻度数：{ppq}（必须大于 0）"),
            Self::EmptyTempoTrack => write!(f, "变速轨不能为空，至少需包含零时刻初始速度节点"),
            Self::MissingInitialTempoNode { first_tick } => {
                write!(
                    f,
                    "变速轨首个节点必须位于 0 刻度，当前首节点位于 {first_tick}"
                )
            }
            Self::InvalidBpm {
                tick,
                bpm,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "刻度 {tick} 处的速度值 {bpm} 超出允许范围 [{min_bpm}, {max_bpm}]"
            ),
            Self::NonMonotonicTempoNodes {
                prev_tick,
                curr_tick,
            } => write!(
                f,
                "变速轨节点刻度必须严格递增：前序 {prev_tick}，当前 {curr_tick}"
            ),
            Self::InvalidTempoScaleFactor { factor } => {
                write!(f, "全局变速缩放系数无效：{factor}（必须为有限正数）")
            }
            Self::CannotRemoveInitialTempoNode => {
                write!(f, "禁止删除位于 0 刻度的初始变速节点")
            }
            Self::TempoNodeNotFound { tick } => {
                write!(f, "未在变速轨中找到位于刻度 {tick} 的速度节点")
            }
            Self::PpqMismatch {
                left_ppq,
                right_ppq,
            } => write!(f, "两条变速轨的刻度分辨率不一致：{left_ppq} 与 {right_ppq}"),
            Self::InvalidSampleRate {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => write!(
                f,
                "采样率 {sample_rate_hz} Hz 超出支持范围 [{min_hz}, {max_hz}] Hz"
            ),
            Self::InvalidTimelineSeconds { seconds } => {
                write!(f, "时间轴秒数无效：{seconds}（必须为非负有限实数）")
            }
            Self::TimelineTickOverflow { seconds } => {
                write!(f, "时间轴秒数 {seconds} 换算为乐谱刻度时发生整数溢出")
            }
            Self::TimelineSampleOverflow { seconds } => {
                write!(f, "时间轴秒数 {seconds} 换算为采样点位置时发生整数溢出")
            }
            Self::InvalidStretchBounds {
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "音频伸缩比上下限配置无效：最小 {min_ratio}，最大 {max_ratio}"
            ),
            Self::InvalidSourceLength {
                clip_id,
                source_total_samples,
            } => write!(
                f,
                "音频片段 {clip_id} 的源采样总长度无效：{source_total_samples}"
            ),
            Self::InvalidClipTickRange {
                clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "音频片段 {clip_id} 的刻度区间无效：起点 {start_tick} 不小于终点 {end_tick}"
            ),
            Self::InvalidClipTimeRange {
                clip_id,
                start_sec,
                end_sec,
            } => write!(
                f,
                "音频片段 {clip_id} 的时间区间无效：起点 {start_sec} 秒，终点 {end_sec} 秒"
            ),
            Self::InsufficientAnchors {
                clip_id,
                anchor_count,
            } => write!(
                f,
                "音频片段 {clip_id} 伸缩锚点数量不足：当前 {anchor_count} 个（至少需要 2 个）"
            ),
            Self::DuplicateAnchorId { clip_id, anchor_id } => {
                write!(f, "音频片段 {clip_id} 存在重复的伸缩锚点编号：{anchor_id}")
            }
            Self::AnchorSourceOutOfBounds {
                clip_id,
                anchor_id,
                source_sample,
                source_total_samples,
            } => write!(
                f,
                "片段 {clip_id} 锚点 {anchor_id} 的源采样位置 {source_sample} 超出总长度 {source_total_samples}"
            ),
            Self::InvalidConfidenceBps {
                anchor_id,
                confidence_bps,
            } => write!(
                f,
                "锚点 {anchor_id} 的瞬态置信度 {confidence_bps} 超出万分比上限 10000"
            ),
            Self::NonMonotonicSourceAnchors {
                clip_id,
                prev_sample,
                curr_sample,
            } => write!(
                f,
                "片段 {clip_id} 的锚点源采样位置必须严格递增：前序 {prev_sample}，当前 {curr_sample}"
            ),
            Self::AnchorTimelineInverted {
                clip_id,
                anchor_id,
                prev_sec,
                curr_sec,
            } => write!(
                f,
                "片段 {clip_id} 锚点 {anchor_id} 出现时间轴倒置：前序 {prev_sec:.6} 秒，当前 {curr_sec:.6} 秒"
            ),
            Self::InvalidGridSpec {
                grid_ticks,
                strength_bps,
            } => write!(
                f,
                "网格吸附配置无效：网格刻度 {grid_ticks}，吸附强度 {strength_bps} bps"
            ),
            Self::InvalidMinAnchorGap { min_gap_samples } => {
                write!(f, "最小锚点采样间隔无效：{min_gap_samples}（必须大于 0）")
            }
            Self::InvalidUndoDepth { depth } => {
                write!(f, "撤销栈最大深度无效：{depth}（必须大于 0）")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "工作区中已存在编号为 {clip_id} 的音频片段")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "工作区中未找到编号为 {clip_id} 的音频片段")
            }
            Self::RevisionConflict {
                base_revision,
                current_revision,
            } => write!(
                f,
                "修订号乐观锁冲突：提交基线修订号 {base_revision}，当前工作区修订号 {current_revision}"
            ),
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无法执行撤销操作"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，无法执行重做操作"),
            Self::AnchorCollapseViolation {
                clip_id,
                prev_anchor_id,
                curr_anchor_id,
                gap_sec,
                min_gap_sec,
            } => write!(
                f,
                "片段 {clip_id} 锚点 {prev_anchor_id} 与 {curr_anchor_id} 发生折叠冲突：间距 {gap_sec:.6} 秒小于下限 {min_gap_sec:.6} 秒"
            ),
            Self::StretchRatioOutOfBounds {
                clip_id,
                start_anchor_id,
                end_anchor_id,
                ratio,
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "片段 {clip_id} 锚点段 ({start_anchor_id} -> {end_anchor_id}) 伸缩比 {ratio:.4} 超出算法硬极限 [{min_ratio:.4}, {max_ratio:.4}]"
            ),
        }
    }
}

impl std::error::Error for AnchorRebaseError {}

#[cfg(test)]
mod tests;
