use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_MIN_DB: f64 = -96.0;
const DEFAULT_MAX_DB: f64 = 24.0;
const DEFAULT_GAIN_DB: f64 = 0.0;
const DEFAULT_MAX_NODES: usize = 4_096;
const DEFAULT_MIN_SPACING: u64 = 1;
const DEFAULT_SMOOTHING_FRAMES: u32 = 32;
const MIN_TENSION: f64 = -1.0;
const MAX_TENSION: f64 = 1.0;
const MIN_LINEAR_EPS: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GainEnvelopeCurve {
    Hold,
    Linear,
    SmoothStep,
    EqualPower,
    Exponential,
    Logarithmic,
    SCurve,
}

impl GainEnvelopeCurve {
    pub fn all() -> [GainEnvelopeCurve; 7] {
        [
            GainEnvelopeCurve::Hold,
            GainEnvelopeCurve::Linear,
            GainEnvelopeCurve::SmoothStep,
            GainEnvelopeCurve::EqualPower,
            GainEnvelopeCurve::Exponential,
            GainEnvelopeCurve::Logarithmic,
            GainEnvelopeCurve::SCurve,
        ]
    }

    pub fn code(&self) -> &'static str {
        match self {
            GainEnvelopeCurve::Hold => "hold",
            GainEnvelopeCurve::Linear => "linear",
            GainEnvelopeCurve::SmoothStep => "smooth_step",
            GainEnvelopeCurve::EqualPower => "equal_power",
            GainEnvelopeCurve::Exponential => "exponential",
            GainEnvelopeCurve::Logarithmic => "logarithmic",
            GainEnvelopeCurve::SCurve => "s_curve",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            GainEnvelopeCurve::Hold => "阶梯保持",
            GainEnvelopeCurve::Linear => "线性插值",
            GainEnvelopeCurve::SmoothStep => "三次平滑",
            GainEnvelopeCurve::EqualPower => "等功率曲线",
            GainEnvelopeCurve::Exponential => "指数曲线",
            GainEnvelopeCurve::Logarithmic => "对数曲线",
            GainEnvelopeCurve::SCurve => "五次S型曲线",
        }
    }

    pub fn evaluate(&self, t: f64, tension: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let clamped_tension = tension.clamp(MIN_TENSION, MAX_TENSION);
        match self {
            GainEnvelopeCurve::Hold => {
                if clamped_t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            GainEnvelopeCurve::Linear => clamped_t,
            GainEnvelopeCurve::SmoothStep => clamped_t * clamped_t * (3.0 - 2.0 * clamped_t),
            GainEnvelopeCurve::EqualPower => (clamped_t * std::f64::consts::FRAC_PI_2).sin(),
            GainEnvelopeCurve::Exponential => {
                let exponent = (2.0_f64).powf(1.0 + clamped_tension * 2.0);
                clamped_t.powf(exponent)
            }
            GainEnvelopeCurve::Logarithmic => {
                let exponent = (2.0_f64).powf(1.0 + clamped_tension * 2.0);
                1.0 - (1.0 - clamped_t).powf(exponent)
            }
            GainEnvelopeCurve::SCurve => {
                let base = clamped_t
                    * clamped_t
                    * clamped_t
                    * (clamped_t * (clamped_t * 6.0 - 15.0) + 10.0);
                let shape = 1.0 + clamped_tension * 0.5;
                if shape <= 1.0 {
                    base
                } else {
                    let centered = (base - 0.5) * 2.0;
                    let sign = if centered < 0.0 { -1.0 } else { 1.0 };
                    0.5 + 0.5 * sign * centered.abs().powf(1.0 / shape)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GainEnvelopeError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidGainRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidMaxNodes {
        value: usize,
    },
    InvalidMinSpacing {
        value: u64,
    },
    InvalidSmoothingFrames {
        value: u32,
    },
    InvalidTension {
        value: f64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    GainOutOfRange {
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    PositionOutOfClip {
        position: u64,
        clip_length: u64,
    },
    DuplicatePosition {
        position: u64,
    },
    UnsortedNodes {
        prev: u64,
        next: u64,
    },
    NodeSpacingTooSmall {
        prev: u64,
        next: u64,
        min_spacing: u64,
    },
    TooManyNodes {
        count: usize,
        max_nodes: usize,
    },
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidScaleFactor {
        factor: f64,
    },
    InvalidTolerance {
        tolerance_db: f64,
    },
    EmptyRange,
    NodeNotFound {
        position: u64,
    },
}

impl GainEnvelopeError {
    pub fn message_zh(&self) -> String {
        match self {
            GainEnvelopeError::InvalidSampleRate { value } => {
                format!("采样率无效：{value}，必须大于 0")
            }
            GainEnvelopeError::InvalidGainRange { min_db, max_db } => {
                format!("增益范围无效：下限 {min_db:.2} dB 必须严格小于上限 {max_db:.2} dB")
            }
            GainEnvelopeError::InvalidMaxNodes { value } => {
                format!("最大节点数无效：{value}，必须大于 0")
            }
            GainEnvelopeError::InvalidMinSpacing { value } => {
                format!("最小节点间距无效：{value}，必须大于 0")
            }
            GainEnvelopeError::InvalidSmoothingFrames { value } => {
                format!("平滑帧数无效：{value}，必须大于 0")
            }
            GainEnvelopeError::InvalidTension { value } => {
                format!("曲线张力无效：{value:.4}，必须位于 [-1.0, 1.0] 区间内")
            }
            GainEnvelopeError::NonFiniteValue { field } => {
                format!("字段 {field} 包含非有限数值")
            }
            GainEnvelopeError::GainOutOfRange {
                gain_db,
                min_db,
                max_db,
            } => {
                format!("增益值 {gain_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB")
            }
            GainEnvelopeError::PositionOutOfClip {
                position,
                clip_length,
            } => {
                format!("节点采样位置 {position} 超出片段长度 {clip_length}")
            }
            GainEnvelopeError::DuplicatePosition { position } => {
                format!("存在重复的节点采样位置：{position}")
            }
            GainEnvelopeError::UnsortedNodes { prev, next } => {
                format!("节点未按采样位置升序排列：前节点 {prev}，后节点 {next}")
            }
            GainEnvelopeError::NodeSpacingTooSmall {
                prev,
                next,
                min_spacing,
            } => {
                format!("节点间距过小：前节点 {prev}，后节点 {next}，最小允许间距 {min_spacing}")
            }
            GainEnvelopeError::TooManyNodes { count, max_nodes } => {
                format!("节点数量 {count} 超过上限 {max_nodes}")
            }
            GainEnvelopeError::InvalidRange { start, end } => {
                format!("时间范围无效：起始 {start} 必须严格小于结束 {end}")
            }
            GainEnvelopeError::InvalidScaleFactor { factor } => {
                format!("时间缩放系数无效：{factor:.4}，必须为大于 0 的有限值")
            }
            GainEnvelopeError::InvalidTolerance { tolerance_db } => {
                format!("简化容差无效：{tolerance_db:.4} dB，必须为大于或等于 0 的有限值")
            }
            GainEnvelopeError::EmptyRange => "渲染帧数为 0，无法输出增益缓冲".to_string(),
            GainEnvelopeError::NodeNotFound { position } => {
                format!("未找到采样位置为 {position} 的包络节点")
            }
        }
    }
}

impl fmt::Display for GainEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for GainEnvelopeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GainEnvelopePolicy {
    pub sample_rate: u32,
    pub min_db: f64,
    pub max_db: f64,
    pub default_gain_db: f64,
    pub max_nodes: usize,
    pub min_spacing_samples: u64,
    pub smoothing_frames: u32,
}

impl GainEnvelopePolicy {
    pub fn standard() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            min_db: DEFAULT_MIN_DB,
            max_db: DEFAULT_MAX_DB,
            default_gain_db: DEFAULT_GAIN_DB,
            max_nodes: DEFAULT_MAX_NODES,
            min_spacing_samples: DEFAULT_MIN_SPACING,
            smoothing_frames: DEFAULT_SMOOTHING_FRAMES,
        }
    }

    pub fn new(
        sample_rate: u32,
        min_db: f64,
        max_db: f64,
        default_gain_db: f64,
        max_nodes: usize,
        min_spacing_samples: u64,
        smoothing_frames: u32,
    ) -> Result<Self, GainEnvelopeError> {
        let policy = Self {
            sample_rate,
            min_db,
            max_db,
            default_gain_db,
            max_nodes,
            min_spacing_samples,
            smoothing_frames,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), GainEnvelopeError> {
        if self.sample_rate == 0 {
            return Err(GainEnvelopeError::InvalidSampleRate {
                value: self.sample_rate,
            });
        }
        if !self.min_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "最小增益"
            });
        }
        if !self.max_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "最大增益"
            });
        }
        if self.min_db >= self.max_db {
            return Err(GainEnvelopeError::InvalidGainRange {
                min_db: self.min_db,
                max_db: self.max_db,
            });
        }
        if !self.default_gain_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "默认增益"
            });
        }
        self.check_db(self.default_gain_db)?;
        if self.max_nodes == 0 {
            return Err(GainEnvelopeError::InvalidMaxNodes {
                value: self.max_nodes,
            });
        }
        if self.min_spacing_samples == 0 {
            return Err(GainEnvelopeError::InvalidMinSpacing {
                value: self.min_spacing_samples,
            });
        }
        if self.smoothing_frames == 0 {
            return Err(GainEnvelopeError::InvalidSmoothingFrames {
                value: self.smoothing_frames,
            });
        }
        Ok(())
    }

    pub fn check_db(&self, gain_db: f64) -> Result<(), GainEnvelopeError> {
        if !gain_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue { field: "增益值" });
        }
        if gain_db < self.min_db || gain_db > self.max_db {
            return Err(GainEnvelopeError::GainOutOfRange {
                gain_db,
                min_db: self.min_db,
                max_db: self.max_db,
            });
        }
        Ok(())
    }

    pub fn clamp_db(&self, gain_db: f64) -> Result<f64, GainEnvelopeError> {
        if !gain_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue { field: "增益值" });
        }
        Ok(gain_db.clamp(self.min_db, self.max_db))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainEnvelopeNode {
    pub position_samples: u64,
    pub gain_db: f64,
    pub curve_to_next: GainEnvelopeCurve,
    pub tension: f64,
}

