use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_STEP_COUNT: usize = 1;
const MAX_STEP_COUNT: usize = 64;
const MAX_SWING: f64 = 0.5;
const MAX_DECLICK_RATIO: f64 = 0.5;
const DEFAULT_STEP_VALUE: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub enum StepEnvelopeError {
    InvalidStepCount(usize),
    InvalidBarCount(f64),
    InvalidStepIndex { index: usize, count: usize },
    InvalidValue(f64),
    InvalidTension(f64),
    InvalidSwing(f64),
    InvalidPhaseOffset(f64),
    InvalidSmoothingRatio(f64),
    InvalidSampleCount(usize),
    InvalidPresetParam(&'static str),
    InvalidDrawSize { width: usize, height: usize },
}

impl fmt::Display for StepEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount(count) => {
                write!(f, "步数必须在 1 到 64 之间，当前值：{count}")
            }
            Self::InvalidBarCount(bars) => {
                write!(f, "小节数必须为有限正数，当前值：{bars}")
            }
            Self::InvalidStepIndex { index, count } => {
                write!(f, "步进索引越界：{index}（总步数：{count}）")
            }
            Self::InvalidValue(value) => {
                write!(
                    f,
                    "步进值必须是位于 0.0 到 1.0 之间的有限数值，当前值：{value}"
                )
            }
            Self::InvalidTension(tension) => {
                write!(
                    f,
                    "斜率张力必须是位于 -1.0 到 1.0 之间的有限数值，当前值：{tension}"
                )
            }
            Self::InvalidSwing(swing) => {
                write!(
                    f,
                    "摇摆量必须是位于 -0.5 到 0.5 之间的有限数值，当前值：{swing}"
                )
            }
            Self::InvalidPhaseOffset(offset) => {
                write!(f, "相位偏移必须是有限数值，当前值：{offset}")
            }
            Self::InvalidSmoothingRatio(ratio) => {
                write!(
                    f,
                    "防咔嗒声边界斜坡比例必须是位于 0.0 到 0.5 之间的有限数值，当前值：{ratio}"
                )
            }
            Self::InvalidSampleCount(count) => {
                write!(f, "采样点数必须大于 0，当前值：{count}")
            }
            Self::InvalidPresetParam(detail) => {
                write!(f, "预设参数无效：{detail}")
            }
            Self::InvalidDrawSize { width, height } => {
                write!(f, "绘图尺寸无效：{width}x{height}")
            }
        }
    }
}

impl Error for StepEnvelopeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepCurveMode {
    Linear,
    Tension,
    Hold,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepNode {
    pub value: f64,
    pub end_value: f64,
    pub tension: f64,
    pub curve: StepCurveMode,
    pub muted: bool,
}

impl StepNode {
    pub fn new(
        value: f64,
        end_value: f64,
        tension: f64,
        curve: StepCurveMode,
    ) -> Result<Self, StepEnvelopeError> {
        validate_unit(value)?;
        validate_unit(end_value)?;
        validate_tension(tension)?;
        Ok(Self {
            value,
            end_value,
            tension,
            curve,
            muted: false,
        })
    }

    pub fn flat(value: f64) -> Result<Self, StepEnvelopeError> {
        Self::new(value, value, 0.0, StepCurveMode::Hold)
    }

