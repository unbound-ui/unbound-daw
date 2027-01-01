use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

const MIN_NODES: usize = 2;
const MAX_NODES: usize = 128;
const MIN_FREE_HZ: f64 = 0.001;
const MAX_FREE_HZ: f64 = 200.0;
const MIN_BPM: f64 = 10.0;
const MAX_BPM: f64 = 999.0;
const MIN_BEATS_PER_CYCLE: f64 = 0.0625;
const MAX_BEATS_PER_CYCLE: f64 = 64.0;
const MIN_SWING_SUBDIVISIONS: u32 = 2;
const MAX_SWING_SUBDIVISIONS: u32 = 64;
const MAX_SMOOTHING_MS: f64 = 5000.0;
const MAX_TENSION: f64 = 8.0;
const MIN_SCURVE_SHARPNESS: f64 = 0.1;
const MAX_SCURVE_SHARPNESS: f64 = 10.0;
const MIN_SAMPLE_RATE: f64 = 1.0;
const MAX_SAMPLE_RATE: f64 = 768000.0;
const PHASE_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum StepLfoError {
    TooFewNodes { count: usize },
    TooManyNodes { count: usize },
    InvalidPhase { phase: f64 },
    InvalidValue { value: f64 },
    InvalidTension { tension: f64 },
    InvalidSCurveSharpness { sharpness: f64 },
    BoundaryNodeMissing,
    DuplicateNodePhase { phase: f64 },
    NodesOutOfOrder,
    NodeIndexOutOfRange { index: usize, count: usize },
    CannotRemoveBoundaryNode { index: usize },
    InvalidFreeHz { hz: f64 },
    InvalidBpm { bpm: f64 },
    InvalidBeatsPerCycle { beats: f64 },
    InvalidSwingAmount { amount: f64 },
    InvalidSwingSubdivisions { subdivisions: u32 },
    InvalidSmoothingMs { cutoff_ms: f64 },
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidDeltaTime { dt_sec: f64 },
    EmptyBlock,
    BlockTooLarge { frames: usize },
}

impl StepLfoError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::TooFewNodes { count } => {
                format!("节点数量不足：至少需要 {MIN_NODES} 个节点，当前为 {count} 个")
            }
            Self::TooManyNodes { count } => {
                format!("节点数量超出上限：最多允许 {MAX_NODES} 个节点，当前为 {count} 个")
            }
            Self::InvalidPhase { phase } => {
                format!("节点相位非法：必须在 0.0 到 1.0 之间，当前为 {phase}")
            }
            Self::InvalidValue { value } => {
                format!("节点幅度非法：必须在 -1.0 到 1.0 之间，当前为 {value}")
            }
            Self::InvalidTension { tension } => {
                format!(
                    "指数曲线张力非法：必须在 -{MAX_TENSION} 到 {MAX_TENSION} 之间，当前为 {tension}"
                )
            }
            Self::InvalidSCurveSharpness { sharpness } => {
                format!(
                    "S 曲线锐度非法：必须在 {MIN_SCURVE_SHARPNESS} 到 {MAX_SCURVE_SHARPNESS} 之间，当前为 {sharpness}"
                )
            }
            Self::BoundaryNodeMissing => String::from(
                "首尾边界节点缺失：第一个节点相位必须为 0.0，最后一个节点相位必须为 1.0",
            ),
            Self::DuplicateNodePhase { phase } => {
                format!("存在重复节点相位：{phase}")
            }
            Self::NodesOutOfOrder => String::from("节点相位必须严格递增排序"),
            Self::NodeIndexOutOfRange { index, count } => {
                format!("节点索引越界：索引 {index}，当前共 {count} 个节点")
            }
            Self::CannotRemoveBoundaryNode { index } => {
                format!("禁止移除首尾边界节点：索引 {index}")
            }
            Self::InvalidFreeHz { hz } => {
                format!("自由频率非法：必须在 {MIN_FREE_HZ} 到 {MAX_FREE_HZ} Hz 之间，当前为 {hz}")
            }
            Self::InvalidBpm { bpm } => {
                format!("速度 BPM 非法：必须在 {MIN_BPM} 到 {MAX_BPM} 之间，当前为 {bpm}")
            }
            Self::InvalidBeatsPerCycle { beats } => {
                format!(
                    "每周期拍数非法：必须在 {MIN_BEATS_PER_CYCLE} 到 {MAX_BEATS_PER_CYCLE} 之间，当前为 {beats}"
                )
            }
            Self::InvalidSwingAmount { amount } => {
                format!("摇摆偏移量非法：必须在 0.0 到 1.0 之间，当前为 {amount}")
            }
            Self::InvalidSwingSubdivisions { subdivisions } => {
                format!(
                    "摇摆细分非法：必须为 {MIN_SWING_SUBDIVISIONS} 到 {MAX_SWING_SUBDIVISIONS} 之间的偶数，当前为 {subdivisions}"
                )
            }
            Self::InvalidSmoothingMs { cutoff_ms } => {
                format!(
                    "平滑滤波时间常数非法：必须在 0.0 到 {MAX_SMOOTHING_MS} 毫秒之间，当前为 {cutoff_ms}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率非法：必须在 {MIN_SAMPLE_RATE} 到 {MAX_SAMPLE_RATE} Hz 之间，当前为 {sample_rate_hz}"
                )
            }
            Self::InvalidDeltaTime { dt_sec } => {
                format!("时间步长非法：必须为有限非负数，当前为 {dt_sec}")
            }
            Self::EmptyBlock => String::from("采样块帧数不能为 0"),
            Self::BlockTooLarge { frames } => {
                format!("采样块帧数超出上限：最多 65536 帧，当前为 {frames}")
            }
        }
    }
}