impl GainEnvelopeNode {
    pub fn new(
        position_samples: u64,
        gain_db: f64,
        curve_to_next: GainEnvelopeCurve,
        tension: f64,
    ) -> Result<Self, GainEnvelopeError> {
        if !gain_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "节点增益"
            });
        }
        if !tension.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "曲线张力"
            });
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
            return Err(GainEnvelopeError::InvalidTension { value: tension });
        }
        Ok(Self {
            position_samples,
            gain_db,
            curve_to_next,
            tension,
        })
    }

    pub fn linear_at(position_samples: u64, gain_db: f64) -> Result<Self, GainEnvelopeError> {
        Self::new(position_samples, gain_db, GainEnvelopeCurve::Linear, 0.0)
    }

    pub fn with_curve(
        position_samples: u64,
        gain_db: f64,
        curve_to_next: GainEnvelopeCurve,
    ) -> Result<Self, GainEnvelopeError> {
        Self::new(position_samples, gain_db, curve_to_next, 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainEnvelopeStats {
    pub node_count: usize,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub avg_gain_db: f64,
    pub peak_linear: f64,
    pub rms_linear: f64,
    pub span_samples: u64,
    pub digest_fnv64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainEnvelope {
    clip_length_samples: u64,
    policy: GainEnvelopePolicy,
    nodes: Vec<GainEnvelopeNode>,
}

impl ClipGainEnvelope {
    pub fn new(
        clip_length_samples: u64,
        policy: GainEnvelopePolicy,
    ) -> Result<Self, GainEnvelopeError> {
        policy.validate()?;
        Ok(Self {
            clip_length_samples,
            policy,
            nodes: Vec::new(),
        })
    }

    pub fn from_nodes(
        clip_length_samples: u64,
        policy: GainEnvelopePolicy,
        nodes: Vec<GainEnvelopeNode>,
    ) -> Result<Self, GainEnvelopeError> {
        policy.validate()?;
        let envelope = Self {
            clip_length_samples,
            policy,
            nodes,
        };
        envelope.validate()?;
        Ok(envelope)
    }

    pub fn clip_length_samples(&self) -> u64 {
        self.clip_length_samples
    }

    pub fn policy(&self) -> &GainEnvelopePolicy {
        &self.policy
    }

    pub fn nodes(&self) -> &[GainEnvelopeNode] {
        &self.nodes
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn validate(&self) -> Result<(), GainEnvelopeError> {
        self.policy.validate()?;
        if self.nodes.len() > self.policy.max_nodes {
            return Err(GainEnvelopeError::TooManyNodes {
                count: self.nodes.len(),
                max_nodes: self.policy.max_nodes,
            });
        }
        let mut prev_pos: Option<u64> = None;
        for node in &self.nodes {
            if !node.gain_db.is_finite() {
                return Err(GainEnvelopeError::NonFiniteValue {
                    field: "节点增益"
                });
            }
            if !node.tension.is_finite() {
                return Err(GainEnvelopeError::NonFiniteValue {
                    field: "曲线张力"
                });
            }
            if !(MIN_TENSION..=MAX_TENSION).contains(&node.tension) {
                return Err(GainEnvelopeError::InvalidTension {
                    value: node.tension,
                });
            }
            self.policy.check_db(node.gain_db)?;
            if node.position_samples > self.clip_length_samples {
                return Err(GainEnvelopeError::PositionOutOfClip {
                    position: node.position_samples,
                    clip_length: self.clip_length_samples,
                });
            }
            if let Some(prev) = prev_pos {
                if node.position_samples == prev {
                    return Err(GainEnvelopeError::DuplicatePosition {
                        position: node.position_samples,
                    });
                }
                if node.position_samples < prev {
                    return Err(GainEnvelopeError::UnsortedNodes {
                        prev,
                        next: node.position_samples,
                    });
                }
                let spacing = node.position_samples - prev;
                if spacing < self.policy.min_spacing_samples {
                    return Err(GainEnvelopeError::NodeSpacingTooSmall {
                        prev,
                        next: node.position_samples,
                        min_spacing: self.policy.min_spacing_samples,
                    });
                }
            }
            prev_pos = Some(node.position_samples);
        }
        Ok(())
    }

    pub fn node_at(&self, position_samples: u64) -> Option<&GainEnvelopeNode> {
        self.nodes
            .binary_search_by_key(&position_samples, |n| n.position_samples)
            .ok()
            .and_then(|idx| self.nodes.get(idx))
    }

    pub fn upsert_node(&mut self, node: GainEnvelopeNode) -> Result<(), GainEnvelopeError> {
        if !node.gain_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "节点增益"
            });
        }
        if !node.tension.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "曲线张力"
            });
        }
        if !(MIN_TENSION..=MAX_TENSION).contains(&node.tension) {
            return Err(GainEnvelopeError::InvalidTension {
                value: node.tension,
            });
        }
        self.policy.check_db(node.gain_db)?;
        if node.position_samples > self.clip_length_samples {
            return Err(GainEnvelopeError::PositionOutOfClip {
                position: node.position_samples,
                clip_length: self.clip_length_samples,
            });
        }
        match self
            .nodes
            .binary_search_by_key(&node.position_samples, |n| n.position_samples)
        {
            Ok(idx) => {
                if let Some(slot) = self.nodes.get_mut(idx) {
                    *slot = node;
                }
                Ok(())
            }
            Err(idx) => {
                if self.nodes.len() >= self.policy.max_nodes {
                    return Err(GainEnvelopeError::TooManyNodes {
                        count: self.nodes.len() + 1,
                        max_nodes: self.policy.max_nodes,
                    });
                }
                if idx > 0
                    && let Some(prev) = self.nodes.get(idx - 1)
                {
                    let spacing = node.position_samples - prev.position_samples;
                    if spacing < self.policy.min_spacing_samples {
                        return Err(GainEnvelopeError::NodeSpacingTooSmall {
                            prev: prev.position_samples,
                            next: node.position_samples,
                            min_spacing: self.policy.min_spacing_samples,
                        });
                    }
                }
                if let Some(next) = self.nodes.get(idx) {
                    let spacing = next.position_samples - node.position_samples;
                    if spacing < self.policy.min_spacing_samples {
                        return Err(GainEnvelopeError::NodeSpacingTooSmall {
                            prev: node.position_samples,
                            next: next.position_samples,
                            min_spacing: self.policy.min_spacing_samples,
                        });
                    }
                }
                self.nodes.insert(idx, node);
                Ok(())
            }
        }
    }

    pub fn remove_node(
        &mut self,
        position_samples: u64,
    ) -> Result<GainEnvelopeNode, GainEnvelopeError> {
        let idx = self
            .nodes
            .binary_search_by_key(&position_samples, |n| n.position_samples)
            .map_err(|_| GainEnvelopeError::NodeNotFound {
                position: position_samples,
            })?;
        Ok(self.nodes.remove(idx))
    }

    pub fn evaluate_db(&self, position_samples: u64) -> f64 {
        let Some(first) = self.nodes.first() else {
            return self.policy.default_gain_db;
        };
        if position_samples <= first.position_samples {
            return first.gain_db;
        }
        let Some(last) = self.nodes.last() else {
            return self.policy.default_gain_db;
        };
        if position_samples >= last.position_samples {
            return last.gain_db;
        }
        match self
            .nodes
            .binary_search_by_key(&position_samples, |n| n.position_samples)
        {
            Ok(idx) => self
                .nodes
                .get(idx)
                .map_or(self.policy.default_gain_db, |n| n.gain_db),
            Err(idx) => {
                let (Some(left), Some(right)) = (self.nodes.get(idx - 1), self.nodes.get(idx))
                else {
                    return self.policy.default_gain_db;
                };
                let span = right.position_samples - left.position_samples;
                if span == 0 {
                    return right.gain_db;
                }
                let t = (position_samples - left.position_samples) as f64 / span as f64;
                let shaped = left.curve_to_next.evaluate(t, left.tension);
                let raw = left.gain_db + (right.gain_db - left.gain_db) * shaped;
                raw.clamp(self.policy.min_db, self.policy.max_db)
            }
        }
    }

    pub fn evaluate_linear(&self, position_samples: u64) -> f64 {
        let db = self.evaluate_db(position_samples);
        db_to_linear_unchecked(db)
    }

    pub fn render_db_block(
        &self,
        start_sample: u64,
        frame_count: usize,
    ) -> Result<Vec<f64>, GainEnvelopeError> {
        if frame_count == 0 {
            return Err(GainEnvelopeError::EmptyRange);
        }
        let mut output = Vec::with_capacity(frame_count);
        for offset in 0..frame_count {
            let pos = start_sample.saturating_add(offset as u64);
            output.push(self.evaluate_db(pos));
        }
        Ok(output)
    }

    pub fn render_linear_block(
        &self,
        start_sample: u64,
        frame_count: usize,
        use_smoothing: bool,
    ) -> Result<Vec<f64>, GainEnvelopeError> {
        if frame_count == 0 {
            return Err(GainEnvelopeError::EmptyRange);
        }
        let mut output = Vec::with_capacity(frame_count);
        if !use_smoothing {
            for offset in 0..frame_count {
                let pos = start_sample.saturating_add(offset as u64);
                output.push(self.evaluate_linear(pos));
            }
            return Ok(output);
        }
        let alpha = 1.0 - (-1.0 / self.policy.smoothing_frames as f64).exp();
        let mut current = self.evaluate_linear(start_sample);
        output.push(current);
        for offset in 1..frame_count {
            let pos = start_sample.saturating_add(offset as u64);
            let target = self.evaluate_linear(pos);
            current += alpha * (target - current);
            output.push(current);
        }
        Ok(output)
    }

    pub fn trim_range(
        &self,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<Self, GainEnvelopeError> {
        if start_sample >= end_sample {
            return Err(GainEnvelopeError::InvalidRange {
                start: start_sample,
                end: end_sample,
            });
        }
        let new_length = end_sample - start_sample;
        let mut result = Self::new(new_length, self.policy.clone())?;
        let start_db = self.evaluate_db(start_sample);
        let end_db = self.evaluate_db(end_sample);
        let start_curve = self
            .nodes
            .iter()
            .rev()
            .find(|n| n.position_samples <= start_sample)
            .map_or(GainEnvelopeCurve::Linear, |n| n.curve_to_next);
        let start_tension = self
            .nodes
            .iter()
            .rev()
            .find(|n| n.position_samples <= start_sample)
            .map_or(0.0, |n| n.tension);
        result.upsert_node(GainEnvelopeNode::new(
            0,
            start_db,
            start_curve,
            start_tension,
        )?)?;
        for node in &self.nodes {
            if node.position_samples > start_sample && node.position_samples < end_sample {
                let shifted = node.position_samples - start_sample;
                if shifted >= self.policy.min_spacing_samples
                    && new_length - shifted >= self.policy.min_spacing_samples
                {
                    result.upsert_node(GainEnvelopeNode::new(
                        shifted,
                        node.gain_db,
                        node.curve_to_next,
                        node.tension,
                    )?)?;
                }
            }
        }
        if new_length >= self.policy.min_spacing_samples {
            result.upsert_node(GainEnvelopeNode::linear_at(new_length, end_db)?)?;
        }
        Ok(result)
    }

    pub fn shift_nodes(&self, delta_samples: i64) -> Result<Self, GainEnvelopeError> {
        let mut shifted = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let new_pos = if delta_samples >= 0 {
                node.position_samples.saturating_add(delta_samples as u64)
            } else {
                node.position_samples
                    .saturating_sub(delta_samples.unsigned_abs())
            };
            if new_pos > self.clip_length_samples {
                return Err(GainEnvelopeError::PositionOutOfClip {
                    position: new_pos,
                    clip_length: self.clip_length_samples,
                });
            }
            shifted.push(GainEnvelopeNode::new(
                new_pos,
                node.gain_db,
                node.curve_to_next,
                node.tension,
            )?);
        }
        Self::from_nodes(self.clip_length_samples, self.policy.clone(), shifted)
    }

    pub fn scale_time(&self, factor: f64) -> Result<Self, GainEnvelopeError> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(GainEnvelopeError::InvalidScaleFactor { factor });
        }
        let new_length = ((self.clip_length_samples as f64) * factor)
            .round()
            .max(1.0) as u64;
        let mut scaled = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let new_pos = ((node.position_samples as f64) * factor).round() as u64;
            scaled.push(GainEnvelopeNode::new(
                new_pos.min(new_length),
                node.gain_db,
                node.curve_to_next,
                node.tension,
            )?);
        }
        Self::from_nodes(new_length, self.policy.clone(), scaled)
    }

    pub fn offset_gain_db(&self, delta_db: f64, clamp: bool) -> Result<Self, GainEnvelopeError> {
        if !delta_db.is_finite() {
            return Err(GainEnvelopeError::NonFiniteValue {
                field: "增益偏移量",
            });
        }
        let mut updated = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let raw = node.gain_db + delta_db;
            let next_db = if clamp {
                self.policy.clamp_db(raw)?
            } else {
                self.policy.check_db(raw)?;
                raw
            };
            updated.push(GainEnvelopeNode::new(
                node.position_samples,
                next_db,
                node.curve_to_next,
                node.tension,
            )?);
        }
        Self::from_nodes(self.clip_length_samples, self.policy.clone(), updated)
    }

    pub fn simplify(&self, tolerance_db: f64) -> Result<Self, GainEnvelopeError> {
        if !tolerance_db.is_finite() || tolerance_db < 0.0 {
            return Err(GainEnvelopeError::InvalidTolerance { tolerance_db });
        }
        if self.nodes.len() <= 2 {
            return Ok(self.clone());
        }
        let mut kept: Vec<GainEnvelopeNode> = Vec::with_capacity(self.nodes.len());
        let Some(first) = self.nodes.first().copied() else {
            return Ok(self.clone());
        };
        kept.push(first);
        for idx in 1..(self.nodes.len() - 1) {
            let (Some(prev), Some(curr), Some(next)) =
                (kept.last(), self.nodes.get(idx), self.nodes.get(idx + 1))
            else {
                continue;
            };
            if prev.curve_to_next != GainEnvelopeCurve::Linear
                || curr.curve_to_next != GainEnvelopeCurve::Linear
            {
                kept.push(*curr);
                continue;
            }
            let span = next.position_samples - prev.position_samples;
            if span == 0 {
                kept.push(*curr);
                continue;
            }
            let t = (curr.position_samples - prev.position_samples) as f64 / span as f64;
            let expected_db = prev.gain_db + (next.gain_db - prev.gain_db) * t;
            if (curr.gain_db - expected_db).abs() > tolerance_db {
                kept.push(*curr);
            }
        }
        if let Some(last) = self.nodes.last().copied() {
            kept.push(last);
        }
        Self::from_nodes(self.clip_length_samples, self.policy.clone(), kept)
    }

    pub fn stats(&self, sample_step: u64) -> Result<GainEnvelopeStats, GainEnvelopeError> {
        let step = sample_step.max(1);
        let mut min_db = f64::INFINITY;
        let mut max_db = f64::NEG_INFINITY;
        let mut sum_db = 0.0;
        let mut sum_sq_lin = 0.0;
        let mut peak_lin = 0.0_f64;
        let mut count = 0_u64;

        let span = self.clip_length_samples;
        let mut pos = 0_u64;
        loop {
            let db = self.evaluate_db(pos);
            let lin = db_to_linear_unchecked(db);
            if db < min_db {
                min_db = db;
            }
            if db > max_db {
                max_db = db;
            }
            sum_db += db;
            sum_sq_lin += lin * lin;
            if lin > peak_lin {
                peak_lin = lin;
            }
            count += 1;
            if pos >= span {
                break;
            }
            let next_pos = pos.saturating_add(step);
            if next_pos >= span {
                if pos != span {
                    pos = span;
                } else {
                    break;
                }
            } else {
                pos = next_pos;
            }
        }

        let denom = count.max(1) as f64;
        Ok(GainEnvelopeStats {
            node_count: self.nodes.len(),
            min_gain_db: min_db,
            max_gain_db: max_db,
            avg_gain_db: sum_db / denom,
            peak_linear: peak_lin,
            rms_linear: (sum_sq_lin / denom).sqrt(),
            span_samples: span,
            digest_fnv64: self.digest_fnv64(),
        })
    }

    pub fn digest_fnv64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.clip_length_samples);
        hash = fnv_update_u32(hash, self.policy.sample_rate);
        hash = fnv_update_f64(hash, self.policy.min_db);
        hash = fnv_update_f64(hash, self.policy.max_db);
        hash = fnv_update_f64(hash, self.policy.default_gain_db);
        hash = fnv_update_u64(hash, self.nodes.len() as u64);
        for node in &self.nodes {
            hash = fnv_update_u64(hash, node.position_samples);
            hash = fnv_update_f64(hash, node.gain_db);
            hash = fnv_update_bytes(hash, node.curve_to_next.code().as_bytes());
            hash = fnv_update_f64(hash, node.tension);
        }
        hash
    }
}

pub fn db_to_linear(db: f64) -> Result<f64, GainEnvelopeError> {
    if !db.is_finite() {
        return Err(GainEnvelopeError::NonFiniteValue {
            field: "分贝增益"
        });
    }
    Ok(db_to_linear_unchecked(db))
}

pub fn linear_to_db(linear: f64, floor_db: f64) -> Result<f64, GainEnvelopeError> {
    if !linear.is_finite() {
        return Err(GainEnvelopeError::NonFiniteValue {
            field: "线性增益"
        });
    }
    if !floor_db.is_finite() {
        return Err(GainEnvelopeError::NonFiniteValue {
            field: "底噪分贝"
        });
    }
    if linear <= MIN_LINEAR_EPS {
        return Ok(floor_db);
    }
    Ok((20.0 * linear.log10()).max(floor_db))
}

fn db_to_linear_unchecked(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_u32(hash: u64, value: u32) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_update_bytes(hash, &normalized.to_bits().to_le_bytes())
}
