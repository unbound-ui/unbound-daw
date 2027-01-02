use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_MAX_LAYERS: usize = 32;
const DEFAULT_MAX_UNDO_STEPS: usize = 64;
const DEFAULT_BOUNDARY_FADE_MS: f64 = 5.0;
const MIN_BOUNDARY_FADE_MS: f64 = 0.5;
const MAX_BOUNDARY_FADE_MS: f64 = 100.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_LOOP_FRAMES: u64 = 64;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 12.0;
const BYTES_PER_SAMPLE: u64 = 4;
const DEFAULT_CHANNELS: u64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LooperStackState {
    Empty,
    RecordingBase,
    Playing,
    Overdubbing,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerRole {
    BaseLoop,
    Overdub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerStatus {
    Active,
    Muted,
    Soloed,
    Undone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    RaisedCosine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoEntryKind {
    CommitBase,
    CommitOverdub,
    MuteToggle,
    SoloToggle,
    GainChange,
    ClearStack,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LooperStackError {
    InvalidConfig(String),
    InvalidLoopLength(u64),
    InvalidSampleRate(u32),
    InvalidFadeWindowMs(f64),
    InvalidGainDb(f64),
    InvalidFeedback(f64),
    InvalidStateTransition {
        from: LooperStackState,
        action: String,
    },
    StackFull {
        current: usize,
        max: usize,
    },
    LayerNotFound(u64),
    NothingToUndo,
    NothingToRedo,
    BaseLayerProtected,
    EmptyBuffer,
    BufferLengthMismatch {
        expected: u64,
        actual: u64,
    },
    DuplicateLayerId(u64),
    NonFiniteSample,
}

impl fmt::Display for LooperStackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "循环器配置无效：{}", msg),
            Self::InvalidLoopLength(len) => write!(f, "循环长度无效：{} 采样帧", len),
            Self::InvalidSampleRate(rate) => write!(f, "采样率超出允许范围：{} Hz", rate),
            Self::InvalidFadeWindowMs(ms) => write!(f, "边界淡入淡出时长无效：{:.3} ms", ms),
            Self::InvalidGainDb(db) => write!(f, "层增益超出范围：{:.2} dB", db),
            Self::InvalidFeedback(fb) => write!(f, "叠录反馈系数超出范围：{:.4}", fb),
            Self::InvalidStateTransition { from, action } => {
                write!(f, "当前状态 {:?} 不允许执行操作：{}", from, action)
            }
            Self::StackFull { current, max } => {
                write!(f, "叠录层栈已满：当前 {} 层，上限 {} 层", current, max)
            }
            Self::LayerNotFound(id) => write!(f, "未找到指定的叠录层编号：{}", id),
            Self::NothingToUndo => write!(f, "撤销栈为空，无法继续撤销"),
            Self::NothingToRedo => write!(f, "重做栈为空，无法继续重做"),
            Self::BaseLayerProtected => write!(f, "基础循环层受保护，不能直接按叠录层移除"),
            Self::EmptyBuffer => write!(f, "音频缓冲区为空，无法执行边界淡化处理"),
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "采样帧长度不匹配：预期 {} 帧，实际 {} 帧",
                    expected, actual
                )
            }
            Self::DuplicateLayerId(id) => write!(f, "叠录层编号重复：{}", id),
            Self::NonFiniteSample => write!(f, "检测到非有限音频采样值（NaN 或无穷大）"),
        }
    }
}

impl Error for LooperStackError {}

#[derive(Clone, Debug, PartialEq)]
pub struct LooperConfig {
    pub sample_rate_hz: u32,
    pub max_layers: usize,
    pub max_undo_steps: usize,
    pub boundary_fade_ms: f64,
    pub fade_curve: FadeCurveShape,
    pub overdub_feedback: f64,
}