impl Display for StepLfoError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(&self.message_zh())
    }
}

impl Error for StepLfoError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SegmentCurve {
    Linear,
    Exponential { tension: f64 },
    Step,
    SCurve { sharpness: f64 },
}

impl SegmentCurve {
    pub fn validate(self) -> Result<(), StepLfoError> {
        match self {
            Self::Linear | Self::Step => Ok(()),
            Self::Exponential { tension } => {
                if !tension.is_finite() || tension.abs() > MAX_TENSION {
                    return Err(StepLfoError::InvalidTension { tension });
                }
                Ok(())
            }
            Self::SCurve { sharpness } => {
                if !sharpness.is_finite()
                    || !(MIN_SCURVE_SHARPNESS..=MAX_SCURVE_SHARPNESS).contains(&sharpness)
                {
                    return Err(StepLfoError::InvalidSCurveSharpness { sharpness });
                }
                Ok(())
            }
        }
    }

    pub fn shape(self, t: f64) -> f64 {
        let u = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::Step => {
                if u >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Exponential { tension } => {
                if tension.abs() <= 1e-6 {
                    return u;
                }
                let denom = tension.exp() - 1.0;
                if denom.abs() <= 1e-12 {
                    u
                } else {
                    ((tension * u).exp() - 1.0) / denom
                }
            }
            Self::SCurve { sharpness } => {
                let s = (u * u) * (3.0 - 2.0 * u);
                if sharpness <= 1.0 {
                    let blend = sharpness.clamp(0.1, 1.0);
                    u * (1.0 - blend) + s * blend
                } else {
                    let centered = (s - 0.5) * 2.0;
                    let shaped = centered.signum() * centered.abs().powf(1.0 / sharpness);
                    0.5 + 0.5 * shaped
                }
            }
        }
    }

    fn tag(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Exponential { .. } => 1,
            Self::Step => 2,
            Self::SCurve { .. } => 3,
        }
    }

    fn param(self) -> f64 {
        match self {
            Self::Linear | Self::Step => 0.0,
            Self::Exponential { tension } => tension,
            Self::SCurve { sharpness } => sharpness,
        }
    }
}

