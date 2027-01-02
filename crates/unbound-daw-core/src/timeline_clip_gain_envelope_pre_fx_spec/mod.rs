use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_GAIN_DB: f64 = -96.0;
const DEFAULT_MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_SILENCE_FLOOR_DB: f64 = -96.0;
const MIN_TENSION: f64 = 0.25;
const MAX_TENSION: f64 = 4.0;
const MAX_ENVELOPE_NODES: usize = 4096;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum ClipGainEnvelopeError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidClampRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidSilenceFloor {
        silence_floor_db: f64,
        min_db: f64,
    },
    InvalidTension {
        tension: f64,
    },
    NegativeLinearGain {
        linear: f64,
    },
    FadeExceedsClipLength {
        fade_in: u64,
        fade_out: u64,
        clip_length: u64,
    },
    OffsetOutOfBounds {
        offset: u64,
        clip_length: u64,
    },
    NodeLimitExceeded {
        limit: usize,
    },
    DuplicateNodeId {
        node_id: u64,
        existing_offset: u64,
    },
    NodeNotFound {
        node_id: u64,
    },
    BlockExceedsClipLength {
        start: u64,
        frames: usize,
        clip_length: u64,
    },
    OrphanedDisabledNode {
        node_id: u64,
    },
    LengthOverflow,
}

impl fmt::Display for ClipGainEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 必须为有限数值")
            }
            Self::InvalidClampRange { min_db, max_db } => {
                write!(
                    f,
                    "无效的增益钳位区间：min_db={min_db} 必须小于 max_db={max_db}"
                )
            }
            Self::InvalidSilenceFloor {
                silence_floor_db,
                min_db,
            } => {
                write!(
                    f,
                    "无效的静音阈值：silence_floor_db={silence_floor_db} 必须大于等于 min_db={min_db}"
                )
            }
            Self::InvalidTension { tension } => {
                write!(
                    f,
                    "无效的斜率张力系数：{tension}，允许范围为 [{MIN_TENSION}, {MAX_TENSION}]"
                )
            }
            Self::NegativeLinearGain { linear } => {
                write!(f, "线性增益不能为负数：{linear}")
            }
            Self::FadeExceedsClipLength {
                fade_in,
                fade_out,
                clip_length,
            } => {
                write!(
                    f,
                    "淡入与淡出总长度 ({fade_in} + {fade_out}) 超过片段长度 {clip_length}"
                )
            }
            Self::OffsetOutOfBounds {
                offset,
                clip_length,
            } => {
                write!(f, "采样偏移 {offset} 超出片段长度 {clip_length}")
            }
            Self::NodeLimitExceeded { limit } => {
                write!(f, "增益包络节点数量超过上限 {limit}")
            }
            Self::DuplicateNodeId {
                node_id,
                existing_offset,
            } => {
                write!(f, "节点编号 {node_id} 已存在于采样偏移 {existing_offset}")
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "未找到编号为 {node_id} 的包络节点")
            }
            Self::BlockExceedsClipLength {
                start,
                frames,
                clip_length,
            } => {
                write!(f, "采样块 [{start}, +{frames}) 超出片段长度 {clip_length}")
            }
            Self::OrphanedDisabledNode { node_id } => {
                write!(f, "禁用集合中存在未关联的节点编号 {node_id}")
            }
            Self::LengthOverflow => {
                write!(f, "采样长度计算发生整数溢出")
            }
        }
    }
}

impl std::error::Error for ClipGainEnvelopeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainClampPolicy {
    min_db: f64,
    max_db: f64,
    silence_floor_db: f64,
}

impl Default for GainClampPolicy {
    fn default() -> Self {
        Self {
            min_db: DEFAULT_MIN_GAIN_DB,
            max_db: DEFAULT_MAX_GAIN_DB,
            silence_floor_db: DEFAULT_SILENCE_FLOOR_DB,
        }
    }
}