impl LooperConfig {
    pub fn default_live() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_layers: DEFAULT_MAX_LAYERS,
            max_undo_steps: DEFAULT_MAX_UNDO_STEPS,
            boundary_fade_ms: DEFAULT_BOUNDARY_FADE_MS,
            fade_curve: FadeCurveShape::EqualPower,
            overdub_feedback: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), LooperStackError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LooperStackError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_layers < 2 {
            return Err(LooperStackError::InvalidConfig(
                "最大层数至少为 2（包含基础层与至少一层叠录）".to_string(),
            ));
        }
        if self.max_undo_steps == 0 {
            return Err(LooperStackError::InvalidConfig(
                "撤销步数上限必须大于 0".to_string(),
            ));
        }
        if !self.boundary_fade_ms.is_finite()
            || self.boundary_fade_ms < MIN_BOUNDARY_FADE_MS
            || self.boundary_fade_ms > MAX_BOUNDARY_FADE_MS
        {
            return Err(LooperStackError::InvalidFadeWindowMs(self.boundary_fade_ms));
        }
        if !self.overdub_feedback.is_finite()
            || self.overdub_feedback < 0.0
            || self.overdub_feedback > 1.0
        {
            return Err(LooperStackError::InvalidFeedback(self.overdub_feedback));
        }
        Ok(())
    }

    pub fn boundary_fade_frames(&self, loop_frames: u64) -> Result<u64, LooperStackError> {
        if loop_frames < MIN_LOOP_FRAMES {
            return Err(LooperStackError::InvalidLoopLength(loop_frames));
        }
        let raw = ((f64::from(self.sample_rate_hz) * self.boundary_fade_ms) / 1_000.0).round();
        let requested = if raw < 1.0 { 1u64 } else { raw as u64 };
        let half = loop_frames / 2;
        Ok(requested.min(half).max(1))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoopLayer {
    pub id: u64,
    pub role: LayerRole,
    pub label: String,
    pub status: LayerStatus,
    pub gain_db: f64,
    pub pan: f64,
    pub frame_count: u64,
    pub peak_linear: f64,
    pub rms_linear: f64,
    pub committed_at_ms: u64,
    pub order_index: usize,
    pub revision: u64,
    pub tags: BTreeSet<String>,
}

impl LoopLayer {
    pub fn linear_gain(&self) -> f64 {
        if self.gain_db <= MIN_GAIN_DB {
            0.0
        } else {
            10.0_f64.powf(self.gain_db / 20.0)
        }
    }

    pub fn is_audible(&self, has_solo: bool) -> bool {
        match self.status {
            LayerStatus::Undone | LayerStatus::Muted => false,
            LayerStatus::Soloed => true,
            LayerStatus::Active => !has_solo,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoundaryFadeEnvelope {
    pub curve: FadeCurveShape,
    pub fade_frames: u64,
    pub loop_frames: u64,
}

impl BoundaryFadeEnvelope {
    pub fn new(
        curve: FadeCurveShape,
        fade_frames: u64,
        loop_frames: u64,
    ) -> Result<Self, LooperStackError> {
        if loop_frames < MIN_LOOP_FRAMES {
            return Err(LooperStackError::InvalidLoopLength(loop_frames));
        }
        let capped = fade_frames.min(loop_frames / 2).max(1);
        Ok(Self {
            curve,
            fade_frames: capped,
            loop_frames,
        })
    }

    pub fn fade_in_gain(&self, frame_index: u64) -> f64 {
        if frame_index >= self.fade_frames {
            return 1.0;
        }
        let t = (frame_index as f64) / (self.fade_frames as f64);
        shape_gain(self.curve, t.clamp(0.0, 1.0))
    }

    pub fn fade_out_gain(&self, frame_index: u64) -> f64 {
        let fade_start = self.loop_frames.saturating_sub(self.fade_frames);
        if frame_index < fade_start {
            return 1.0;
        }
        let remaining = self.loop_frames.saturating_sub(frame_index + 1);
        let t = (remaining as f64) / (self.fade_frames as f64);
        shape_gain(self.curve, t.clamp(0.0, 1.0))
    }

    pub fn envelope_gain(&self, frame_index: u64) -> f64 {
        if frame_index >= self.loop_frames {
            return 0.0;
        }
        let g_in = self.fade_in_gain(frame_index);
        let g_out = self.fade_out_gain(frame_index);
        g_in.min(g_out)
    }

    pub fn apply_to_buffer(&self, samples: &mut [f32]) -> Result<usize, LooperStackError> {
        if samples.is_empty() {
            return Err(LooperStackError::EmptyBuffer);
        }
        if (samples.len() as u64) != self.loop_frames {
            return Err(LooperStackError::BufferLengthMismatch {
                expected: self.loop_frames,
                actual: samples.len() as u64,
            });
        }
        let mut touched = 0usize;
        for (idx, sample) in samples.iter_mut().enumerate() {
            if !sample.is_finite() {
                return Err(LooperStackError::NonFiniteSample);
            }
            let pos = idx as u64;
            let fade_start = self.loop_frames.saturating_sub(self.fade_frames);
            if pos < self.fade_frames || pos >= fade_start {
                let gain = self.envelope_gain(pos) as f32;
                *sample *= gain;
                touched += 1;
            }
        }
        Ok(touched)
    }

    pub fn crossfade_seam(
        &self,
        tail: &[f32],
        head: &[f32],
        out: &mut Vec<f32>,
    ) -> Result<(), LooperStackError> {
        if tail.is_empty() || head.is_empty() {
            return Err(LooperStackError::EmptyBuffer);
        }
        if tail.len() != head.len() {
            return Err(LooperStackError::BufferLengthMismatch {
                expected: tail.len() as u64,
                actual: head.len() as u64,
            });
        }
        out.clear();
        out.reserve(tail.len());
        let len = tail.len() as f64;
        for i in 0..tail.len() {
            let s_tail = tail[i];
            let s_head = head[i];
            if !s_tail.is_finite() || !s_head.is_finite() {
                return Err(LooperStackError::NonFiniteSample);
            }
            let t = if tail.len() == 1 {
                0.5
            } else {
                (i as f64) / (len - 1.0)
            };
            let g_head = shape_gain(self.curve, t) as f32;
            let g_tail = shape_gain(self.curve, 1.0 - t) as f32;
            out.push(s_tail * g_tail + s_head * g_head);
        }
        Ok(())
    }
}

fn shape_gain(curve: FadeCurveShape, t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match curve {
        FadeCurveShape::Linear => clamped,
        FadeCurveShape::EqualPower => (clamped * PI * 0.5).sin(),
        FadeCurveShape::RaisedCosine => 0.5 * (1.0 - (clamped * PI).cos()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct UndoRecord {
    pub step_id: u64,
    pub kind: UndoEntryKind,
    pub layer_id: Option<u64>,
    pub previous_status: Option<LayerStatus>,
    pub next_status: Option<LayerStatus>,
    pub previous_gain_db: Option<f64>,
    pub next_gain_db: Option<f64>,
    pub snapshot_layers: Option<Vec<LoopLayer>>,
    pub snapshot_order: Option<Vec<u64>>,
    pub timestamp_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LooperSnapshot {
    pub state: LooperStackState,
    pub loop_frames: u64,
    pub loop_duration_ms: f64,
    pub active_layer_count: usize,
    pub audible_layer_count: usize,
    pub undone_layer_count: usize,
    pub muted_layer_count: usize,
    pub soloed_layer_count: usize,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub fade_frames: u64,
    pub estimated_memory_bytes: u64,
    pub revision: u64,
}

#[derive(Clone, Debug)]
pub struct LooperOverdubStack {
    config: LooperConfig,
    state: LooperStackState,
    loop_frames: u64,
    next_layer_id: u64,
    next_step_id: u64,
    revision: u64,
    layers: BTreeMap<u64, LoopLayer>,
    layer_order: Vec<u64>,
    undo_stack: Vec<UndoRecord>,
    redo_stack: Vec<UndoRecord>,
}

impl LooperOverdubStack {
    pub fn new(config: LooperConfig) -> Result<Self, LooperStackError> {
        config.validate()?;
        Ok(Self {
            config,
            state: LooperStackState::Empty,
            loop_frames: 0,
            next_layer_id: 1,
            next_step_id: 1,
            revision: 0,
            layers: BTreeMap::new(),
            layer_order: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn config(&self) -> &LooperConfig {
        &self.config
    }

    pub fn state(&self) -> LooperStackState {
        self.state
    }

    pub fn loop_frames(&self) -> u64 {
        self.loop_frames
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn begin_base_record(&mut self) -> Result<(), LooperStackError> {
        match self.state {
            LooperStackState::Empty => {
                self.state = LooperStackState::RecordingBase;
                self.bump_revision();
                Ok(())
            }
            from => Err(LooperStackError::InvalidStateTransition {
                from,
                action: "开始录制基础循环".to_string(),
            }),
        }
    }

    pub fn commit_base_layer(
        &mut self,
        label: String,
        frame_count: u64,
        peak_linear: f64,
        rms_linear: f64,
        timestamp_ms: u64,
    ) -> Result<u64, LooperStackError> {
        if self.state != LooperStackState::RecordingBase {
            return Err(LooperStackError::InvalidStateTransition {
                from: self.state,
                action: "提交基础循环层".to_string(),
            });
        }
        if frame_count < MIN_LOOP_FRAMES {
            return Err(LooperStackError::InvalidLoopLength(frame_count));
        }
        if !peak_linear.is_finite() || !rms_linear.is_finite() {
            return Err(LooperStackError::NonFiniteSample);
        }
        let id = self.allocate_layer_id()?;
        let layer = LoopLayer {
            id,
            role: LayerRole::BaseLoop,
            label,
            status: LayerStatus::Active,
            gain_db: 0.0,
            pan: 0.0,
            frame_count,
            peak_linear: peak_linear.max(0.0),
            rms_linear: rms_linear.max(0.0),
            committed_at_ms: timestamp_ms,
            order_index: 0,
            revision: self.revision + 1,
            tags: BTreeSet::new(),
        };
        self.layers.insert(id, layer);
        self.layer_order.push(id);
        self.loop_frames = frame_count;
        self.state = LooperStackState::Playing;
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::CommitBase,
            layer_id: Some(id),
            previous_status: None,
            next_status: Some(LayerStatus::Active),
            previous_gain_db: None,
            next_gain_db: Some(0.0),
            snapshot_layers: None,
            snapshot_order: None,
            timestamp_ms,
        });
        self.bump_revision();
        Ok(id)
    }

    pub fn begin_overdub(&mut self) -> Result<(), LooperStackError> {
        match self.state {
            LooperStackState::Playing | LooperStackState::Stopped => {
                if self.active_count() >= self.config.max_layers {
                    return Err(LooperStackError::StackFull {
                        current: self.active_count(),
                        max: self.config.max_layers,
                    });
                }
                self.state = LooperStackState::Overdubbing;
                self.bump_revision();
                Ok(())
            }
            from => Err(LooperStackError::InvalidStateTransition {
                from,
                action: "开始叠录新层".to_string(),
            }),
        }
    }

    pub fn cancel_recording(&mut self) -> Result<(), LooperStackError> {
        match self.state {
            LooperStackState::RecordingBase => {
                self.state = LooperStackState::Empty;
                self.bump_revision();
                Ok(())
            }
            LooperStackState::Overdubbing => {
                self.state = LooperStackState::Playing;
                self.bump_revision();
                Ok(())
            }
            from => Err(LooperStackError::InvalidStateTransition {
                from,
                action: "取消当前录制".to_string(),
            }),
        }
    }

    pub fn commit_overdub_layer(
        &mut self,
        label: String,
        frame_count: u64,
        peak_linear: f64,
        rms_linear: f64,
        timestamp_ms: u64,
    ) -> Result<u64, LooperStackError> {
        if self.state != LooperStackState::Overdubbing {
            return Err(LooperStackError::InvalidStateTransition {
                from: self.state,
                action: "提交叠录层".to_string(),
            });
        }
        if frame_count != self.loop_frames {
            return Err(LooperStackError::BufferLengthMismatch {
                expected: self.loop_frames,
                actual: frame_count,
            });
        }
        if !peak_linear.is_finite() || !rms_linear.is_finite() {
            return Err(LooperStackError::NonFiniteSample);
        }
        let current = self.active_count();
        if current >= self.config.max_layers {
            return Err(LooperStackError::StackFull {
                current,
                max: self.config.max_layers,
            });
        }
        let id = self.allocate_layer_id()?;
        let order_index = self.layer_order.len();
        let layer = LoopLayer {
            id,
            role: LayerRole::Overdub,
            label,
            status: LayerStatus::Active,
            gain_db: 0.0,
            pan: 0.0,
            frame_count,
            peak_linear: peak_linear.max(0.0),
            rms_linear: rms_linear.max(0.0),
            committed_at_ms: timestamp_ms,
            order_index,
            revision: self.revision + 1,
            tags: BTreeSet::new(),
        };
        self.layers.insert(id, layer);
        self.layer_order.push(id);
        self.state = LooperStackState::Playing;
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::CommitOverdub,
            layer_id: Some(id),
            previous_status: None,
            next_status: Some(LayerStatus::Active),
            previous_gain_db: None,
            next_gain_db: Some(0.0),
            snapshot_layers: None,
            snapshot_order: None,
            timestamp_ms,
        });
        self.bump_revision();
        Ok(id)
    }

    pub fn stop(&mut self) -> Result<(), LooperStackError> {
        match self.state {
            LooperStackState::Playing | LooperStackState::Overdubbing => {
                self.state = LooperStackState::Stopped;
                self.bump_revision();
                Ok(())
            }
            LooperStackState::Stopped => Ok(()),
            from => Err(LooperStackError::InvalidStateTransition {
                from,
                action: "停止播放".to_string(),
            }),
        }
    }

    pub fn play(&mut self) -> Result<(), LooperStackError> {
        match self.state {
            LooperStackState::Stopped => {
                self.state = LooperStackState::Playing;
                self.bump_revision();
                Ok(())
            }
            LooperStackState::Playing => Ok(()),
            from => Err(LooperStackError::InvalidStateTransition {
                from,
                action: "恢复播放".to_string(),
            }),
        }
    }

    pub fn set_layer_muted(
        &mut self,
        layer_id: u64,
        muted: bool,
        timestamp_ms: u64,
    ) -> Result<(), LooperStackError> {
        let prev = self
            .layers
            .get(&layer_id)
            .ok_or(LooperStackError::LayerNotFound(layer_id))?
            .status;
        if prev == LayerStatus::Undone {
            return Err(LooperStackError::LayerNotFound(layer_id));
        }
        let next = if muted {
            LayerStatus::Muted
        } else {
            LayerStatus::Active
        };
        if prev == next {
            return Ok(());
        }
        if let Some(layer) = self.layers.get_mut(&layer_id) {
            layer.status = next;
            layer.revision = self.revision + 1;
        }
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::MuteToggle,
            layer_id: Some(layer_id),
            previous_status: Some(prev),
            next_status: Some(next),
            previous_gain_db: None,
            next_gain_db: None,
            snapshot_layers: None,
            snapshot_order: None,
            timestamp_ms,
        });
        self.bump_revision();
        Ok(())
    }

    pub fn set_layer_solo(
        &mut self,
        layer_id: u64,
        soloed: bool,
        timestamp_ms: u64,
    ) -> Result<(), LooperStackError> {
        let prev = self
            .layers
            .get(&layer_id)
            .ok_or(LooperStackError::LayerNotFound(layer_id))?
            .status;
        if prev == LayerStatus::Undone {
            return Err(LooperStackError::LayerNotFound(layer_id));
        }
        let next = if soloed {
            LayerStatus::Soloed
        } else {
            LayerStatus::Active
        };
        if prev == next {
            return Ok(());
        }
        if let Some(layer) = self.layers.get_mut(&layer_id) {
            layer.status = next;
            layer.revision = self.revision + 1;
        }
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::SoloToggle,
            layer_id: Some(layer_id),
            previous_status: Some(prev),
            next_status: Some(next),
            previous_gain_db: None,
            next_gain_db: None,
            snapshot_layers: None,
            snapshot_order: None,
            timestamp_ms,
        });
        self.bump_revision();
        Ok(())
    }

    pub fn set_layer_gain_db(
        &mut self,
        layer_id: u64,
        gain_db: f64,
        timestamp_ms: u64,
    ) -> Result<(), LooperStackError> {
        if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(LooperStackError::InvalidGainDb(gain_db));
        }
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(LooperStackError::LayerNotFound(layer_id))?;
        if layer.status == LayerStatus::Undone {
            return Err(LooperStackError::LayerNotFound(layer_id));
        }
        let prev = layer.gain_db;
        if (prev - gain_db).abs() < 1e-6 {
            return Ok(());
        }
        layer.gain_db = gain_db;
        layer.revision = self.revision + 1;
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::GainChange,
            layer_id: Some(layer_id),
            previous_status: None,
            next_status: None,
            previous_gain_db: Some(prev),
            next_gain_db: Some(gain_db),
            snapshot_layers: None,
            snapshot_order: None,
            timestamp_ms,
        });
        self.bump_revision();
        Ok(())
    }

    pub fn undo(&mut self) -> Result<UndoRecord, LooperStackError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(LooperStackError::NothingToUndo)?;
        match record.kind {
            UndoEntryKind::CommitOverdub | UndoEntryKind::CommitBase => {
                if let Some(id) = record.layer_id
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.status = LayerStatus::Undone;
                    layer.revision = self.revision + 1;
                }
                if record.kind == UndoEntryKind::CommitBase {
                    self.state = LooperStackState::Empty;
                    self.loop_frames = 0;
                }
            }
            UndoEntryKind::MuteToggle | UndoEntryKind::SoloToggle => {
                if let Some(id) = record.layer_id
                    && let Some(prev) = record.previous_status
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.status = prev;
                    layer.revision = self.revision + 1;
                }
            }
            UndoEntryKind::GainChange => {
                if let Some(id) = record.layer_id
                    && let Some(prev_gain) = record.previous_gain_db
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.gain_db = prev_gain;
                    layer.revision = self.revision + 1;
                }
            }
            UndoEntryKind::ClearStack => {
                if let Some(ref saved_layers) = record.snapshot_layers
                    && let Some(ref saved_order) = record.snapshot_order
                {
                    self.layers.clear();
                    for item in saved_layers {
                        self.layers.insert(item.id, item.clone());
                    }
                    self.layer_order = saved_order.clone();
                    if let Some(first_id) = self.layer_order.first()
                        && let Some(base) = self.layers.get(first_id)
                    {
                        self.loop_frames = base.frame_count;
                        self.state = LooperStackState::Stopped;
                    }
                }
            }
        }
        self.redo_stack.push(record.clone());
        self.bump_revision();
        Ok(record)
    }

    pub fn redo(&mut self) -> Result<UndoRecord, LooperStackError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(LooperStackError::NothingToRedo)?;
        match record.kind {
            UndoEntryKind::CommitOverdub | UndoEntryKind::CommitBase => {
                if let Some(id) = record.layer_id
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.status = record.next_status.unwrap_or(LayerStatus::Active);
                    layer.revision = self.revision + 1;
                    if record.kind == UndoEntryKind::CommitBase {
                        self.loop_frames = layer.frame_count;
                        self.state = LooperStackState::Playing;
                    }
                }
            }
            UndoEntryKind::MuteToggle | UndoEntryKind::SoloToggle => {
                if let Some(id) = record.layer_id
                    && let Some(next) = record.next_status
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.status = next;
                    layer.revision = self.revision + 1;
                }
            }
            UndoEntryKind::GainChange => {
                if let Some(id) = record.layer_id
                    && let Some(next_gain) = record.next_gain_db
                    && let Some(layer) = self.layers.get_mut(&id)
                {
                    layer.gain_db = next_gain;
                    layer.revision = self.revision + 1;
                }
            }
            UndoEntryKind::ClearStack => {
                self.layers.clear();
                self.layer_order.clear();
                self.loop_frames = 0;
                self.state = LooperStackState::Empty;
            }
        }
        self.undo_stack.push(record.clone());
        self.bump_revision();
        Ok(record)
    }

    pub fn clear_all(&mut self, timestamp_ms: u64) -> Result<(), LooperStackError> {
        if self.layers.is_empty() && self.state == LooperStackState::Empty {
            return Ok(());
        }
        let snapshot_layers: Vec<LoopLayer> = self
            .layer_order
            .iter()
            .filter_map(|id| self.layers.get(id).cloned())
            .collect();
        let snapshot_order = self.layer_order.clone();
        self.layers.clear();
        self.layer_order.clear();
        self.loop_frames = 0;
        self.state = LooperStackState::Empty;
        let step_id = self.allocate_step_id();
        self.push_undo_record(UndoRecord {
            step_id,
            kind: UndoEntryKind::ClearStack,
            layer_id: None,
            previous_status: None,
            next_status: None,
            previous_gain_db: None,
            next_gain_db: None,
            snapshot_layers: Some(snapshot_layers),
            snapshot_order: Some(snapshot_order),
            timestamp_ms,
        });
        self.bump_revision();
        Ok(())
    }

    pub fn remove_undone_layers(&mut self) -> usize {
        let mut removed = 0usize;
        let undone_ids: Vec<u64> = self
            .layers
            .iter()
            .filter(|(_, layer)| {
                layer.status == LayerStatus::Undone && layer.role != LayerRole::BaseLoop
            })
            .map(|(id, _)| *id)
            .collect();
        for id in undone_ids {
            if self.layers.remove(&id).is_some() {
                self.layer_order.retain(|item| *item != id);
                removed += 1;
            }
        }
        if removed > 0 {
            self.bump_revision();
        }
        removed
    }

    pub fn layer(&self, layer_id: u64) -> Option<&LoopLayer> {
        self.layers.get(&layer_id)
    }

    pub fn ordered_layers(&self) -> Vec<&LoopLayer> {
        self.layer_order
            .iter()
            .filter_map(|id| self.layers.get(id))
            .collect()
    }

    pub fn audible_layers(&self) -> Vec<&LoopLayer> {
        let has_solo = self.has_any_solo();
        self.layer_order
            .iter()
            .filter_map(|id| self.layers.get(id))
            .filter(|layer| layer.is_audible(has_solo))
            .collect()
    }

    pub fn boundary_envelope(&self) -> Result<BoundaryFadeEnvelope, LooperStackError> {
        let fade_frames = self.config.boundary_fade_frames(self.loop_frames)?;
        BoundaryFadeEnvelope::new(self.config.fade_curve, fade_frames, self.loop_frames)
    }

    pub fn mix_overdub_sample(
        &self,
        existing: f64,
        incoming: f64,
    ) -> Result<f64, LooperStackError> {
        if !existing.is_finite() || !incoming.is_finite() {
            return Err(LooperStackError::NonFiniteSample);
        }
        let mixed = existing * self.config.overdub_feedback + incoming;
        Ok(mixed.clamp(-1.0, 1.0))
    }

    pub fn snapshot(&self) -> LooperSnapshot {
        let has_solo = self.has_any_solo();
        let mut active_layer_count = 0usize;
        let mut audible_layer_count = 0usize;
        let mut undone_layer_count = 0usize;
        let mut muted_layer_count = 0usize;
        let mut soloed_layer_count = 0usize;
        for layer in self.layers.values() {
            match layer.status {
                LayerStatus::Undone => undone_layer_count += 1,
                LayerStatus::Muted => {
                    active_layer_count += 1;
                    muted_layer_count += 1;
                }
                LayerStatus::Soloed => {
                    active_layer_count += 1;
                    soloed_layer_count += 1;
                }
                LayerStatus::Active => active_layer_count += 1,
            }
            if layer.is_audible(has_solo) {
                audible_layer_count += 1;
            }
        }
        let loop_duration_ms = if self.loop_frames == 0 {
            0.0
        } else {
            (self.loop_frames as f64) * 1_000.0 / f64::from(self.config.sample_rate_hz)
        };
        let fade_frames = if self.loop_frames >= MIN_LOOP_FRAMES {
            self.config
                .boundary_fade_frames(self.loop_frames)
                .unwrap_or(0)
        } else {
            0
        };
        let estimated_memory_bytes = self
            .loop_frames
            .saturating_mul(self.layers.len() as u64)
            .saturating_mul(DEFAULT_CHANNELS)
            .saturating_mul(BYTES_PER_SAMPLE);
        LooperSnapshot {
            state: self.state,
            loop_frames: self.loop_frames,
            loop_duration_ms,
            active_layer_count,
            audible_layer_count,
            undone_layer_count,
            muted_layer_count,
            soloed_layer_count,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            fade_frames,
            estimated_memory_bytes,
            revision: self.revision,
        }
    }

    fn allocate_layer_id(&mut self) -> Result<u64, LooperStackError> {
        let id = self.next_layer_id;
        if self.layers.contains_key(&id) {
            return Err(LooperStackError::DuplicateLayerId(id));
        }
        self.next_layer_id = self.next_layer_id.saturating_add(1);
        Ok(id)
    }

    fn allocate_step_id(&mut self) -> u64 {
        let id = self.next_step_id;
        self.next_step_id = self.next_step_id.saturating_add(1);
        id
    }

    fn push_undo_record(&mut self, record: UndoRecord) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.config.max_undo_steps {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
    }

    fn has_any_solo(&self) -> bool {
        self.layers
            .values()
            .any(|layer| layer.status == LayerStatus::Soloed)
    }

    fn active_count(&self) -> usize {
        self.layers
            .values()
            .filter(|layer| layer.status != LayerStatus::Undone)
            .count()
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