pub fn apply_curve(curve: SegmentCurve, t: f64) -> Result<f64, StepLfoError> {
    curve.validate()?;
    Ok(curve.shape(t))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoNode {
    pub phase: f64,
    pub value: f64,
    pub curve: SegmentCurve,
}

impl LfoNode {
    pub fn new(phase: f64, value: f64, curve: SegmentCurve) -> Result<Self, StepLfoError> {
        let node = Self {
            phase,
            value,
            curve,
        };
        node.validate()?;
        Ok(node)
    }

    pub fn validate(&self) -> Result<(), StepLfoError> {
        if !self.phase.is_finite() || !(0.0..=1.0).contains(&self.phase) {
            return Err(StepLfoError::InvalidPhase { phase: self.phase });
        }
        if !self.value.is_finite() || !(-1.0..=1.0).contains(&self.value) {
            return Err(StepLfoError::InvalidValue { value: self.value });
        }
        self.curve.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RateMode {
    FreeHz { hz: f64 },
    BeatSync { bpm: f64, beats_per_cycle: f64 },
}

impl RateMode {
    pub fn validate(self) -> Result<(), StepLfoError> {
        match self {
            Self::FreeHz { hz } => {
                if !hz.is_finite() || !(MIN_FREE_HZ..=MAX_FREE_HZ).contains(&hz) {
                    return Err(StepLfoError::InvalidFreeHz { hz });
                }
                Ok(())
            }
            Self::BeatSync {
                bpm,
                beats_per_cycle,
            } => {
                if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
                    return Err(StepLfoError::InvalidBpm { bpm });
                }
                if !beats_per_cycle.is_finite()
                    || !(MIN_BEATS_PER_CYCLE..=MAX_BEATS_PER_CYCLE).contains(&beats_per_cycle)
                {
                    return Err(StepLfoError::InvalidBeatsPerCycle {
                        beats: beats_per_cycle,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn effective_hz(self) -> Result<f64, StepLfoError> {
        self.validate()?;
        match self {
            Self::FreeHz { hz } => Ok(hz),
            Self::BeatSync {
                bpm,
                beats_per_cycle,
            } => Ok((bpm / 60.0) / beats_per_cycle),
        }
    }

    pub fn switch_to_free_hz(self) -> Result<Self, StepLfoError> {
        let hz = self.effective_hz()?.clamp(MIN_FREE_HZ, MAX_FREE_HZ);
        let mode = Self::FreeHz { hz };
        mode.validate()?;
        Ok(mode)
    }

    pub fn switch_to_beat_sync(self, bpm: f64) -> Result<Self, StepLfoError> {
        if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
            return Err(StepLfoError::InvalidBpm { bpm });
        }
        let hz = self.effective_hz()?;
        let beats_per_cycle = ((bpm / 60.0) / hz).clamp(MIN_BEATS_PER_CYCLE, MAX_BEATS_PER_CYCLE);
        let mode = Self::BeatSync {
            bpm,
            beats_per_cycle,
        };
        mode.validate()?;
        Ok(mode)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackMode {
    Loop,
    OneShot,
    Retrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoRunState {
    Idle,
    Running,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingSpec {
    pub amount: f64,
    pub subdivisions: u32,
}

impl SwingSpec {
    pub fn new(amount: f64, subdivisions: u32) -> Result<Self, StepLfoError> {
        let spec = Self {
            amount,
            subdivisions,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn disabled() -> Self {
        Self {
            amount: 0.0,
            subdivisions: 4,
        }
    }

    pub fn validate(&self) -> Result<(), StepLfoError> {
        if !self.amount.is_finite() || !(0.0..=1.0).contains(&self.amount) {
            return Err(StepLfoError::InvalidSwingAmount {
                amount: self.amount,
            });
        }
        if self.subdivisions < MIN_SWING_SUBDIVISIONS
            || self.subdivisions > MAX_SWING_SUBDIVISIONS
            || self.subdivisions % 2 != 0
        {
            return Err(StepLfoError::InvalidSwingSubdivisions {
                subdivisions: self.subdivisions,
            });
        }
        Ok(())
    }

    pub fn apply_phase(&self, phase: f64) -> f64 {
        if (phase - 1.0).abs() <= PHASE_EPSILON {
            return 1.0;
        }
        let wrapped = phase.rem_euclid(1.0);
        if self.amount <= PHASE_EPSILON {
            return wrapped;
        }
        let pairs = (self.subdivisions / 2) as f64;
        let pair_pos = wrapped * pairs;
        let pair_index = pair_pos.floor();
        let local = pair_pos - pair_index;
        let split = 0.5 + 0.25 * self.amount.clamp(0.0, 1.0);
        let warped_local = if local < split {
            (local / split) * 0.5
        } else {
            0.5 + ((local - split) / (1.0 - split)) * 0.5
        };
        ((pair_index + warped_local) / pairs).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothingSpec {
    pub cutoff_ms: f64,
}

impl SmoothingSpec {
    pub fn new(cutoff_ms: f64) -> Result<Self, StepLfoError> {
        let spec = Self { cutoff_ms };
        spec.validate()?;
        Ok(spec)
    }

    pub fn disabled() -> Self {
        Self { cutoff_ms: 0.0 }
    }

    pub fn validate(&self) -> Result<(), StepLfoError> {
        if !self.cutoff_ms.is_finite() || !(0.0..=MAX_SMOOTHING_MS).contains(&self.cutoff_ms) {
            return Err(StepLfoError::InvalidSmoothingMs {
                cutoff_ms: self.cutoff_ms,
            });
        }
        Ok(())
    }

    pub fn alpha(&self, dt_sec: f64) -> Result<f64, StepLfoError> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(StepLfoError::InvalidDeltaTime { dt_sec });
        }
        if self.cutoff_ms <= 0.0 || dt_sec <= 0.0 {
            return Ok(1.0);
        }
        let tau = self.cutoff_ms * 0.001;
        Ok((1.0 - (-dt_sec / tau).exp()).clamp(0.0, 1.0))
    }
}

pub fn default_triangle_nodes() -> Vec<LfoNode> {
    vec![
        LfoNode {
            phase: 0.0,
            value: -1.0,
            curve: SegmentCurve::Linear,
        },
        LfoNode {
            phase: 0.5,
            value: 1.0,
            curve: SegmentCurve::Linear,
        },
        LfoNode {
            phase: 1.0,
            value: -1.0,
            curve: SegmentCurve::Linear,
        },
    ]
}

pub fn default_saw_nodes() -> Vec<LfoNode> {
    vec![
        LfoNode {
            phase: 0.0,
            value: 1.0,
            curve: SegmentCurve::Linear,
        },
        LfoNode {
            phase: 1.0,
            value: -1.0,
            curve: SegmentCurve::Linear,
        },
    ]
}

pub fn default_step_gate_nodes() -> Vec<LfoNode> {
    vec![
        LfoNode {
            phase: 0.0,
            value: 1.0,
            curve: SegmentCurve::Step,
        },
        LfoNode {
            phase: 0.5,
            value: -1.0,
            curve: SegmentCurve::Step,
        },
        LfoNode {
            phase: 1.0,
            value: -1.0,
            curve: SegmentCurve::Step,
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepLfoShaperSpec {
    nodes: Vec<LfoNode>,
    rate_mode: RateMode,
    swing: SwingSpec,
    smoothing: SmoothingSpec,
    playback_mode: PlaybackMode,
}

impl StepLfoShaperSpec {
    pub fn new(
        nodes: Vec<LfoNode>,
        rate_mode: RateMode,
        swing: SwingSpec,
        smoothing: SmoothingSpec,
        playback_mode: PlaybackMode,
    ) -> Result<Self, StepLfoError> {
        let spec = Self {
            nodes,
            rate_mode,
            swing,
            smoothing,
            playback_mode,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), StepLfoError> {
        let count = self.nodes.len();
        if count < MIN_NODES {
            return Err(StepLfoError::TooFewNodes { count });
        }
        if count > MAX_NODES {
            return Err(StepLfoError::TooManyNodes { count });
        }
        for node in &self.nodes {
            node.validate()?;
        }
        if self.nodes[0].phase.abs() > PHASE_EPSILON
            || (self.nodes[count - 1].phase - 1.0).abs() > PHASE_EPSILON
        {
            return Err(StepLfoError::BoundaryNodeMissing);
        }
        for pair in self.nodes.windows(2) {
            let diff = pair[1].phase - pair[0].phase;
            if diff.abs() <= PHASE_EPSILON {
                return Err(StepLfoError::DuplicateNodePhase {
                    phase: pair[1].phase,
                });
            }
            if diff < 0.0 {
                return Err(StepLfoError::NodesOutOfOrder);
            }
        }
        self.rate_mode.validate()?;
        self.swing.validate()?;
        self.smoothing.validate()
    }

    pub fn nodes(&self) -> &[LfoNode] {
        &self.nodes
    }

    pub fn rate_mode(&self) -> RateMode {
        self.rate_mode
    }

    pub fn swing(&self) -> SwingSpec {
        self.swing
    }

    pub fn smoothing(&self) -> SmoothingSpec {
        self.smoothing
    }

    pub fn playback_mode(&self) -> PlaybackMode {
        self.playback_mode
    }

    pub fn insert_node(&mut self, node: LfoNode) -> Result<usize, StepLfoError> {
        node.validate()?;
        let count = self.nodes.len();
        if count >= MAX_NODES {
            return Err(StepLfoError::TooManyNodes { count: count + 1 });
        }
        for existing in &self.nodes {
            if (existing.phase - node.phase).abs() <= PHASE_EPSILON {
                return Err(StepLfoError::DuplicateNodePhase { phase: node.phase });
            }
        }
        let mut insert_at = self.nodes.len();
        for (idx, existing) in self.nodes.iter().enumerate() {
            if existing.phase > node.phase {
                insert_at = idx;
                break;
            }
        }
        self.nodes.insert(insert_at, node);
        Ok(insert_at)
    }

    pub fn remove_node(&mut self, index: usize) -> Result<LfoNode, StepLfoError> {
        let count = self.nodes.len();
        if index >= count {
            return Err(StepLfoError::NodeIndexOutOfRange { index, count });
        }
        if index == 0 || index == count - 1 {
            return Err(StepLfoError::CannotRemoveBoundaryNode { index });
        }
        if count <= MIN_NODES {
            return Err(StepLfoError::TooFewNodes { count: count - 1 });
        }
        Ok(self.nodes.remove(index))
    }

    pub fn update_node(
        &mut self,
        index: usize,
        value: f64,
        curve: SegmentCurve,
    ) -> Result<(), StepLfoError> {
        let count = self.nodes.len();
        if index >= count {
            return Err(StepLfoError::NodeIndexOutOfRange { index, count });
        }
        let updated = LfoNode::new(self.nodes[index].phase, value, curve)?;
        self.nodes[index] = updated;
        Ok(())
    }

    pub fn move_node_phase(&mut self, index: usize, new_phase: f64) -> Result<(), StepLfoError> {
        let count = self.nodes.len();
        if index >= count {
            return Err(StepLfoError::NodeIndexOutOfRange { index, count });
        }
        if index == 0 || index == count - 1 {
            return Err(StepLfoError::InvalidPhase { phase: new_phase });
        }
        if !new_phase.is_finite() || !(0.0..=1.0).contains(&new_phase) {
            return Err(StepLfoError::InvalidPhase { phase: new_phase });
        }
        let min_phase = self.nodes[index - 1].phase + PHASE_EPSILON;
        let max_phase = self.nodes[index + 1].phase - PHASE_EPSILON;
        if new_phase <= min_phase || new_phase >= max_phase {
            return Err(StepLfoError::NodesOutOfOrder);
        }
        self.nodes[index].phase = new_phase;
        Ok(())
    }

    pub fn set_rate_mode(&mut self, rate_mode: RateMode) -> Result<(), StepLfoError> {
        rate_mode.validate()?;
        self.rate_mode = rate_mode;
        Ok(())
    }

    pub fn set_swing(&mut self, swing: SwingSpec) -> Result<(), StepLfoError> {
        swing.validate()?;
        self.swing = swing;
        Ok(())
    }

    pub fn set_smoothing(&mut self, smoothing: SmoothingSpec) -> Result<(), StepLfoError> {
        smoothing.validate()?;
        self.smoothing = smoothing;
        Ok(())
    }

    pub fn set_playback_mode(&mut self, playback_mode: PlaybackMode) {
        self.playback_mode = playback_mode;
    }

    pub fn evaluate_shape(&self, phase: f64) -> f64 {
        let warped = self.swing.apply_phase(phase);
        if warped <= 0.0 {
            return self.nodes[0].value;
        }
        let last_idx = self.nodes.len() - 1;
        if warped >= 1.0 - PHASE_EPSILON {
            return self.nodes[last_idx].value;
        }
        for pair in self.nodes.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if warped >= left.phase && warped <= right.phase {
                let span = right.phase - left.phase;
                if span <= PHASE_EPSILON {
                    return right.value;
                }
                let local_t = (warped - left.phase) / span;
                let shaped = left.curve.shape(local_t);
                return (left.value + (right.value - left.value) * shaped).clamp(-1.0, 1.0);
            }
        }
        self.nodes[last_idx].value
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed_bytes = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h ^= *b as u64;
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        let feed_f64 = |h: &mut u64, v: f64| {
            let norm = if v == 0.0 { 0.0 } else { v };
            feed_bytes(h, &norm.to_le_bytes());
        };
        feed_bytes(&mut hash, &(self.nodes.len() as u64).to_le_bytes());
        for node in &self.nodes {
            feed_f64(&mut hash, node.phase);
            feed_f64(&mut hash, node.value);
            feed_bytes(&mut hash, &[node.curve.tag()]);
            feed_f64(&mut hash, node.curve.param());
        }
        match self.rate_mode {
            RateMode::FreeHz { hz } => {
                feed_bytes(&mut hash, &[0]);
                feed_f64(&mut hash, hz);
            }
            RateMode::BeatSync {
                bpm,
                beats_per_cycle,
            } => {
                feed_bytes(&mut hash, &[1]);
                feed_f64(&mut hash, bpm);
                feed_f64(&mut hash, beats_per_cycle);
            }
        }
        feed_f64(&mut hash, self.swing.amount);
        feed_bytes(&mut hash, &self.swing.subdivisions.to_le_bytes());
        feed_f64(&mut hash, self.smoothing.cutoff_ms);
        let mode_tag = match self.playback_mode {
            PlaybackMode::Loop => 0u8,
            PlaybackMode::OneShot => 1u8,
            PlaybackMode::Retrigger => 2u8,
        };
        feed_bytes(&mut hash, &[mode_tag]);
        hash
    }
}

#[derive(Debug, Clone)]
pub struct StepLfoShaper {
    spec: StepLfoShaperSpec,
    phase: f64,
    smoothed_value: f64,
    state: LfoRunState,
    cycle_count: u64,
}

impl StepLfoShaper {
    pub fn new(spec: StepLfoShaperSpec) -> Result<Self, StepLfoError> {
        spec.validate()?;
        let initial = spec.evaluate_shape(0.0);
        Ok(Self {
            spec,
            phase: 0.0,
            smoothed_value: initial,
            state: LfoRunState::Idle,
            cycle_count: 0,
        })
    }

    pub fn spec(&self) -> &StepLfoShaperSpec {
        &self.spec
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn current_value(&self) -> f64 {
        self.smoothed_value
    }

    pub fn state(&self) -> LfoRunState {
        self.state
    }

    pub fn cycle_count(&self) -> u64 {
        self.cycle_count
    }

    pub fn trigger(&mut self) {
        match self.spec.playback_mode {
            PlaybackMode::Loop => {
                if self.state != LfoRunState::Running {
                    self.state = LfoRunState::Running;
                }
            }
            PlaybackMode::OneShot => {
                self.phase = 0.0;
                self.state = LfoRunState::Running;
                self.smoothed_value = self.spec.evaluate_shape(0.0);
            }
            PlaybackMode::Retrigger => {
                self.phase = 0.0;
                self.state = LfoRunState::Running;
                self.smoothed_value = self.spec.evaluate_shape(0.0);
            }
        }
    }

    pub fn stop(&mut self) {
        self.state = LfoRunState::Idle;
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.cycle_count = 0;
        self.state = LfoRunState::Idle;
        self.smoothed_value = self.spec.evaluate_shape(0.0);
    }

    pub fn switch_rate_preserving_phase(
        &mut self,
        next_mode: RateMode,
    ) -> Result<(), StepLfoError> {
        self.spec.set_rate_mode(next_mode)
    }

    pub fn advance(&mut self, dt_sec: f64) -> Result<f64, StepLfoError> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(StepLfoError::InvalidDeltaTime { dt_sec });
        }
        let hz = self.spec.rate_mode.effective_hz()?;
        if self.state == LfoRunState::Running && dt_sec > 0.0 {
            let next_phase = self.phase + hz * dt_sec;
            match self.spec.playback_mode {
                PlaybackMode::Loop | PlaybackMode::Retrigger => {
                    let completed = next_phase.floor() as u64;
                    self.cycle_count = self.cycle_count.saturating_add(completed);
                    self.phase = next_phase.rem_euclid(1.0);
                }
                PlaybackMode::OneShot => {
                    if next_phase >= 1.0 {
                        self.phase = 1.0;
                        self.cycle_count = self.cycle_count.saturating_add(1);
                        self.state = LfoRunState::Finished;
                    } else {
                        self.phase = next_phase;
                    }
                }
            }
        }
        let raw = self.spec.evaluate_shape(self.phase);
        let alpha = self.spec.smoothing.alpha(dt_sec)?;
        self.smoothed_value += (raw - self.smoothed_value) * alpha;
        Ok(self.smoothed_value)
    }

    pub fn sample_block(
        &mut self,
        sample_rate_hz: f64,
        frames: usize,
    ) -> Result<Vec<f64>, StepLfoError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate_hz)
        {
            return Err(StepLfoError::InvalidSampleRate { sample_rate_hz });
        }
        if frames == 0 {
            return Err(StepLfoError::EmptyBlock);
        }
        if frames > 65536 {
            return Err(StepLfoError::BlockTooLarge { frames });
        }
        let dt_sec = 1.0 / sample_rate_hz;
        let mut out = Vec::with_capacity(frames);
        for _ in 0..frames {
            out.push(self.advance(dt_sec)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
