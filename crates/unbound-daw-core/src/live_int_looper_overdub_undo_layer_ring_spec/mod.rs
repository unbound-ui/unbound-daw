use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_DEFAULT_RING_FRAMES: u64 = 384_000 * 600;
const MIN_GAIN_MILLIDB: i32 = -96_000;
const MAX_GAIN_MILLIDB: i32 = 12_000;
const MAX_FEEDBACK_PCT_X10: u16 = 1_000;
const MAX_BPM_X100: u32 = 99_900;
const MAX_BEATS_PER_BAR: u8 = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooperError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempoBpm {
        bpm_x100: u32,
    },
    InvalidLoopLength {
        frames: u64,
    },
    LayerLimitReached {
        max_layers: usize,
    },
    LayerNotFound {
        layer_id: u64,
    },
    NoBaseLoop,
    NothingToUndo,
    NothingToRedo,
    InvalidStateTransition {
        from: &'static str,
        action: &'static str,
    },
    LengthMismatch {
        expected: u64,
        actual: u64,
    },
    RateRatioOutOfBounds {
        num: u32,
        den: u32,
    },
    BufferCapacityExceeded {
        requested: u64,
        limit: u64,
    },
    InvalidGainDb {
        millidb: i32,
    },
    InvalidFeedbackPct {
        pct_x10: u16,
    },
    SnapshotNotFound {
        snapshot_id: u64,
    },
    QuantizeGridInvalid,
    InvalidLayerConfig,
    ArithmeticOverflow,
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for LooperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出有效范围")
            }
            Self::InvalidTempoBpm { bpm_x100 } => {
                write!(f, "速度参数 {bpm_x100} 无效，必须大于零且不超过上限")
            }
            Self::InvalidLoopLength { frames } => {
                write!(f, "循环长度 {frames} 帧无效，必须大于零")
            }
            Self::LayerLimitReached { max_layers } => {
                write!(f, "叠录层数已达到上限 {max_layers}")
            }
            Self::LayerNotFound { layer_id } => {
                write!(f, "找不到编号为 {layer_id} 的叠录层")
            }
            Self::NoBaseLoop => write!(f, "尚未录制基础循环层，无法执行此操作"),
            Self::NothingToUndo => write!(f, "当前没有可撤销的操作"),
            Self::NothingToRedo => write!(f, "当前没有可重做的操作"),
            Self::InvalidStateTransition { from, action } => {
                write!(f, "当前状态「{from}」不允许执行操作「{action}」")
            }
            Self::LengthMismatch { expected, actual } => {
                write!(f, "叠录层帧长度不匹配，期望 {expected}，实际 {actual}")
            }
            Self::RateRatioOutOfBounds { num, den } => {
                write!(f, "倍速半速比例 {num}:{den} 超出允许范围")
            }
            Self::BufferCapacityExceeded { requested, limit } => {
                write!(f, "请求循环缓冲帧数 {requested} 超出容量上限 {limit}")
            }
            Self::InvalidGainDb { millidb } => {
                write!(f, "增益值 {millidb} millidB 超出允许范围")
            }
            Self::InvalidFeedbackPct { pct_x10 } => {
                write!(f, "反馈比例 {pct_x10} 超出 0 到 1000 允许范围")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "找不到编号为 {snapshot_id} 的层栈快照")
            }
            Self::QuantizeGridInvalid => write!(f, "量化网格配置无效"),
            Self::InvalidLayerConfig => write!(f, "叠录层栈配置无效"),
            Self::ArithmeticOverflow => write!(f, "循环长度或播放头同步计算发生溢出"),
            Self::InvariantViolation { detail } => {
                write!(f, "循环器层栈不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for LooperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeedMode {
    Quarter,
    Half,
    Normal,
    Double,
    Quadruple,
}

impl SpeedMode {
    pub fn ratio_num_den(self) -> (u32, u32) {
        match self {
            Self::Quarter => (1, 4),
            Self::Half => (1, 2),
            Self::Normal => (1, 1),
            Self::Double => (2, 1),
            Self::Quadruple => (4, 1),
        }
    }

    pub fn period_scale_num_den(self) -> (u32, u32) {
        let (num, den) = self.ratio_num_den();
        (den, num)
    }

    pub fn from_ratio(num: u32, den: u32) -> Result<Self, LooperError> {
        if num == 0 || den == 0 {
            return Err(LooperError::RateRatioOutOfBounds { num, den });
        }
        let g = gcd_u32(num, den);
        match (num / g, den / g) {
            (1, 4) => Ok(Self::Quarter),
            (1, 2) => Ok(Self::Half),
            (1, 1) => Ok(Self::Normal),
            (2, 1) => Ok(Self::Double),
            (4, 1) => Ok(Self::Quadruple),
            _ => Err(LooperError::RateRatioOutOfBounds { num, den }),
        }
    }

    pub fn step_half(self) -> Option<Self> {
        match self {
            Self::Quarter => None,
            Self::Half => Some(Self::Quarter),
            Self::Normal => Some(Self::Half),
            Self::Double => Some(Self::Normal),
            Self::Quadruple => Some(Self::Double),
        }
    }

    pub fn step_double(self) -> Option<Self> {
        match self {
            Self::Quarter => Some(Self::Half),
            Self::Half => Some(Self::Normal),
            Self::Normal => Some(Self::Double),
            Self::Double => Some(Self::Quadruple),
            Self::Quadruple => None,
        }
    }

    pub fn synced_cycle_frames(self, base_frames: u64) -> Result<u64, LooperError> {
        if base_frames == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let (scale_num, scale_den) = self.period_scale_num_den();
        let numerator = u128::from(base_frames)
            .checked_mul(u128::from(scale_num))
            .ok_or(LooperError::ArithmeticOverflow)?;
        let scaled = numerator / u128::from(scale_den);
        let result = u64::try_from(scaled).map_err(|_| LooperError::ArithmeticOverflow)?;
        Ok(result.max(1))
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分之一速",
            Self::Half => "半速",
            Self::Normal => "原速",
            Self::Double => "倍速",
            Self::Quadruple => "四倍速",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopLengthSync {
    pub base_frames: u64,
    pub base_speed: SpeedMode,
    pub current_speed: SpeedMode,
    pub effective_frames: u64,
    pub playhead_frame: u64,
    pub quantized_phase_ppm: u32,
}

impl LoopLengthSync {
    pub fn new(base_frames: u64, speed: SpeedMode) -> Result<Self, LooperError> {
        let effective_frames = speed.synced_cycle_frames(base_frames)?;
        Ok(Self {
            base_frames,
            base_speed: speed,
            current_speed: speed,
            effective_frames,
            playhead_frame: 0,
            quantized_phase_ppm: 0,
        })
    }

    pub fn apply_speed(
        &mut self,
        target: SpeedMode,
        max_ring_frames: u64,
    ) -> Result<(), LooperError> {
        let new_effective = target.synced_cycle_frames(self.base_frames)?;
        if new_effective > max_ring_frames {
            return Err(LooperError::BufferCapacityExceeded {
                requested: new_effective,
                limit: max_ring_frames,
            });
        }
        let new_playhead =
            scale_position(self.playhead_frame, self.effective_frames, new_effective)?;
        self.current_speed = target;
        self.effective_frames = new_effective;
        self.playhead_frame = new_playhead % new_effective;
        self.quantized_phase_ppm = compute_phase_ppm(self.playhead_frame, self.effective_frames)?;
        Ok(())
    }

    pub fn multiply_length(
        &mut self,
        factor: u32,
        max_ring_frames: u64,
    ) -> Result<(), LooperError> {
        if factor == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let new_base = self
            .base_frames
            .checked_mul(u64::from(factor))
            .ok_or(LooperError::ArithmeticOverflow)?;
        let new_effective = self.current_speed.synced_cycle_frames(new_base)?;
        if new_effective > max_ring_frames {
            return Err(LooperError::BufferCapacityExceeded {
                requested: new_effective,
                limit: max_ring_frames,
            });
        }
        self.base_frames = new_base;
        self.effective_frames = new_effective;
        self.playhead_frame %= new_effective;
        self.quantized_phase_ppm = compute_phase_ppm(self.playhead_frame, self.effective_frames)?;
        Ok(())
    }

    pub fn divide_length(&mut self, divisor: u32) -> Result<(), LooperError> {
        if divisor == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let new_base = self.base_frames / u64::from(divisor);
        if new_base == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let new_effective = self.current_speed.synced_cycle_frames(new_base)?;
        self.base_frames = new_base;
        self.effective_frames = new_effective;
        self.playhead_frame %= new_effective;
        self.quantized_phase_ppm = compute_phase_ppm(self.playhead_frame, self.effective_frames)?;
        Ok(())
    }

    pub fn advance(&mut self, delta_frames: u64) -> Result<u64, LooperError> {
        if self.effective_frames == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let total = u128::from(self.playhead_frame)
            .checked_add(u128::from(delta_frames))
            .ok_or(LooperError::ArithmeticOverflow)?;
        let cycle = u128::from(self.effective_frames);
        let wraps = u64::try_from(total / cycle).map_err(|_| LooperError::ArithmeticOverflow)?;
        self.playhead_frame =
            u64::try_from(total % cycle).map_err(|_| LooperError::ArithmeticOverflow)?;
        self.quantized_phase_ppm = compute_phase_ppm(self.playhead_frame, self.effective_frames)?;
        Ok(wraps)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerRole {
    Base,
    Overdub,
    Multiply,
    Replace,
    ReverseOverdub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayerState {
    Active,
    Muted,
    Undone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperLayer {
    pub id: u64,
    pub role: LayerRole,
    pub state: LayerState,
    pub start_frame: u64,
    pub length_frames: u64,
    pub recorded_speed: SpeedMode,
    pub gain_millidb: i32,
    pub feedback_pct_x10: u16,
    pub reversed: bool,
    pub checksum: u64,
    pub peak_dbfs_x10: i16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerStackConfig {
    pub max_layers: usize,
    pub max_undo_depth: usize,
    pub max_ring_frames: u64,
    pub sample_rate_hz: u32,
    pub auto_mute_on_undo: bool,
    pub allow_redo_branch_prune: bool,
}

impl Default for LayerStackConfig {
    fn default() -> Self {
        Self {
            max_layers: 32,
            max_undo_depth: 64,
            max_ring_frames: MAX_DEFAULT_RING_FRAMES,
            sample_rate_hz: 48_000,
            auto_mute_on_undo: true,
            allow_redo_branch_prune: true,
        }
    }
}

impl LayerStackConfig {
    pub fn validate(&self) -> Result<(), LooperError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LooperError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_layers == 0 || self.max_undo_depth == 0 {
            return Err(LooperError::InvalidLayerConfig);
        }
        if self.max_ring_frames == 0 {
            return Err(LooperError::BufferCapacityExceeded {
                requested: 1,
                limit: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
    Free,
    Beat,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeSpec {
    pub sample_rate_hz: u32,
    pub bpm_x100: u32,
    pub beats_per_bar: u8,
    pub grid: QuantizeGrid,
}

impl QuantizeSpec {
    pub fn new(
        sample_rate_hz: u32,
        bpm_x100: u32,
        beats_per_bar: u8,
        grid: QuantizeGrid,
    ) -> Result<Self, LooperError> {
        let spec = Self {
            sample_rate_hz,
            bpm_x100,
            beats_per_bar,
            grid,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LooperError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LooperError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.bpm_x100 == 0 || self.bpm_x100 > MAX_BPM_X100 {
            return Err(LooperError::InvalidTempoBpm {
                bpm_x100: self.bpm_x100,
            });
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(LooperError::QuantizeGridInvalid);
        }
        Ok(())
    }

    pub fn frames_per_beat(&self) -> Result<u64, LooperError> {
        self.validate()?;
        let numerator = u128::from(self.sample_rate_hz) * 6_000;
        let frames = numerator / u128::from(self.bpm_x100);
        let value = u64::try_from(frames).map_err(|_| LooperError::ArithmeticOverflow)?;
        Ok(value.max(1))
    }

    pub fn frames_per_bar(&self) -> Result<u64, LooperError> {
        let beat_frames = self.frames_per_beat()?;
        beat_frames
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(LooperError::ArithmeticOverflow)
    }

    pub fn quantize_frames(&self, raw_frames: u64) -> Result<u64, LooperError> {
        if raw_frames == 0 {
            return Err(LooperError::InvalidLoopLength { frames: 0 });
        }
        let unit = match self.grid {
            QuantizeGrid::Free => return Ok(raw_frames),
            QuantizeGrid::Beat => self.frames_per_beat()?,
            QuantizeGrid::Bar => self.frames_per_bar()?,
        };
        let half_unit = unit / 2;
        let rounded_units = raw_frames.saturating_add(half_unit) / unit;
        let units = rounded_units.max(1);
        units
            .checked_mul(unit)
            .ok_or(LooperError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Empty,
    RecordingBase,
    Playing,
    Overdubbing,
    Stopped,
    Cleared,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Empty => "空闲",
            Self::RecordingBase => "录制基础层",
            Self::Playing => "播放中",
            Self::Overdubbing => "叠录中",
            Self::Stopped => "已停止",
            Self::Cleared => "已清空",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoEntry {
    PushLayer {
        layer_id: u64,
    },
    ToggleMute {
        layer_id: u64,
        prev_state: LayerState,
        new_state: LayerState,
    },
    ChangeSpeed {
        prev_speed: SpeedMode,
        new_speed: SpeedMode,
        prev_playhead: u64,
        new_playhead: u64,
    },
    ResizeLength {
        prev_base_frames: u64,
        new_base_frames: u64,
        prev_playhead: u64,
        new_playhead: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub transport_state: TransportState,
    pub sync: Option<LoopLengthSync>,
    pub layers: BTreeMap<u64, LooperLayer>,
    pub order: Vec<u64>,
    pub active_set: BTreeSet<u64>,
    pub muted_set: BTreeSet<u64>,
    pub undo_stack: Vec<UndoEntry>,
    pub redo_stack: Vec<UndoEntry>,
    pub next_layer_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerStackSummary {
    pub transport_state: TransportState,
    pub total_layers: usize,
    pub active_layers: usize,
    pub muted_layers: usize,
    pub undone_layers: usize,
    pub undo_stack_len: usize,
    pub redo_stack_len: usize,
    pub effective_frames: u64,
    pub current_speed: SpeedMode,
    pub active_layer_ids: Vec<u64>,
    pub layer_ids_by_role: BTreeMap<LayerRole, Vec<u64>>,
}

pub struct LooperLayerRingSpec {
    config: LayerStackConfig,
    quantize: QuantizeSpec,
    transport_state: TransportState,
    sync: Option<LoopLengthSync>,
    layers: BTreeMap<u64, LooperLayer>,
    order: Vec<u64>,
    active_set: BTreeSet<u64>,
    muted_set: BTreeSet<u64>,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
    snapshots: BTreeMap<u64, LayerSnapshot>,
    next_layer_id: u64,
    next_snapshot_id: u64,
}

impl LooperLayerRingSpec {
    pub fn new(config: LayerStackConfig, quantize: QuantizeSpec) -> Result<Self, LooperError> {
        config.validate()?;
        quantize.validate()?;
        Ok(Self {
            config,
            quantize,
            transport_state: TransportState::Empty,
            sync: None,
            layers: BTreeMap::new(),
            order: Vec::new(),
            active_set: BTreeSet::new(),
            muted_set: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            snapshots: BTreeMap::new(),
            next_layer_id: 1,
            next_snapshot_id: 1,
        })
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn sync_state(&self) -> Option<LoopLengthSync> {
        self.sync
    }

    pub fn layer(&self, layer_id: u64) -> Option<&LooperLayer> {
        self.layers.get(&layer_id)
    }

    pub fn start_base_record(&mut self) -> Result<(), LooperError> {
        match self.transport_state {
            TransportState::Empty | TransportState::Cleared | TransportState::Stopped => {
                self.transport_state = TransportState::RecordingBase;
                Ok(())
            }
            other => Err(LooperError::InvalidStateTransition {
                from: other.label_zh(),
                action: "开始录制基础层",
            }),
        }
    }

    pub fn finish_base_record(
        &mut self,
        raw_frames: u64,
        peak_dbfs_x10: i16,
        label: String,
    ) -> Result<u64, LooperError> {
        if self.transport_state != TransportState::RecordingBase {
            return Err(LooperError::InvalidStateTransition {
                from: self.transport_state.label_zh(),
                action: "完成基础层录制",
            });
        }
        let quantized = self.quantize.quantize_frames(raw_frames)?;
        if quantized > self.config.max_ring_frames {
            return Err(LooperError::BufferCapacityExceeded {
                requested: quantized,
                limit: self.config.max_ring_frames,
            });
        }
        self.layers.clear();
        self.order.clear();
        self.active_set.clear();
        self.muted_set.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();

        let id = self.next_layer_id;
        self.next_layer_id = self
            .next_layer_id
            .checked_add(1)
            .ok_or(LooperError::ArithmeticOverflow)?;
        let checksum = compute_layer_checksum(id, LayerRole::Base, quantized, 0, 1_000, false);
        let layer = LooperLayer {
            id,
            role: LayerRole::Base,
            state: LayerState::Active,
            start_frame: 0,
            length_frames: quantized,
            recorded_speed: SpeedMode::Normal,
            gain_millidb: 0,
            feedback_pct_x10: 1_000,
            reversed: false,
            checksum,
            peak_dbfs_x10,
            label,
        };
        self.layers.insert(id, layer);
        self.order.push(id);
        self.active_set.insert(id);
        self.sync = Some(LoopLengthSync::new(quantized, SpeedMode::Normal)?);
        self.transport_state = TransportState::Playing;
        self.push_undo(UndoEntry::PushLayer { layer_id: id });
        Ok(id)
    }

    pub fn start_overdub(&mut self) -> Result<(), LooperError> {
        if self.sync.is_none() {
            return Err(LooperError::NoBaseLoop);
        }
        match self.transport_state {
            TransportState::Playing => {
                self.transport_state = TransportState::Overdubbing;
                Ok(())
            }
            other => Err(LooperError::InvalidStateTransition {
                from: other.label_zh(),
                action: "开始叠录",
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn commit_overdub(
        &mut self,
        role: LayerRole,
        length_frames: u64,
        gain_millidb: i32,
        feedback_pct_x10: u16,
        reversed: bool,
        peak_dbfs_x10: i16,
        label: String,
    ) -> Result<u64, LooperError> {
        let sync = self.sync.ok_or(LooperError::NoBaseLoop)?;
        if self.transport_state != TransportState::Overdubbing {
            return Err(LooperError::InvalidStateTransition {
                from: self.transport_state.label_zh(),
                action: "提交叠录层",
            });
        }
        if self.layers.len() >= self.config.max_layers {
            return Err(LooperError::LayerLimitReached {
                max_layers: self.config.max_layers,
            });
        }
        if !(MIN_GAIN_MILLIDB..=MAX_GAIN_MILLIDB).contains(&gain_millidb) {
            return Err(LooperError::InvalidGainDb {
                millidb: gain_millidb,
            });
        }
        if feedback_pct_x10 > MAX_FEEDBACK_PCT_X10 {
            return Err(LooperError::InvalidFeedbackPct {
                pct_x10: feedback_pct_x10,
            });
        }
        if length_frames != sync.effective_frames {
            return Err(LooperError::LengthMismatch {
                expected: sync.effective_frames,
                actual: length_frames,
            });
        }
        if self.config.allow_redo_branch_prune {
            self.redo_stack.clear();
        }
        let id = self.next_layer_id;
        self.next_layer_id = self
            .next_layer_id
            .checked_add(1)
            .ok_or(LooperError::ArithmeticOverflow)?;
        let checksum = compute_layer_checksum(
            id,
            role,
            length_frames,
            gain_millidb,
            feedback_pct_x10,
            reversed,
        );
        let layer = LooperLayer {
            id,
            role,
            state: LayerState::Active,
            start_frame: sync.playhead_frame,
            length_frames,
            recorded_speed: sync.current_speed,
            gain_millidb,
            feedback_pct_x10,
            reversed,
            checksum,
            peak_dbfs_x10,
            label,
        };
        self.layers.insert(id, layer);
        self.order.push(id);
        self.active_set.insert(id);
        self.transport_state = TransportState::Playing;
        self.push_undo(UndoEntry::PushLayer { layer_id: id });
        Ok(id)
    }

    pub fn undo(&mut self) -> Result<UndoEntry, LooperError> {
        let entry = self.undo_stack.pop().ok_or(LooperError::NothingToUndo)?;
        match entry.clone() {
            UndoEntry::PushLayer { layer_id } => {
                let layer = self
                    .layers
                    .get_mut(&layer_id)
                    .ok_or(LooperError::LayerNotFound { layer_id })?;
                layer.state = LayerState::Undone;
                self.active_set.remove(&layer_id);
                self.muted_set.remove(&layer_id);
            }
            UndoEntry::ToggleMute {
                layer_id,
                prev_state,
                ..
            } => {
                let layer = self
                    .layers
                    .get_mut(&layer_id)
                    .ok_or(LooperError::LayerNotFound { layer_id })?;
                layer.state = prev_state;
                self.sync_layer_sets(layer_id, prev_state);
            }
            UndoEntry::ChangeSpeed {
                prev_speed,
                prev_playhead,
                ..
            } => {
                let sync = self.sync.as_mut().ok_or(LooperError::NoBaseLoop)?;
                sync.apply_speed(prev_speed, self.config.max_ring_frames)?;
                sync.playhead_frame = prev_playhead % sync.effective_frames;
                sync.quantized_phase_ppm =
                    compute_phase_ppm(sync.playhead_frame, sync.effective_frames)?;
            }
            UndoEntry::ResizeLength {
                prev_base_frames,
                prev_playhead,
                ..
            } => {
                let sync = self.sync.as_mut().ok_or(LooperError::NoBaseLoop)?;
                let eff = sync.current_speed.synced_cycle_frames(prev_base_frames)?;
                sync.base_frames = prev_base_frames;
                sync.effective_frames = eff;
                sync.playhead_frame = prev_playhead % eff;
                sync.quantized_phase_ppm =
                    compute_phase_ppm(sync.playhead_frame, sync.effective_frames)?;
            }
        }
        self.redo_stack.push(entry.clone());
        Ok(entry)
    }

    pub fn redo(&mut self) -> Result<UndoEntry, LooperError> {
        let entry = self.redo_stack.pop().ok_or(LooperError::NothingToRedo)?;
        match entry.clone() {
            UndoEntry::PushLayer { layer_id } => {
                let layer = self
                    .layers
                    .get_mut(&layer_id)
                    .ok_or(LooperError::LayerNotFound { layer_id })?;
                layer.state = LayerState::Active;
                self.active_set.insert(layer_id);
                self.muted_set.remove(&layer_id);
            }
            UndoEntry::ToggleMute {
                layer_id,
                new_state,
                ..
            } => {
                let layer = self
                    .layers
                    .get_mut(&layer_id)
                    .ok_or(LooperError::LayerNotFound { layer_id })?;
                layer.state = new_state;
                self.sync_layer_sets(layer_id, new_state);
            }
            UndoEntry::ChangeSpeed {
                new_speed,
                new_playhead,
                ..
            } => {
                let sync = self.sync.as_mut().ok_or(LooperError::NoBaseLoop)?;
                sync.apply_speed(new_speed, self.config.max_ring_frames)?;
                sync.playhead_frame = new_playhead % sync.effective_frames;
                sync.quantized_phase_ppm =
                    compute_phase_ppm(sync.playhead_frame, sync.effective_frames)?;
            }
            UndoEntry::ResizeLength {
                new_base_frames,
                new_playhead,
                ..
            } => {
                let sync = self.sync.as_mut().ok_or(LooperError::NoBaseLoop)?;
                let eff = sync.current_speed.synced_cycle_frames(new_base_frames)?;
                if eff > self.config.max_ring_frames {
                    return Err(LooperError::BufferCapacityExceeded {
                        requested: eff,
                        limit: self.config.max_ring_frames,
                    });
                }
                sync.base_frames = new_base_frames;
                sync.effective_frames = eff;
                sync.playhead_frame = new_playhead % eff;
                sync.quantized_phase_ppm =
                    compute_phase_ppm(sync.playhead_frame, sync.effective_frames)?;
            }
        }
        self.push_undo(entry.clone());
        Ok(entry)
    }

    pub fn toggle_layer_mute(&mut self, layer_id: u64) -> Result<LayerState, LooperError> {
        let layer = self
            .layers
            .get_mut(&layer_id)
            .ok_or(LooperError::LayerNotFound { layer_id })?;
        let prev_state = layer.state;
        let new_state = match prev_state {
            LayerState::Active => LayerState::Muted,
            LayerState::Muted => LayerState::Active,
            LayerState::Undone => {
                return Err(LooperError::InvalidStateTransition {
                    from: "已撤销",
                    action: "切换静音",
                });
            }
        };
        layer.state = new_state;
        self.sync_layer_sets(layer_id, new_state);
        if self.config.allow_redo_branch_prune {
            self.redo_stack.clear();
        }
        self.push_undo(UndoEntry::ToggleMute {
            layer_id,
            prev_state,
            new_state,
        });
        Ok(new_state)
    }

    pub fn set_speed(&mut self, target: SpeedMode) -> Result<LoopLengthSync, LooperError> {
        let prev = self.sync.ok_or(LooperError::NoBaseLoop)?;
        if prev.current_speed == target {
            return Ok(prev);
        }
        let mut updated = prev;
        updated.apply_speed(target, self.config.max_ring_frames)?;
        self.sync = Some(updated);
        if self.config.allow_redo_branch_prune {
            self.redo_stack.clear();
        }
        self.push_undo(UndoEntry::ChangeSpeed {
            prev_speed: prev.current_speed,
            new_speed: target,
            prev_playhead: prev.playhead_frame,
            new_playhead: updated.playhead_frame,
        });
        Ok(updated)
    }

    pub fn halve_speed(&mut self) -> Result<LoopLengthSync, LooperError> {
        let current = self.sync.ok_or(LooperError::NoBaseLoop)?.current_speed;
        let target = current
            .step_half()
            .ok_or(LooperError::RateRatioOutOfBounds { num: 1, den: 8 })?;
        self.set_speed(target)
    }

    pub fn double_speed(&mut self) -> Result<LoopLengthSync, LooperError> {
        let current = self.sync.ok_or(LooperError::NoBaseLoop)?.current_speed;
        let target = current
            .step_double()
            .ok_or(LooperError::RateRatioOutOfBounds { num: 8, den: 1 })?;
        self.set_speed(target)
    }

    pub fn multiply_loop_length(&mut self, factor: u32) -> Result<LoopLengthSync, LooperError> {
        let prev = self.sync.ok_or(LooperError::NoBaseLoop)?;
        let mut updated = prev;
        updated.multiply_length(factor, self.config.max_ring_frames)?;
        self.sync = Some(updated);
        if self.config.allow_redo_branch_prune {
            self.redo_stack.clear();
        }
        self.push_undo(UndoEntry::ResizeLength {
            prev_base_frames: prev.base_frames,
            new_base_frames: updated.base_frames,
            prev_playhead: prev.playhead_frame,
            new_playhead: updated.playhead_frame,
        });
        Ok(updated)
    }

    pub fn divide_loop_length(&mut self, divisor: u32) -> Result<LoopLengthSync, LooperError> {
        let prev = self.sync.ok_or(LooperError::NoBaseLoop)?;
        let mut updated = prev;
        updated.divide_length(divisor)?;
        self.sync = Some(updated);
        if self.config.allow_redo_branch_prune {
            self.redo_stack.clear();
        }
        self.push_undo(UndoEntry::ResizeLength {
            prev_base_frames: prev.base_frames,
            new_base_frames: updated.base_frames,
            prev_playhead: prev.playhead_frame,
            new_playhead: updated.playhead_frame,
        });
        Ok(updated)
    }

    pub fn advance_playhead(&mut self, delta_frames: u64) -> Result<u64, LooperError> {
        match self.transport_state {
            TransportState::Playing | TransportState::Overdubbing => {
                let sync = self.sync.as_mut().ok_or(LooperError::NoBaseLoop)?;
                sync.advance(delta_frames)
            }
            other => Err(LooperError::InvalidStateTransition {
                from: other.label_zh(),
                action: "推进播放头",
            }),
        }
    }

    pub fn stop(&mut self) -> Result<(), LooperError> {
        match self.transport_state {
            TransportState::Playing | TransportState::Overdubbing => {
                self.transport_state = TransportState::Stopped;
                Ok(())
            }
            other => Err(LooperError::InvalidStateTransition {
                from: other.label_zh(),
                action: "停止播放",
            }),
        }
    }

    pub fn play(&mut self) -> Result<(), LooperError> {
        if self.sync.is_none() {
            return Err(LooperError::NoBaseLoop);
        }
        match self.transport_state {
            TransportState::Stopped | TransportState::Overdubbing => {
                self.transport_state = TransportState::Playing;
                Ok(())
            }
            other => Err(LooperError::InvalidStateTransition {
                from: other.label_zh(),
                action: "恢复播放",
            }),
        }
    }

    pub fn clear(&mut self) {
        self.layers.clear();
        self.order.clear();
        self.active_set.clear();
        self.muted_set.clear();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.sync = None;
        self.transport_state = TransportState::Cleared;
    }

    pub fn save_snapshot(&mut self, label: String) -> u64 {
        let id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let snapshot = LayerSnapshot {
            snapshot_id: id,
            label,
            transport_state: self.transport_state,
            sync: self.sync,
            layers: self.layers.clone(),
            order: self.order.clone(),
            active_set: self.active_set.clone(),
            muted_set: self.muted_set.clone(),
            undo_stack: self.undo_stack.clone(),
            redo_stack: self.redo_stack.clone(),
            next_layer_id: self.next_layer_id,
        };
        self.snapshots.insert(id, snapshot);
        id
    }

    pub fn restore_snapshot(&mut self, snapshot_id: u64) -> Result<(), LooperError> {
        let snapshot = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(LooperError::SnapshotNotFound { snapshot_id })?;
        self.transport_state = snapshot.transport_state;
        self.sync = snapshot.sync;
        self.layers = snapshot.layers;
        self.order = snapshot.order;
        self.active_set = snapshot.active_set;
        self.muted_set = snapshot.muted_set;
        self.undo_stack = snapshot.undo_stack;
        self.redo_stack = snapshot.redo_stack;
        self.next_layer_id = snapshot.next_layer_id;
        Ok(())
    }

    pub fn compute_layer_mix_weights(&self) -> BTreeMap<u64, f64> {
        let mut weights = BTreeMap::new();
        for (&id, layer) in &self.layers {
            if layer.state == LayerState::Active {
                let db = f64::from(layer.gain_millidb) / 1_000.0;
                let linear = 10.0_f64.powf(db / 20.0);
                weights.insert(id, linear);
            }
        }
        weights
    }

    pub fn summary(&self) -> LayerStackSummary {
        let mut active_layers = 0usize;
        let mut muted_layers = 0usize;
        let mut undone_layers = 0usize;
        let mut active_layer_ids = Vec::new();
        let mut layer_ids_by_role: BTreeMap<LayerRole, Vec<u64>> = BTreeMap::new();

        for &id in &self.order {
            if let Some(layer) = self.layers.get(&id) {
                layer_ids_by_role.entry(layer.role).or_default().push(id);
                match layer.state {
                    LayerState::Active => {
                        active_layers += 1;
                        active_layer_ids.push(id);
                    }
                    LayerState::Muted => muted_layers += 1,
                    LayerState::Undone => undone_layers += 1,
                }
            }
        }

        let (effective_frames, current_speed) = match self.sync {
            Some(s) => (s.effective_frames, s.current_speed),
            None => (0, SpeedMode::Normal),
        };

        LayerStackSummary {
            transport_state: self.transport_state,
            total_layers: self.layers.len(),
            active_layers,
            muted_layers,
            undone_layers,
            undo_stack_len: self.undo_stack.len(),
            redo_stack_len: self.redo_stack.len(),
            effective_frames,
            current_speed,
            active_layer_ids,
            layer_ids_by_role,
        }
    }

    pub fn audit_invariants(&self) -> Result<(), LooperError> {
        if self.order.len() != self.layers.len() {
            return Err(LooperError::InvariantViolation {
                detail: String::from("层顺序索引数量与层映射表不一致"),
            });
        }
        let mut seen = BTreeSet::new();
        for &id in &self.order {
            if !seen.insert(id) {
                return Err(LooperError::InvariantViolation {
                    detail: format!("层顺序索引存在重复编号 {id}"),
                });
            }
            let layer = self
                .layers
                .get(&id)
                .ok_or_else(|| LooperError::InvariantViolation {
                    detail: format!("层顺序索引引用了不存在的编号 {id}"),
                })?;
            match layer.state {
                LayerState::Active => {
                    if !self.active_set.contains(&id) || self.muted_set.contains(&id) {
                        return Err(LooperError::InvariantViolation {
                            detail: format!("激活层 {id} 的集合状态不一致"),
                        });
                    }
                }
                LayerState::Muted => {
                    if !self.muted_set.contains(&id) || self.active_set.contains(&id) {
                        return Err(LooperError::InvariantViolation {
                            detail: format!("静音层 {id} 的集合状态不一致"),
                        });
                    }
                }
                LayerState::Undone => {
                    if self.active_set.contains(&id) || self.muted_set.contains(&id) {
                        return Err(LooperError::InvariantViolation {
                            detail: format!("已撤销层 {id} 不应出现在激活或静音集合"),
                        });
                    }
                }
            }
        }
        if self.undo_stack.len() > self.config.max_undo_depth {
            return Err(LooperError::InvariantViolation {
                detail: String::from("撤销栈深度超出配置上限"),
            });
        }
        if let Some(sync) = self.sync {
            if sync.effective_frames == 0 || sync.playhead_frame >= sync.effective_frames {
                return Err(LooperError::InvariantViolation {
                    detail: String::from("播放头位置超出有效循环长度"),
                });
            }
        }
        Ok(())
    }

    fn push_undo(&mut self, entry: UndoEntry) {
        if self.undo_stack.len() >= self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
    }

    fn sync_layer_sets(&mut self, layer_id: u64, state: LayerState) {
        match state {
            LayerState::Active => {
                self.active_set.insert(layer_id);
                self.muted_set.remove(&layer_id);
            }
            LayerState::Muted => {
                self.active_set.remove(&layer_id);
                self.muted_set.insert(layer_id);
            }
            LayerState::Undone => {
                self.active_set.remove(&layer_id);
                self.muted_set.remove(&layer_id);
            }
        }
    }
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn scale_position(pos: u64, old_len: u64, new_len: u64) -> Result<u64, LooperError> {
    if old_len == 0 || new_len == 0 {
        return Err(LooperError::InvalidLoopLength { frames: 0 });
    }
    let numerator = u128::from(pos)
        .checked_mul(u128::from(new_len))
        .ok_or(LooperError::ArithmeticOverflow)?;
    let scaled = numerator / u128::from(old_len);
    u64::try_from(scaled).map_err(|_| LooperError::ArithmeticOverflow)
}

fn compute_phase_ppm(playhead: u64, effective_frames: u64) -> Result<u32, LooperError> {
    if effective_frames == 0 {
        return Err(LooperError::InvalidLoopLength { frames: 0 });
    }
    let numerator = u128::from(playhead)
        .checked_mul(1_000_000)
        .ok_or(LooperError::ArithmeticOverflow)?;
    let ppm = numerator / u128::from(effective_frames);
    u32::try_from(ppm).map_err(|_| LooperError::ArithmeticOverflow)
}

fn compute_layer_checksum(
    id: u64,
    role: LayerRole,
    length_frames: u64,
    gain_millidb: i32,
    feedback_pct_x10: u16,
    reversed: bool,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let role_byte = match role {
        LayerRole::Base => 1u8,
        LayerRole::Overdub => 2u8,
        LayerRole::Multiply => 3u8,
        LayerRole::Replace => 4u8,
        LayerRole::ReverseOverdub => 5u8,
    };
    let rev_byte = u8::from(reversed);
    for b in id.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= u64::from(role_byte);
    hash = hash.wrapping_mul(FNV_PRIME);
    for b in length_frames.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for b in gain_millidb.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for b in feedback_pct_x10.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= u64::from(rev_byte);
    hash = hash.wrapping_mul(FNV_PRIME);
    hash
}

#[cfg(test)]
mod tests;