    pub fn eval_at(&self, local_t: f64) -> f64 {
        if self.muted {
            return 0.0;
        }
        let t = local_t.clamp(0.0, 1.0);
        let shaped = match self.curve {
            StepCurveMode::Linear => t,
            StepCurveMode::Hold => return self.value,
            StepCurveMode::Smooth => 0.5 - 0.5 * (PI * t).cos(),
            StepCurveMode::Tension => shape_tension(t, self.tension),
        };
        let result = self.value + (self.end_value - self.value) * shaped;
        result.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridDivision {
    WholeBar,
    HalfBar,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl GridDivision {
    pub fn steps_per_bar(self) -> usize {
        match self {
            Self::WholeBar => 1,
            Self::HalfBar => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::SixtyFourth => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetTemplate {
    RampUp,
    RampDown,
    StairUp,
    StairDown,
    GateAlternate,
    GatePulse {
        duty_numerator: usize,
        duty_denominator: usize,
    },
    Triangle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepEnvelopeConfig {
    pub step_count: usize,
    pub bars: f64,
    pub swing: f64,
    pub phase_offset: f64,
    pub declick_ratio: f64,
    pub division: GridDivision,
}

impl StepEnvelopeConfig {
    pub fn new(
        step_count: usize,
        bars: f64,
        swing: f64,
        phase_offset: f64,
        declick_ratio: f64,
        division: GridDivision,
    ) -> Result<Self, StepEnvelopeError> {
        validate_step_count(step_count)?;
        validate_bars(bars)?;
        validate_swing(swing)?;
        validate_phase_offset(phase_offset)?;
        validate_declick_ratio(declick_ratio)?;
        Ok(Self {
            step_count,
            bars,
            swing,
            phase_offset,
            declick_ratio,
            division,
        })
    }

    pub fn default_sixteen() -> Self {
        Self {
            step_count: 16,
            bars: 1.0,
            swing: 0.0,
            phase_offset: 0.0,
            declick_ratio: 0.05,
            division: GridDivision::Sixteenth,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLine {
    pub step_index: usize,
    pub normalized_x: f64,
    pub beat_position: f64,
    pub is_bar_line: bool,
    pub is_swung: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawSegment {
    pub step_index: usize,
    pub start_x: f64,
    pub end_x: f64,
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrawLayout {
    pub width: usize,
    pub height: usize,
    pub grid_lines: Vec<GridLine>,
    pub segments: Vec<DrawSegment>,
    pub step_labels: BTreeMap<usize, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepEnvelopeSpec {
    config: StepEnvelopeConfig,
    steps: Vec<StepNode>,
    metadata: BTreeMap<String, String>,
}

impl StepEnvelopeSpec {
    pub fn new(config: StepEnvelopeConfig) -> Self {
        let count = config.step_count;
        let default_node = StepNode {
            value: DEFAULT_STEP_VALUE,
            end_value: DEFAULT_STEP_VALUE,
            tension: 0.0,
            curve: StepCurveMode::Hold,
            muted: false,
        };
        Self {
            config,
            steps: vec![default_node; count],
            metadata: BTreeMap::new(),
        }
    }

    pub fn from_preset(
        config: StepEnvelopeConfig,
        preset: PresetTemplate,
    ) -> Result<Self, StepEnvelopeError> {
        let mut spec = Self::new(config);
        spec.apply_preset(preset)?;
        Ok(spec)
    }

    pub fn config(&self) -> &StepEnvelopeConfig {
        &self.config
    }

    pub fn steps(&self) -> &[StepNode] {
        &self.steps
    }

    pub fn metadata(&self) -> &BTreeMap<String, String> {
        &self.metadata
    }

    pub fn set_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn set_step(&mut self, index: usize, node: StepNode) -> Result<(), StepEnvelopeError> {
        let slot = self.step_mut(index)?;
        *slot = node;
        Ok(())
    }

    pub fn set_step_value(&mut self, index: usize, value: f64) -> Result<(), StepEnvelopeError> {
        validate_unit(value)?;
        let slot = self.step_mut(index)?;
        slot.value = value;
        Ok(())
    }

    pub fn set_step_end_value(
        &mut self,
        index: usize,
        end_value: f64,
    ) -> Result<(), StepEnvelopeError> {
        validate_unit(end_value)?;
        let slot = self.step_mut(index)?;
        slot.end_value = end_value;
        Ok(())
    }

    pub fn set_step_tension(
        &mut self,
        index: usize,
        tension: f64,
    ) -> Result<(), StepEnvelopeError> {
        validate_tension(tension)?;
        let slot = self.step_mut(index)?;
        slot.tension = tension;
        slot.curve = StepCurveMode::Tension;
        Ok(())
    }

    pub fn set_step_curve(
        &mut self,
        index: usize,
        curve: StepCurveMode,
    ) -> Result<(), StepEnvelopeError> {
        let slot = self.step_mut(index)?;
        slot.curve = curve;
        Ok(())
    }

    pub fn set_step_muted(&mut self, index: usize, muted: bool) -> Result<(), StepEnvelopeError> {
        let slot = self.step_mut(index)?;
        slot.muted = muted;
        Ok(())
    }

    pub fn set_swing(&mut self, swing: f64) -> Result<(), StepEnvelopeError> {
        validate_swing(swing)?;
        self.config.swing = swing;
        Ok(())
    }

    pub fn set_phase_offset(&mut self, phase_offset: f64) -> Result<(), StepEnvelopeError> {
        validate_phase_offset(phase_offset)?;
        self.config.phase_offset = phase_offset;
        Ok(())
    }

    pub fn set_declick_ratio(&mut self, declick_ratio: f64) -> Result<(), StepEnvelopeError> {
        validate_declick_ratio(declick_ratio)?;
        self.config.declick_ratio = declick_ratio;
        Ok(())
    }

    pub fn resize_steps(&mut self, new_count: usize) -> Result<(), StepEnvelopeError> {
        validate_step_count(new_count)?;
        let fill = self.steps.last().copied().unwrap_or(StepNode {
            value: 0.0,
            end_value: 0.0,
            tension: 0.0,
            curve: StepCurveMode::Hold,
            muted: false,
        });
        self.steps.resize(new_count, fill);
        self.config.step_count = new_count;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: PresetTemplate) -> Result<(), StepEnvelopeError> {
        let count = self.config.step_count;
        let nodes = build_preset_nodes(count, preset)?;
        self.steps = nodes;
        Ok(())
    }

    pub fn step_boundaries(&self) -> Vec<(f64, f64)> {
        let count = self.config.step_count;
        let base_width = 1.0 / (count as f64);
        let mut edges = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let mut pos = (i as f64) * base_width;
            if i > 0 && i < count && i % 2 == 1 {
                let offset = self.config.swing * base_width * 0.5;
                pos += offset;
            }
            edges.push(pos.clamp(0.0, 1.0));
        }
        edges[0] = 0.0;
        edges[count] = 1.0;
        let mut result = Vec::with_capacity(count);
        for i in 0..count {
            result.push((edges[i], edges[i + 1]));
        }
        result
    }

    pub fn step_index_at(&self, phase: f64) -> (usize, f64) {
        let wrapped = wrap_unit(phase + self.config.phase_offset);
        let boundaries = self.step_boundaries();
        for (idx, (start, end)) in boundaries.iter().enumerate() {
            let is_last = idx + 1 == boundaries.len();
            if (wrapped >= *start && wrapped < *end) || (is_last && wrapped <= *end) {
                let width = end - start;
                let local_t = if width <= f64::EPSILON {
                    0.0
                } else {
                    ((wrapped - start) / width).clamp(0.0, 1.0)
                };
                return (idx, local_t);
            }
        }
        (self.config.step_count - 1, 1.0)
    }

    pub fn sample_raw(&self, phase: f64) -> f64 {
        let (idx, local_t) = self.step_index_at(phase);
        self.steps[idx].eval_at(local_t)
    }

    pub fn sample_smoothed(&self, phase: f64) -> f64 {
        let ratio = self.config.declick_ratio;
        let (idx, local_t) = self.step_index_at(phase);
        let current = self.steps[idx];
        let raw = current.eval_at(local_t);
        if ratio <= f64::EPSILON {
            return raw;
        }
        let count = self.config.step_count;
        if local_t < ratio {
            let prev_idx = (idx + count - 1) % count;
            let prev_end = self.steps[prev_idx].eval_at(1.0);
            let cur_start = current.eval_at(0.0);
            let mid = 0.5 * (prev_end + cur_start);
            let alpha = local_t / ratio;
            let smooth = 0.5 - 0.5 * (PI * alpha).cos();
            let target = current.eval_at(ratio);
            return (mid + (target - mid) * smooth).clamp(0.0, 1.0);
        }
        if local_t > 1.0 - ratio {
            let next_idx = (idx + 1) % count;
            let next_start = self.steps[next_idx].eval_at(0.0);
            let cur_end = current.eval_at(1.0);
            let mid = 0.5 * (cur_end + next_start);
            let alpha = (local_t - (1.0 - ratio)) / ratio;
            let smooth = 0.5 - 0.5 * (PI * alpha).cos();
            let origin = current.eval_at(1.0 - ratio);
            return (origin + (mid - origin) * smooth).clamp(0.0, 1.0);
        }
        raw
    }

    pub fn sample_block(
        &self,
        start_phase: f64,
        phase_step: f64,
        sample_count: usize,
        smoothed: bool,
    ) -> Result<Vec<f64>, StepEnvelopeError> {
        if sample_count == 0 {
            return Err(StepEnvelopeError::InvalidSampleCount(sample_count));
        }
        if !start_phase.is_finite() || !phase_step.is_finite() {
            return Err(StepEnvelopeError::InvalidPhaseOffset(start_phase));
        }
        let mut out = Vec::with_capacity(sample_count);
        for i in 0..sample_count {
            let phase = start_phase + (i as f64) * phase_step;
            let value = if smoothed {
                self.sample_smoothed(phase)
            } else {
                self.sample_raw(phase)
            };
            out.push(value);
        }
        Ok(out)
    }

    pub fn grid_lines(&self) -> Vec<GridLine> {
        let boundaries = self.step_boundaries();
        let total_beats = self.config.bars * 4.0;
        let per_bar = self.config.division.steps_per_bar();
        let mut lines = Vec::with_capacity(boundaries.len());
        for (idx, (start, _end)) in boundaries.iter().enumerate() {
            let is_bar_line = idx % per_bar == 0;
            let is_swung = idx > 0 && idx % 2 == 1 && self.config.swing.abs() > f64::EPSILON;
            lines.push(GridLine {
                step_index: idx,
                normalized_x: *start,
                beat_position: start * total_beats,
                is_bar_line,
                is_swung,
            });
        }
        lines
    }

    pub fn build_draw_layout(
        &self,
        width: usize,
        height: usize,
        samples_per_step: usize,
        smoothed: bool,
    ) -> Result<DrawLayout, StepEnvelopeError> {
        if width == 0 || height == 0 {
            return Err(StepEnvelopeError::InvalidDrawSize { width, height });
        }
        if samples_per_step == 0 {
            return Err(StepEnvelopeError::InvalidSampleCount(samples_per_step));
        }
        let boundaries = self.step_boundaries();
        let grid_lines = self.grid_lines();
        let mut segments = Vec::with_capacity(boundaries.len());
        let mut step_labels = BTreeMap::new();
        for (idx, (start, end)) in boundaries.iter().enumerate() {
            let span = end - start;
            let mut points = Vec::with_capacity(samples_per_step + 1);
            for s in 0..=samples_per_step {
                let frac = (s as f64) / (samples_per_step as f64);
                let phase = (start + span * frac - self.config.phase_offset).clamp(-10.0, 10.0);
                let norm_val = if smoothed {
                    self.sample_smoothed(phase)
                } else {
                    self.sample_raw(phase)
                };
                let x = (start + span * frac) * (width as f64);
                let y = (1.0 - norm_val) * (height as f64);
                points.push((x, y));
            }
            segments.push(DrawSegment {
                step_index: idx,
                start_x: start * (width as f64),
                end_x: end * (width as f64),
                points,
            });
            step_labels.insert(idx, format!("S{:02}", idx + 1));
        }
        Ok(DrawLayout {
            width,
            height,
            grid_lines,
            segments,
            step_labels,
        })
    }

    pub fn max_boundary_delta(&self, probe_epsilon: f64) -> f64 {
        let eps = probe_epsilon.abs().clamp(1e-7, 1e-3);
        let boundaries = self.step_boundaries();
        let mut max_delta = 0.0_f64;
        for (start, _end) in boundaries {
            let left_phase = start - eps - self.config.phase_offset;
            let right_phase = start + eps - self.config.phase_offset;
            let left = self.sample_smoothed(left_phase);
            let right = self.sample_smoothed(right_phase);
            let delta = (right - left).abs();
            if delta > max_delta {
                max_delta = delta;
            }
        }
        max_delta
    }

    fn step_mut(&mut self, index: usize) -> Result<&mut StepNode, StepEnvelopeError> {
        let count = self.steps.len();
        self.steps
            .get_mut(index)
            .ok_or(StepEnvelopeError::InvalidStepIndex { index, count })
    }
}

fn validate_step_count(count: usize) -> Result<(), StepEnvelopeError> {
    if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&count) {
        return Err(StepEnvelopeError::InvalidStepCount(count));
    }
    Ok(())
}

fn validate_bars(bars: f64) -> Result<(), StepEnvelopeError> {
    if !bars.is_finite() || bars <= 0.0 {
        return Err(StepEnvelopeError::InvalidBarCount(bars));
    }
    Ok(())
}

fn validate_unit(value: f64) -> Result<(), StepEnvelopeError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(StepEnvelopeError::InvalidValue(value));
    }
    Ok(())
}

fn validate_tension(tension: f64) -> Result<(), StepEnvelopeError> {
    if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
        return Err(StepEnvelopeError::InvalidTension(tension));
    }
    Ok(())
}

fn validate_swing(swing: f64) -> Result<(), StepEnvelopeError> {
    if !swing.is_finite() || !(-MAX_SWING..=MAX_SWING).contains(&swing) {
        return Err(StepEnvelopeError::InvalidSwing(swing));
    }
    Ok(())
}

fn validate_phase_offset(offset: f64) -> Result<(), StepEnvelopeError> {
    if !offset.is_finite() {
        return Err(StepEnvelopeError::InvalidPhaseOffset(offset));
    }
    Ok(())
}

fn validate_declick_ratio(ratio: f64) -> Result<(), StepEnvelopeError> {
    if !ratio.is_finite() || !(0.0..=MAX_DECLICK_RATIO).contains(&ratio) {
        return Err(StepEnvelopeError::InvalidSmoothingRatio(ratio));
    }
    Ok(())
}

fn wrap_unit(value: f64) -> f64 {
    let wrapped = value.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn shape_tension(t: f64, tension: f64) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    let clamped_tension = tension.clamp(-1.0, 1.0);
    if clamped_tension.abs() <= f64::EPSILON {
        return clamped_t;
    }
    let exponent = if clamped_tension > 0.0 {
        1.0 + clamped_tension * 3.0
    } else {
        1.0 / (1.0 - clamped_tension * 3.0)
    };
    clamped_t.powf(exponent).clamp(0.0, 1.0)
}

fn build_preset_nodes(
    count: usize,
    preset: PresetTemplate,
) -> Result<Vec<StepNode>, StepEnvelopeError> {
    let mut nodes = Vec::with_capacity(count);
    match preset {
        PresetTemplate::RampUp => {
            for i in 0..count {
                let start = (i as f64) / (count as f64);
                let end = ((i + 1) as f64) / (count as f64);
                nodes.push(StepNode::new(start, end, 0.0, StepCurveMode::Linear)?);
            }
        }
        PresetTemplate::RampDown => {
            for i in 0..count {
                let start = 1.0 - (i as f64) / (count as f64);
                let end = 1.0 - ((i + 1) as f64) / (count as f64);
                nodes.push(StepNode::new(start, end, 0.0, StepCurveMode::Linear)?);
            }
        }
        PresetTemplate::StairUp => {
            for i in 0..count {
                let level = if count == 1 {
                    1.0
                } else {
                    (i as f64) / ((count - 1) as f64)
                };
                nodes.push(StepNode::flat(level)?);
            }
        }
        PresetTemplate::StairDown => {
            for i in 0..count {
                let level = if count == 1 {
                    0.0
                } else {
                    1.0 - (i as f64) / ((count - 1) as f64)
                };
                nodes.push(StepNode::flat(level)?);
            }
        }
        PresetTemplate::GateAlternate => {
            for i in 0..count {
                let level = if i % 2 == 0 { 1.0 } else { 0.0 };
                nodes.push(StepNode::flat(level)?);
            }
        }
        PresetTemplate::GatePulse {
            duty_numerator,
            duty_denominator,
        } => {
            if duty_denominator == 0 || duty_numerator > duty_denominator {
                return Err(StepEnvelopeError::InvalidPresetParam(
                    "门控占空比分子不得大于分母且分母必须大于 0",
                ));
            }
            for i in 0..count {
                let active = (i % duty_denominator) < duty_numerator;
                let level = if active { 1.0 } else { 0.0 };
                nodes.push(StepNode::flat(level)?);
            }
        }
        PresetTemplate::Triangle => {
            for i in 0..count {
                let p0 = (i as f64) / (count as f64);
                let p1 = ((i + 1) as f64) / (count as f64);
                let v0 = triangle_value(p0);
                let v1 = triangle_value(p1);
                nodes.push(StepNode::new(v0, v1, 0.0, StepCurveMode::Linear)?);
            }
        }
    }
    Ok(nodes)
}

fn triangle_value(phase: f64) -> f64 {
    let p = wrap_unit(phase);
    if p < 0.5 {
        (p * 2.0).clamp(0.0, 1.0)
    } else {
        (2.0 - p * 2.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests;