impl GainClampPolicy {
    pub fn new(
        min_db: f64,
        max_db: f64,
        silence_floor_db: f64,
    ) -> Result<Self, ClipGainEnvelopeError> {
        if !min_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "min_db" });
        }
        if !max_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "max_db" });
        }
        if !silence_floor_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue {
                field: "silence_floor_db",
            });
        }
        if min_db >= max_db {
            return Err(ClipGainEnvelopeError::InvalidClampRange { min_db, max_db });
        }
        if silence_floor_db < min_db || silence_floor_db > max_db {
            return Err(ClipGainEnvelopeError::InvalidSilenceFloor {
                silence_floor_db,
                min_db,
            });
        }
        Ok(Self {
            min_db,
            max_db,
            silence_floor_db,
        })
    }

    pub fn min_db(&self) -> f64 {
        self.min_db
    }

    pub fn max_db(&self) -> f64 {
        self.max_db
    }

    pub fn silence_floor_db(&self) -> f64 {
        self.silence_floor_db
    }

    pub fn clamp_db(&self, db: f64) -> Result<(f64, bool), ClipGainEnvelopeError> {
        if !db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "gain_db" });
        }
        let clamped = db.clamp(self.min_db, self.max_db);
        let was_clamped = (clamped - db).abs() > EPSILON;
        Ok((clamped, was_clamped))
    }

    pub fn db_to_linear(&self, db: f64) -> Result<f64, ClipGainEnvelopeError> {
        let (clamped, _) = self.clamp_db(db)?;
        if clamped <= self.silence_floor_db + EPSILON {
            return Ok(0.0);
        }
        Ok(10.0_f64.powf(clamped / 20.0))
    }

    pub fn linear_to_db(&self, linear: f64) -> Result<f64, ClipGainEnvelopeError> {
        if !linear.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue {
                field: "linear_gain",
            });
        }
        if linear < 0.0 {
            return Err(ClipGainEnvelopeError::NegativeLinearGain { linear });
        }
        if linear <= 0.0 {
            return Ok(self.silence_floor_db);
        }
        let db = 20.0 * linear.log10();
        if db <= self.silence_floor_db {
            return Ok(self.silence_floor_db);
        }
        let (clamped, _) = self.clamp_db(db)?;
        Ok(clamped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeSlopeKind {
    Hold,
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
}

impl EnvelopeSlopeKind {
    pub fn evaluate_ratio(self, normalized_t: f64, tension: f64) -> f64 {
        let t = normalized_t.clamp(0.0, 1.0);
        let p = tension.clamp(MIN_TENSION, MAX_TENSION);
        match self {
            Self::Hold => {
                if t >= 1.0 - EPSILON {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => t,
            Self::EaseIn => t.powf(p),
            Self::EaseOut => 1.0 - (1.0 - t).powf(p),
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                if (p - 1.0).abs() <= EPSILON {
                    smooth
                } else {
                    smooth.powf(p)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    Exponential,
    Logarithmic,
    SCurve,
}

impl FadeCurveKind {
    pub fn evaluate(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * std::f64::consts::FRAC_PI_2).sin(),
            Self::Exponential => t * t,
            Self::Logarithmic => t.sqrt(),
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipFadeSpec {
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_in_curve: FadeCurveKind,
    pub fade_out_curve: FadeCurveKind,
}

impl Default for ClipFadeSpec {
    fn default() -> Self {
        Self {
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::EqualPower,
            fade_out_curve: FadeCurveKind::EqualPower,
        }
    }
}

impl ClipFadeSpec {
    pub fn validate(&self, clip_length_samples: u64) -> Result<(), ClipGainEnvelopeError> {
        let total = self
            .fade_in_samples
            .checked_add(self.fade_out_samples)
            .ok_or(ClipGainEnvelopeError::LengthOverflow)?;
        if total > clip_length_samples {
            return Err(ClipGainEnvelopeError::FadeExceedsClipLength {
                fade_in: self.fade_in_samples,
                fade_out: self.fade_out_samples,
                clip_length: clip_length_samples,
            });
        }
        Ok(())
    }

    pub fn evaluate_linear(
        &self,
        clip_length_samples: u64,
        sample_offset: u64,
    ) -> Result<f64, ClipGainEnvelopeError> {
        self.validate(clip_length_samples)?;
        if sample_offset > clip_length_samples {
            return Err(ClipGainEnvelopeError::OffsetOutOfBounds {
                offset: sample_offset,
                clip_length: clip_length_samples,
            });
        }
        if clip_length_samples == 0 {
            return Ok(1.0);
        }
        let fade_in_gain = if self.fade_in_samples > 0 && sample_offset < self.fade_in_samples {
            let p = sample_offset as f64 / self.fade_in_samples as f64;
            self.fade_in_curve.evaluate(p)
        } else {
            1.0
        };
        let fade_out_start = clip_length_samples.saturating_sub(self.fade_out_samples);
        let fade_out_gain = if self.fade_out_samples > 0 && sample_offset >= fade_out_start {
            let remaining = clip_length_samples.saturating_sub(sample_offset);
            let p = remaining as f64 / self.fade_out_samples as f64;
            self.fade_out_curve.evaluate(p)
        } else {
            1.0
        };
        Ok((fade_in_gain * fade_out_gain).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipGainNode {
    pub node_id: u64,
    pub sample_offset: u64,
    pub gain_db: f64,
    pub slope_to_next: EnvelopeSlopeKind,
    pub tension: f64,
}

impl ClipGainNode {
    pub fn new(
        node_id: u64,
        sample_offset: u64,
        gain_db: f64,
        slope_to_next: EnvelopeSlopeKind,
        tension: f64,
    ) -> Result<Self, ClipGainEnvelopeError> {
        if !gain_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "gain_db" });
        }
        if !tension.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "tension" });
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
            return Err(ClipGainEnvelopeError::InvalidTension { tension });
        }
        Ok(Self {
            node_id,
            sample_offset,
            gain_db,
            slope_to_next,
            tension,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreFxGainSample {
    pub base_gain_db: f64,
    pub envelope_gain_db: f64,
    pub clamped_combined_db: f64,
    pub envelope_linear: f64,
    pub fade_linear: f64,
    pub combined_pre_fx_linear: f64,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainEnvelopeSpec {
    clip_length_samples: u64,
    base_gain_db: f64,
    clamp_policy: GainClampPolicy,
    fade: ClipFadeSpec,
    nodes: BTreeMap<u64, ClipGainNode>,
    disabled_node_ids: BTreeSet<u64>,
}

impl ClipGainEnvelopeSpec {
    pub fn new(
        clip_length_samples: u64,
        base_gain_db: f64,
        clamp_policy: GainClampPolicy,
        fade: ClipFadeSpec,
    ) -> Result<Self, ClipGainEnvelopeError> {
        let (clamped_base, _) = clamp_policy.clamp_db(base_gain_db)?;
        fade.validate(clip_length_samples)?;
        Ok(Self {
            clip_length_samples,
            base_gain_db: clamped_base,
            clamp_policy,
            fade,
            nodes: BTreeMap::new(),
            disabled_node_ids: BTreeSet::new(),
        })
    }

    pub fn clip_length_samples(&self) -> u64 {
        self.clip_length_samples
    }

    pub fn base_gain_db(&self) -> f64 {
        self.base_gain_db
    }

    pub fn clamp_policy(&self) -> GainClampPolicy {
        self.clamp_policy
    }

    pub fn fade(&self) -> ClipFadeSpec {
        self.fade
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn active_node_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|node| !self.disabled_node_ids.contains(&node.node_id))
            .count()
    }

    pub fn set_base_gain_db(
        &mut self,
        base_gain_db: f64,
    ) -> Result<(f64, bool), ClipGainEnvelopeError> {
        let (clamped, was_clamped) = self.clamp_policy.clamp_db(base_gain_db)?;
        self.base_gain_db = clamped;
        Ok((clamped, was_clamped))
    }

    pub fn set_fade(&mut self, fade: ClipFadeSpec) -> Result<(), ClipGainEnvelopeError> {
        fade.validate(self.clip_length_samples)?;
        self.fade = fade;
        Ok(())
    }

    pub fn upsert_node(
        &mut self,
        mut node: ClipGainNode,
    ) -> Result<Option<ClipGainNode>, ClipGainEnvelopeError> {
        if node.sample_offset > self.clip_length_samples {
            return Err(ClipGainEnvelopeError::OffsetOutOfBounds {
                offset: node.sample_offset,
                clip_length: self.clip_length_samples,
            });
        }
        if !node.tension.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue { field: "tension" });
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&node.tension) {
            return Err(ClipGainEnvelopeError::InvalidTension {
                tension: node.tension,
            });
        }
        let (clamped_db, _) = self.clamp_policy.clamp_db(node.gain_db)?;
        node.gain_db = clamped_db;
        for (&offset, existing) in &self.nodes {
            if existing.node_id == node.node_id && offset != node.sample_offset {
                return Err(ClipGainEnvelopeError::DuplicateNodeId {
                    node_id: node.node_id,
                    existing_offset: offset,
                });
            }
        }
        if !self.nodes.contains_key(&node.sample_offset) && self.nodes.len() >= MAX_ENVELOPE_NODES {
            return Err(ClipGainEnvelopeError::NodeLimitExceeded {
                limit: MAX_ENVELOPE_NODES,
            });
        }
        let previous = self.nodes.insert(node.sample_offset, node);
        if let Some(prev) = previous {
            if prev.node_id != node.node_id {
                self.disabled_node_ids.remove(&prev.node_id);
            }
        }
        Ok(previous)
    }

    pub fn remove_node_at(&mut self, sample_offset: u64) -> Option<ClipGainNode> {
        let removed = self.nodes.remove(&sample_offset)?;
        self.disabled_node_ids.remove(&removed.node_id);
        Some(removed)
    }

    pub fn set_node_disabled(
        &mut self,
        node_id: u64,
        disabled: bool,
    ) -> Result<(), ClipGainEnvelopeError> {
        let exists = self.nodes.values().any(|node| node.node_id == node_id);
        if !exists {
            return Err(ClipGainEnvelopeError::NodeNotFound { node_id });
        }
        if disabled {
            self.disabled_node_ids.insert(node_id);
        } else {
            self.disabled_node_ids.remove(&node_id);
        }
        Ok(())
    }

    pub fn is_node_disabled(&self, node_id: u64) -> bool {
        self.disabled_node_ids.contains(&node_id)
    }

    fn active_neighbors(&self, sample_offset: u64) -> (Option<ClipGainNode>, Option<ClipGainNode>) {
        let mut prev: Option<ClipGainNode> = None;
        let mut next: Option<ClipGainNode> = None;
        for (&offset, &node) in self.nodes.range(..=sample_offset).rev() {
            if !self.disabled_node_ids.contains(&node.node_id) {
                prev = Some(node);
                if offset == sample_offset {
                    return (prev, prev);
                }
                break;
            }
        }
        for (_, &node) in self.nodes.range(sample_offset..) {
            if !self.disabled_node_ids.contains(&node.node_id) {
                next = Some(node);
                break;
            }
        }
        (prev, next)
    }

    pub fn evaluate_envelope_db(&self, sample_offset: u64) -> Result<f64, ClipGainEnvelopeError> {
        if sample_offset > self.clip_length_samples {
            return Err(ClipGainEnvelopeError::OffsetOutOfBounds {
                offset: sample_offset,
                clip_length: self.clip_length_samples,
            });
        }
        let (prev, next) = self.active_neighbors(sample_offset);
        let raw_db = match (prev, next) {
            (None, None) => 0.0,
            (Some(p), None) => p.gain_db,
            (None, Some(n)) => n.gain_db,
            (Some(p), Some(n)) => {
                if p.sample_offset == n.sample_offset {
                    p.gain_db
                } else {
                    let span = (n.sample_offset - p.sample_offset) as f64;
                    let t = (sample_offset - p.sample_offset) as f64 / span;
                    let ratio = p.slope_to_next.evaluate_ratio(t, p.tension);
                    p.gain_db + (n.gain_db - p.gain_db) * ratio
                }
            }
        };
        let (clamped, _) = self.clamp_policy.clamp_db(raw_db)?;
        Ok(clamped)
    }

    pub fn evaluate_envelope_linear(
        &self,
        sample_offset: u64,
    ) -> Result<f64, ClipGainEnvelopeError> {
        let env_db = self.evaluate_envelope_db(sample_offset)?;
        self.clamp_policy.db_to_linear(env_db)
    }

    pub fn compose_pre_fx_gain(
        &self,
        sample_offset: u64,
    ) -> Result<PreFxGainSample, ClipGainEnvelopeError> {
        let envelope_gain_db = self.evaluate_envelope_db(sample_offset)?;
        let envelope_linear = self.clamp_policy.db_to_linear(envelope_gain_db)?;
        let raw_combined_db = self.base_gain_db + envelope_gain_db;
        let (clamped_combined_db, was_clamped) = self.clamp_policy.clamp_db(raw_combined_db)?;
        let combined_gain_linear = self.clamp_policy.db_to_linear(clamped_combined_db)?;
        let fade_linear = self
            .fade
            .evaluate_linear(self.clip_length_samples, sample_offset)?;
        let combined_pre_fx_linear = combined_gain_linear * fade_linear;
        Ok(PreFxGainSample {
            base_gain_db: self.base_gain_db,
            envelope_gain_db,
            clamped_combined_db,
            envelope_linear,
            fade_linear,
            combined_pre_fx_linear,
            was_clamped,
        })
    }

    pub fn evaluate_block_linear(
        &self,
        start_sample: u64,
        frame_count: usize,
    ) -> Result<Vec<f64>, ClipGainEnvelopeError> {
        let end_sample = start_sample
            .checked_add(frame_count as u64)
            .ok_or(ClipGainEnvelopeError::LengthOverflow)?;
        if end_sample > self.clip_length_samples {
            return Err(ClipGainEnvelopeError::BlockExceedsClipLength {
                start: start_sample,
                frames: frame_count,
                clip_length: self.clip_length_samples,
            });
        }
        let mut out = Vec::with_capacity(frame_count);
        for i in 0..frame_count {
            let offset = start_sample + i as u64;
            let sample = self.compose_pre_fx_gain(offset)?;
            out.push(sample.combined_pre_fx_linear);
        }
        Ok(out)
    }

    pub fn segment_slope_db_per_sample(
        &self,
        start_offset: u64,
    ) -> Result<Option<f64>, ClipGainEnvelopeError> {
        if start_offset > self.clip_length_samples {
            return Err(ClipGainEnvelopeError::OffsetOutOfBounds {
                offset: start_offset,
                clip_length: self.clip_length_samples,
            });
        }
        let mut active = self
            .nodes
            .values()
            .filter(|node| !self.disabled_node_ids.contains(&node.node_id))
            .filter(|node| node.sample_offset >= start_offset);
        let first = match active.next() {
            Some(node) if node.sample_offset == start_offset => node,
            _ => return Ok(None),
        };
        let second = match active.next() {
            Some(node) => node,
            None => return Ok(None),
        };
        let span = second.sample_offset.saturating_sub(first.sample_offset);
        if span == 0 {
            return Ok(None);
        }
        Ok(Some((second.gain_db - first.gain_db) / span as f64))
    }

    pub fn audit_invariants(&self) -> Result<(), ClipGainEnvelopeError> {
        self.fade.validate(self.clip_length_samples)?;
        let _ = self.clamp_policy.clamp_db(self.base_gain_db)?;
        if self.nodes.len() > MAX_ENVELOPE_NODES {
            return Err(ClipGainEnvelopeError::NodeLimitExceeded {
                limit: MAX_ENVELOPE_NODES,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for (&offset, node) in &self.nodes {
            if offset > self.clip_length_samples {
                return Err(ClipGainEnvelopeError::OffsetOutOfBounds {
                    offset,
                    clip_length: self.clip_length_samples,
                });
            }
            if !node.tension.is_finite() || !(MIN_TENSION..=MAX_TENSION).contains(&node.tension) {
                return Err(ClipGainEnvelopeError::InvalidTension {
                    tension: node.tension,
                });
            }
            let _ = self.clamp_policy.clamp_db(node.gain_db)?;
            if !seen_ids.insert(node.node_id) {
                return Err(ClipGainEnvelopeError::DuplicateNodeId {
                    node_id: node.node_id,
                    existing_offset: offset,
                });
            }
        }
        for &disabled_id in &self.disabled_node_ids {
            if !seen_ids.contains(&disabled_id) {
                return Err(ClipGainEnvelopeError::OrphanedDisabledNode {
                    node_id: disabled_id,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
