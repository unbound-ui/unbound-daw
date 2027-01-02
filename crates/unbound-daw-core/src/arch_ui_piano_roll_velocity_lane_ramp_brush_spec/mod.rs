use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_PITCH: u8 = 127;
const MAX_CHANNEL: u8 = 15;
const MAX_JITTER_AMOUNT: u8 = 64;
const MAX_SNAP_STEP: u8 = 32;
const PERMILLE_SCALE: u16 = 1000;
const MID_VELOCITY: i32 = 64;
const DEFAULT_HISTORY_LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VelocityColorToken {
    pub argb: u32,
}

impl VelocityColorToken {
    pub fn from_argb(argb: u32) -> Self {
        Self { argb }
    }

    pub fn alpha(self) -> u8 {
        ((self.argb >> 24) & 0xFF) as u8
    }

    pub fn red(self) -> u8 {
        ((self.argb >> 16) & 0xFF) as u8
    }

    pub fn green(self) -> u8 {
        ((self.argb >> 8) & 0xFF) as u8
    }

    pub fn blue(self) -> u8 {
        (self.argb & 0xFF) as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampCurveKind {
    Linear,
    EaseInQuad,
    EaseOutQuad,
    EaseInOutCubic,
    Exponential { tension_permille: i32 },
    Logarithmic { tension_permille: i32 },
    SCurve { steepness_permille: u16 },
    Stepped { steps: u16 },
}

impl RampCurveKind {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        match *self {
            Self::Linear | Self::EaseInQuad | Self::EaseOutQuad | Self::EaseInOutCubic => Ok(()),
            Self::Exponential { tension_permille } | Self::Logarithmic { tension_permille } => {
                if (-1000..=1000).contains(&tension_permille) {
                    Ok(())
                } else {
                    Err(VelocityLaneError::InvalidCurveParam {
                        detail: "曲线张力千分比必须在 -1000 至 1000 之间",
                    })
                }
            }
            Self::SCurve { steepness_permille } => {
                if (100..=1000).contains(&steepness_permille) {
                    Ok(())
                } else {
                    Err(VelocityLaneError::InvalidCurveParam {
                        detail: "S 型曲线陡度千分比必须在 100 至 1000 之间",
                    })
                }
            }
            Self::Stepped { steps } => {
                if steps >= 2 && steps <= 128 {
                    Ok(())
                } else {
                    Err(VelocityLaneError::InvalidCurveParam {
                        detail: "阶梯曲线步数必须在 2 至 128 之间",
                    })
                }
            }
        }
    }

    pub fn evaluate(&self, raw_t: f64) -> f64 {
        let t = raw_t.clamp(0.0, 1.0);
        match *self {
            Self::Linear => t,
            Self::EaseInQuad => t * t,
            Self::EaseOutQuad => {
                let inv = 1.0 - t;
                1.0 - inv * inv
            }
            Self::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    let p = -2.0 * t + 2.0;
                    1.0 - (p * p * p) / 2.0
                }
            }
            Self::Exponential { tension_permille } => {
                let k = (tension_permille as f64) / 1000.0;
                if k.abs() < 1e-6 {
                    t
                } else {
                    let s = k * 4.0;
                    let num = (s * t).exp() - 1.0;
                    let den = s.exp() - 1.0;
                    if den.abs() < 1e-12 {
                        t
                    } else {
                        (num / den).clamp(0.0, 1.0)
                    }
                }
            }
            Self::Logarithmic { tension_permille } => {
                let k = (tension_permille as f64) / 1000.0;
                if k.abs() < 1e-6 {
                    t
                } else {
                    let scale = 1.0 + k.abs() * 9.0;
                    let val = (1.0 + t * (scale - 1.0)).ln() / scale.ln();
                    if k >= 0.0 {
                        val.clamp(0.0, 1.0)
                    } else {
                        (1.0 - (1.0 - t).mul_add(scale - 1.0, 1.0).ln() / scale.ln())
                            .clamp(0.0, 1.0)
                    }
                }
            }
            Self::SCurve { steepness_permille } => {
                let k = ((steepness_permille as f64) / 100.0).max(1.0);
                let low = 1.0 / (1.0 + (k * 0.5).exp());
                let high = 1.0 / (1.0 + (-k * 0.5).exp());
                let raw = 1.0 / (1.0 + (-k * (t - 0.5)).exp());
                let span = high - low;
                if span.abs() < 1e-12 {
                    t
                } else {
                    ((raw - low) / span).clamp(0.0, 1.0)
                }
            }
            Self::Stepped { steps } => {
                let count = steps.max(2) as f64;
                if t >= 1.0 {
                    1.0
                } else {
                    let idx = (t * count).floor();
                    (idx / (count - 1.0)).clamp(0.0, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Replace,
    Scale,
    Offset,
    MinCap,
    MaxCap,
    Mix { weight_permille: u16 },
}

impl BlendMode {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        if let Self::Mix { weight_permille } = *self
            && weight_permille > PERMILLE_SCALE
        {
            return Err(VelocityLaneError::InvalidBlendWeight { weight_permille });
        }
        Ok(())
    }

    pub fn apply(&self, existing: u8, ramp_target: u8) -> i32 {
        let base = existing as i32;
        let target = ramp_target as i32;
        match *self {
            Self::Replace => target,
            Self::Scale => {
                let scaled = (base as f64) * ((target as f64) / (MAX_VELOCITY as f64));
                scaled.round() as i32
            }
            Self::Offset => base + (target - MID_VELOCITY),
            Self::MinCap => base.min(target),
            Self::MaxCap => base.max(target),
            Self::Mix { weight_permille } => {
                let w = (weight_permille as f64) / (PERMILLE_SCALE as f64);
                let mixed = (base as f64) * (1.0 - w) + (target as f64) * w;
                mixed.round() as i32
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionScope {
    AllInTimeRange,
    SelectedOnly,
    PitchRange { min_pitch: u8, max_pitch: u8 },
    ChannelFilter(u8),
    PitchSet(BTreeSet<u8>),
}

impl SelectionScope {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        match self {
            Self::AllInTimeRange | Self::SelectedOnly => Ok(()),
            Self::PitchRange {
                min_pitch,
                max_pitch,
            } => {
                if *min_pitch > MAX_PITCH {
                    return Err(VelocityLaneError::InvalidPitch { pitch: *min_pitch });
                }
                if *max_pitch > MAX_PITCH {
                    return Err(VelocityLaneError::InvalidPitch { pitch: *max_pitch });
                }
                if *min_pitch > *max_pitch {
                    return Err(VelocityLaneError::InvalidRange {
                        field: "音高过滤范围",
                        min: *min_pitch,
                        max: *max_pitch,
                    });
                }
                Ok(())
            }
            Self::ChannelFilter(channel) => {
                if *channel > MAX_CHANNEL {
                    Err(VelocityLaneError::InvalidChannel { channel: *channel })
                } else {
                    Ok(())
                }
            }
            Self::PitchSet(pitches) => {
                for &pitch in pitches {
                    if pitch > MAX_PITCH {
                        return Err(VelocityLaneError::InvalidPitch { pitch });
                    }
                }
                Ok(())
            }
        }
    }

    pub fn matches(&self, note: &VelocityNoteSnapshot) -> bool {
        match self {
            Self::AllInTimeRange => true,
            Self::SelectedOnly => note.selected,
            Self::PitchRange {
                min_pitch,
                max_pitch,
            } => note.pitch >= *min_pitch && note.pitch <= *max_pitch,
            Self::ChannelFilter(channel) => note.channel == *channel,
            Self::PitchSet(pitches) => pitches.contains(&note.pitch),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JitterDistribution {
    Uniform,
    Triangular,
    GaussianApprox,
    BipolarAccent {
        accent_prob_permille: u16,
        accent_boost: u8,
    },
}

impl JitterDistribution {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        if let Self::BipolarAccent {
            accent_prob_permille,
            accent_boost,
        } = *self
        {
            if accent_prob_permille > PERMILLE_SCALE {
                return Err(VelocityLaneError::InvalidJitterProb {
                    prob_permille: accent_prob_permille,
                });
            }
            if accent_boost > MAX_JITTER_AMOUNT {
                return Err(VelocityLaneError::InvalidJitterAmount {
                    amount: accent_boost,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterConfig {
    pub enabled: bool,
    pub amount: u8,
    pub distribution: JitterDistribution,
    pub seed: u64,
    pub preserve_min_floor: u8,
    pub preserve_max_ceil: u8,
    pub chord_lock_same_tick: bool,
    pub accent_step_every_n: Option<u32>,
}

impl Default for JitterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            amount: 0,
            distribution: JitterDistribution::Uniform,
            seed: 0x9E37_79B9_7F4A_7C15,
            preserve_min_floor: MIN_VELOCITY,
            preserve_max_ceil: MAX_VELOCITY,
            chord_lock_same_tick: false,
            accent_step_every_n: None,
        }
    }
}

impl JitterConfig {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        if self.amount > MAX_JITTER_AMOUNT {
            return Err(VelocityLaneError::InvalidJitterAmount {
                amount: self.amount,
            });
        }
        self.distribution.validate()?;
        validate_velocity_bounds(
            "抖动保护范围",
            self.preserve_min_floor,
            self.preserve_max_ceil,
        )
    }

    pub fn envelope_half_width(&self) -> u8 {
        if !self.enabled {
            return 0;
        }
        match self.distribution {
            JitterDistribution::Uniform
            | JitterDistribution::Triangular
            | JitterDistribution::GaussianApprox => self.amount,
            JitterDistribution::BipolarAccent { accent_boost, .. } => self
                .amount
                .saturating_add(accent_boost)
                .min(MAX_JITTER_AMOUNT),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RampBrushStroke {
    pub stroke_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub curve: RampCurveKind,
    pub blend_mode: BlendMode,
    pub scope: SelectionScope,
    pub snap_step: u8,
    pub clamp_min: u8,
    pub clamp_max: u8,
    pub jitter: JitterConfig,
}

impl RampBrushStroke {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        if self.start_tick == self.end_tick {
            return Err(VelocityLaneError::ZeroTickSpan);
        }
        validate_velocity_field("起始力度", self.start_velocity)?;
        validate_velocity_field("结束力度", self.end_velocity)?;
        validate_velocity_bounds("画笔钳位范围", self.clamp_min, self.clamp_max)?;
        if self.snap_step == 0 || self.snap_step > MAX_SNAP_STEP {
            return Err(VelocityLaneError::InvalidSnapStep {
                step: self.snap_step,
            });
        }
        self.curve.validate()?;
        self.blend_mode.validate()?;
        self.scope.validate()?;
        self.jitter.validate()
    }

    pub fn normalized_endpoints(&self) -> (u64, u64, u8, u8) {
        if self.start_tick <= self.end_tick {
            (
                self.start_tick,
                self.end_tick,
                self.start_velocity,
                self.end_velocity,
            )
        } else {
            (
                self.end_tick,
                self.start_tick,
                self.end_velocity,
                self.start_velocity,
            )
        }
    }

    pub fn target_velocity_at_tick(&self, tick: u64) -> u8 {
        let (min_tick, max_tick, v0, v1) = self.normalized_endpoints();
        let span = max_tick.saturating_sub(min_tick);
        if span == 0 {
            return v0.clamp(self.clamp_min, self.clamp_max);
        }
        let clamped_tick = tick.clamp(min_tick, max_tick);
        let t = ((clamped_tick - min_tick) as f64) / (span as f64);
        let eased = self.curve.evaluate(t);
        let interp = (v0 as f64) + ((v1 as f64) - (v0 as f64)) * eased;
        let rounded = interp.round() as i32;
        rounded.clamp(MIN_VELOCITY as i32, MAX_VELOCITY as i32) as u8
    }

    pub fn with_seed(&self, seed: u64) -> Self {
        let mut copy = self.clone();
        copy.jitter.seed = seed;
        copy
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityNoteSnapshot {
    pub id: NoteId,
    pub tick: u64,
    pub pitch: u8,
    pub channel: u8,
    pub velocity: u8,
    pub selected: bool,
    pub locked: bool,
}

impl VelocityNoteSnapshot {
    pub fn validate(&self) -> Result<(), VelocityLaneError> {
        if self.pitch > MAX_PITCH {
            return Err(VelocityLaneError::InvalidPitch { pitch: self.pitch });
        }
        if self.channel > MAX_CHANNEL {
            return Err(VelocityLaneError::InvalidChannel {
                channel: self.channel,
            });
        }
        validate_velocity_field("音符力度", self.velocity)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityChange {
    pub id: NoteId,
    pub tick: u64,
    pub before_velocity: u8,
    pub after_velocity: u8,
    pub ramp_target: u8,
    pub jitter_delta: i16,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityStrokePreview {
    pub stroke_id: u64,
    pub normalized_start_tick: u64,
    pub normalized_end_tick: u64,
    pub affected_count: usize,
    pub skipped_locked_count: usize,
    pub skipped_scope_count: usize,
    pub clamped_count: usize,
    pub min_after_velocity: Option<u8>,
    pub max_after_velocity: Option<u8>,
    pub mean_after_velocity_permille: Option<u32>,
    pub changes: BTreeMap<NoteId, VelocityChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RampPolylinePoint {
    pub tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterEnvelopeBand {
    pub tick: u64,
    pub center_velocity: u8,
    pub lower_velocity: u8,
    pub upper_velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLaneVisualTheme {
    pub bar_fill: VelocityColorToken,
    pub bar_selected_fill: VelocityColorToken,
    pub bar_locked_fill: VelocityColorToken,
    pub ramp_line: VelocityColorToken,
    pub jitter_band_fill: VelocityColorToken,
    pub bar_width_px: u16,
    pub lane_height_px: u16,
    pub minimum_bar_height_px: u16,
}

impl Default for VelocityLaneVisualTheme {
    fn default() -> Self {
        Self {
            bar_fill: VelocityColorToken::from_argb(0xCC4B_9EFF),
            bar_selected_fill: VelocityColorToken::from_argb(0xFFFF_B020),
            bar_locked_fill: VelocityColorToken::from_argb(0x9980_8690),
            ramp_line: VelocityColorToken::from_argb(0xFF39_D98A),
            jitter_band_fill: VelocityColorToken::from_argb(0x3339_D98A),
            bar_width_px: 4,
            lane_height_px: 128,
            minimum_bar_height_px: 2,
        }
    }
}

impl VelocityLaneVisualTheme {
    pub fn bar_height_px(&self, velocity: u8) -> u16 {
        let v = velocity.clamp(MIN_VELOCITY, MAX_VELOCITY) as u32;
        let max_h = self.lane_height_px as u32;
        let scaled = ((v * max_h) + (MAX_VELOCITY as u32 / 2)) / (MAX_VELOCITY as u32);
        let min_h = self.minimum_bar_height_px.min(self.lane_height_px) as u32;
        scaled.clamp(min_h, max_h) as u16
    }

    pub fn bar_color_for(&self, note: &VelocityNoteSnapshot) -> VelocityColorToken {
        if note.locked {
            self.bar_locked_fill
        } else if note.selected {
            self.bar_selected_fill
        } else {
            self.bar_fill
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLaneSummary {
    pub total_notes: usize,
    pub selected_notes: usize,
    pub locked_notes: usize,
    pub min_velocity: Option<u8>,
    pub max_velocity: Option<u8>,
    pub mean_velocity_permille: Option<u32>,
    pub undo_depth: usize,
    pub redo_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityLaneError {
    InvalidVelocity {
        field: &'static str,
        value: u8,
    },
    InvalidRange {
        field: &'static str,
        min: u8,
        max: u8,
    },
    InvalidCurveParam {
        detail: &'static str,
    },
    InvalidBlendWeight {
        weight_permille: u16,
    },
    InvalidSnapStep {
        step: u8,
    },
    InvalidJitterAmount {
        amount: u8,
    },
    InvalidJitterProb {
        prob_permille: u16,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidPitch {
        pitch: u8,
    },
    ZeroTickSpan,
    StrokeNotFound {
        stroke_id: u64,
    },
    UndoEmpty,
    RedoEmpty,
    HistoryLimitExceeded {
        limit: usize,
    },
    NoteNotFound {
        note_id: NoteId,
    },
    DuplicateNoteId {
        note_id: NoteId,
    },
    NoteLocked {
        note_id: NoteId,
    },
}

impl fmt::Display for VelocityLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidVelocity { field, value } => {
                write!(f, "{field}超出有效范围 1..=127，当前值为 {value}")
            }
            Self::InvalidRange { field, min, max } => {
                write!(f, "{field}下界 {min} 大于上界 {max}")
            }
            Self::InvalidCurveParam { detail } => {
                write!(f, "曲线参数无效：{detail}")
            }
            Self::InvalidBlendWeight { weight_permille } => {
                write!(
                    f,
                    "混合权重千分比必须在 0..=1000 之间，当前值为 {weight_permille}"
                )
            }
            Self::InvalidSnapStep { step } => {
                write!(f, "力度量化步长必须在 1..=32 之间，当前值为 {step}")
            }
            Self::InvalidJitterAmount { amount } => {
                write!(f, "随机抖动幅度必须在 0..=64 之间，当前值为 {amount}")
            }
            Self::InvalidJitterProb { prob_permille } => {
                write!(
                    f,
                    "重音抖动概率千分比必须在 0..=1000 之间，当前值为 {prob_permille}"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道必须在 0..=15 之间，当前值为 {channel}")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "MIDI 音高必须在 0..=127 之间，当前值为 {pitch}")
            }
            Self::ZeroTickSpan => write!(f, "斜坡画笔起止位置相同，无法计算斜率"),
            Self::StrokeNotFound { stroke_id } => {
                write!(f, "未找到编号为 {stroke_id} 的画笔记录")
            }
            Self::UndoEmpty => write!(f, "撤销栈为空，无法继续撤销"),
            Self::RedoEmpty => write!(f, "重做栈为空，无法继续重做"),
            Self::HistoryLimitExceeded { limit } => {
                write!(f, "历史记录上限 {limit} 不能为零")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到编号为 {} 的音符", note_id.0)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号 {} 已存在", note_id.0)
            }
            Self::NoteLocked { note_id } => {
                write!(f, "音符编号 {} 已锁定，无法修改力度", note_id.0)
            }
        }
    }
}

impl std::error::Error for VelocityLaneError {}

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn from_key(seed: u64, key: u64) -> Self {
        let mixed = seed ^ key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        Self { state: mixed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let upper = self.next_u64() >> 11;
        (upper as f64) / ((1u64 << 53) as f64)
    }

    fn next_signed_unit_f64(&mut self) -> f64 {
        self.next_unit_f64() * 2.0 - 1.0
    }
}

#[derive(Debug, Clone)]
struct VelocityStrokeRecord {
    stroke_id: u64,
    deltas: BTreeMap<NoteId, (u8, u8)>,
}

pub struct VelocityLaneController {
    notes: BTreeMap<NoteId, VelocityNoteSnapshot>,
    undo_stack: Vec<VelocityStrokeRecord>,
    redo_stack: Vec<VelocityStrokeRecord>,
    history_limit: usize,
}

impl Default for VelocityLaneController {
    fn default() -> Self {
        Self {
            notes: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            history_limit: DEFAULT_HISTORY_LIMIT,
        }
    }
}

impl VelocityLaneController {
    pub fn new(history_limit: usize) -> Result<Self, VelocityLaneError> {
        if history_limit == 0 {
            return Err(VelocityLaneError::HistoryLimitExceeded { limit: 0 });
        }
        Ok(Self {
            notes: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            history_limit,
        })
    }

    pub fn insert_note(&mut self, note: VelocityNoteSnapshot) -> Result<(), VelocityLaneError> {
        note.validate()?;
        if self.notes.contains_key(&note.id) {
            return Err(VelocityLaneError::DuplicateNoteId { note_id: note.id });
        }
        self.notes.insert(note.id, note);
        Ok(())
    }

    pub fn get_note(&self, note_id: NoteId) -> Option<&VelocityNoteSnapshot> {
        self.notes.get(&note_id)
    }

    pub fn set_note_velocity(
        &mut self,
        note_id: NoteId,
        velocity: u8,
    ) -> Result<(), VelocityLaneError> {
        validate_velocity_field("音符力度", velocity)?;
        let note = self
            .notes
            .get_mut(&note_id)
            .ok_or(VelocityLaneError::NoteNotFound { note_id })?;
        if note.locked {
            return Err(VelocityLaneError::NoteLocked { note_id });
        }
        note.velocity = velocity;
        Ok(())
    }

    pub fn preview_stroke(
        &self,
        stroke: &RampBrushStroke,
    ) -> Result<VelocityStrokePreview, VelocityLaneError> {
        stroke.validate()?;
        let (min_tick, max_tick, _, _) = stroke.normalized_endpoints();
        let mut changes = BTreeMap::new();
        let mut skipped_locked_count = 0usize;
        let mut skipped_scope_count = 0usize;
        let mut clamped_count = 0usize;
        let mut min_after: Option<u8> = None;
        let mut max_after: Option<u8> = None;
        let mut sum_after: u64 = 0;

        let mut in_range_index = 0u32;
        for note in self.notes.values() {
            if note.tick < min_tick || note.tick > max_tick {
                continue;
            }
            if !stroke.scope.matches(note) {
                skipped_scope_count += 1;
                continue;
            }
            if note.locked {
                skipped_locked_count += 1;
                continue;
            }
            let ramp_target = stroke.target_velocity_at_tick(note.tick);
            let blended = stroke.blend_mode.apply(note.velocity, ramp_target);
            let jitter_delta = compute_jitter_delta(&stroke.jitter, note, in_range_index);
            let raw_after = blended + (jitter_delta as i32);
            let snapped = snap_velocity_value(raw_after, stroke.snap_step);
            let eff_min = if stroke.jitter.enabled {
                stroke.clamp_min.max(stroke.jitter.preserve_min_floor)
            } else {
                stroke.clamp_min
            };
            let eff_max = if stroke.jitter.enabled {
                stroke.clamp_max.min(stroke.jitter.preserve_max_ceil)
            } else {
                stroke.clamp_max
            };
            let final_min = eff_min.min(eff_max);
            let final_max = eff_max.max(eff_min);
            let bounded = snapped.clamp(final_min as i32, final_max as i32);
            let clamped = bounded != raw_after;
            let after_velocity = bounded as u8;
            if clamped {
                clamped_count += 1;
            }
            min_after = Some(match min_after {
                Some(cur) => cur.min(after_velocity),
                None => after_velocity,
            });
            max_after = Some(match max_after {
                Some(cur) => cur.max(after_velocity),
                None => after_velocity,
            });
            sum_after += after_velocity as u64;
            changes.insert(
                note.id,
                VelocityChange {
                    id: note.id,
                    tick: note.tick,
                    before_velocity: note.velocity,
                    after_velocity,
                    ramp_target,
                    jitter_delta,
                    clamped,
                },
            );
            in_range_index = in_range_index.saturating_add(1);
        }

        let affected_count = changes.len();
        let mean_after_velocity_permille = if affected_count == 0 {
            None
        } else {
            let scaled = (sum_after * 1000) / (affected_count as u64);
            Some(scaled as u32)
        };

        Ok(VelocityStrokePreview {
            stroke_id: stroke.stroke_id,
            normalized_start_tick: min_tick,
            normalized_end_tick: max_tick,
            affected_count,
            skipped_locked_count,
            skipped_scope_count,
            clamped_count,
            min_after_velocity: min_after,
            max_after_velocity: max_after,
            mean_after_velocity_permille,
            changes,
        })
    }

    pub fn reseed_preview(
        &self,
        stroke: &RampBrushStroke,
        new_seed: u64,
    ) -> Result<VelocityStrokePreview, VelocityLaneError> {
        let reseeded = stroke.with_seed(new_seed);
        self.preview_stroke(&reseeded)
    }

    pub fn commit_stroke(
        &mut self,
        stroke: &RampBrushStroke,
    ) -> Result<VelocityStrokePreview, VelocityLaneError> {
        let preview = self.preview_stroke(stroke)?;
        let mut deltas = BTreeMap::new();
        for (&note_id, change) in &preview.changes {
            if let Some(note) = self.notes.get_mut(&note_id) {
                deltas.insert(note_id, (change.before_velocity, change.after_velocity));
                note.velocity = change.after_velocity;
            }
        }
        if !deltas.is_empty() {
            if self.undo_stack.len() >= self.history_limit {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(VelocityStrokeRecord {
                stroke_id: preview.stroke_id,
                deltas,
            });
            self.redo_stack.clear();
        }
        Ok(preview)
    }

    pub fn undo(&mut self) -> Result<u64, VelocityLaneError> {
        let record = self.undo_stack.pop().ok_or(VelocityLaneError::UndoEmpty)?;
        for (&note_id, &(before, _)) in &record.deltas {
            if let Some(note) = self.notes.get_mut(&note_id) {
                note.velocity = before;
            }
        }
        let stroke_id = record.stroke_id;
        self.redo_stack.push(record);
        Ok(stroke_id)
    }

    pub fn redo(&mut self) -> Result<u64, VelocityLaneError> {
        let record = self.redo_stack.pop().ok_or(VelocityLaneError::RedoEmpty)?;
        for (&note_id, &(_, after)) in &record.deltas {
            if let Some(note) = self.notes.get_mut(&note_id) {
                note.velocity = after;
            }
        }
        let stroke_id = record.stroke_id;
        self.undo_stack.push(record);
        Ok(stroke_id)
    }

    pub fn has_stroke_in_history(&self, stroke_id: u64) -> Result<bool, VelocityLaneError> {
        let found = self.undo_stack.iter().any(|r| r.stroke_id == stroke_id)
            || self.redo_stack.iter().any(|r| r.stroke_id == stroke_id);
        if found {
            Ok(true)
        } else {
            Err(VelocityLaneError::StrokeNotFound { stroke_id })
        }
    }

    pub fn export_summary(&self) -> VelocityLaneSummary {
        let mut selected_notes = 0usize;
        let mut locked_notes = 0usize;
        let mut min_velocity: Option<u8> = None;
        let mut max_velocity: Option<u8> = None;
        let mut sum: u64 = 0;

        for note in self.notes.values() {
            if note.selected {
                selected_notes += 1;
            }
            if note.locked {
                locked_notes += 1;
            }
            min_velocity = Some(match min_velocity {
                Some(cur) => cur.min(note.velocity),
                None => note.velocity,
            });
            max_velocity = Some(match max_velocity {
                Some(cur) => cur.max(note.velocity),
                None => note.velocity,
            });
            sum += note.velocity as u64;
        }

        let total_notes = self.notes.len();
        let mean_velocity_permille = if total_notes == 0 {
            None
        } else {
            Some(((sum * 1000) / (total_notes as u64)) as u32)
        };

        VelocityLaneSummary {
            total_notes,
            selected_notes,
            locked_notes,
            min_velocity,
            max_velocity,
            mean_velocity_permille,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
        }
    }
}

pub fn compute_ramp_polyline_points(
    stroke: &RampBrushStroke,
    segments: usize,
) -> Result<Vec<RampPolylinePoint>, VelocityLaneError> {
    stroke.validate()?;
    let (min_tick, max_tick, _, _) = stroke.normalized_endpoints();
    let segs = segments.max(1);
    let span = max_tick.saturating_sub(min_tick);
    let mut points = Vec::with_capacity(segs + 1);
    for idx in 0..=segs {
        let tick = min_tick + ((span as u128 * idx as u128) / segs as u128) as u64;
        let velocity = stroke
            .target_velocity_at_tick(tick)
            .clamp(stroke.clamp_min, stroke.clamp_max);
        points.push(RampPolylinePoint { tick, velocity });
    }
    Ok(points)
}

pub fn compute_jitter_envelope(
    stroke: &RampBrushStroke,
    segments: usize,
) -> Result<Vec<JitterEnvelopeBand>, VelocityLaneError> {
    stroke.validate()?;
    let polyline = compute_ramp_polyline_points(stroke, segments)?;
    let half = stroke.jitter.envelope_half_width();
    let eff_min = if stroke.jitter.enabled {
        stroke.clamp_min.max(stroke.jitter.preserve_min_floor)
    } else {
        stroke.clamp_min
    };
    let eff_max = if stroke.jitter.enabled {
        stroke.clamp_max.min(stroke.jitter.preserve_max_ceil)
    } else {
        stroke.clamp_max
    };
    let lo_bound = eff_min.min(eff_max);
    let hi_bound = eff_max.max(eff_min);

    let bands = polyline
        .into_iter()
        .map(|pt| {
            let lower = pt.velocity.saturating_sub(half).clamp(lo_bound, hi_bound);
            let upper = pt.velocity.saturating_add(half).clamp(lo_bound, hi_bound);
            JitterEnvelopeBand {
                tick: pt.tick,
                center_velocity: pt.velocity,
                lower_velocity: lower,
                upper_velocity: upper,
            }
        })
        .collect();
    Ok(bands)
}

fn validate_velocity_field(field: &'static str, value: u8) -> Result<(), VelocityLaneError> {
    if (MIN_VELOCITY..=MAX_VELOCITY).contains(&value) {
        Ok(())
    } else {
        Err(VelocityLaneError::InvalidVelocity { field, value })
    }
}

fn validate_velocity_bounds(
    field: &'static str,
    min: u8,
    max: u8,
) -> Result<(), VelocityLaneError> {
    validate_velocity_field(field, min)?;
    validate_velocity_field(field, max)?;
    if min > max {
        return Err(VelocityLaneError::InvalidRange { field, min, max });
    }
    Ok(())
}

fn snap_velocity_value(value: i32, step: u8) -> i32 {
    let s = step.max(1) as i32;
    if s <= 1 {
        return value;
    }
    let half = s / 2;
    let rounded = if value >= 0 {
        ((value + half) / s) * s
    } else {
        ((value - half) / s) * s
    };
    rounded
}

fn compute_jitter_delta(
    config: &JitterConfig,
    note: &VelocityNoteSnapshot,
    in_range_index: u32,
) -> i16 {
    if !config.enabled || config.amount == 0 {
        return 0;
    }
    if let Some(every_n) = config.accent_step_every_n
        && every_n > 0
        && in_range_index.is_multiple_of(every_n)
    {
        return 0;
    }
    let key = if config.chord_lock_same_tick {
        note.tick
    } else {
        note.id.0 ^ note.tick.rotate_left(17)
    };
    let mut rng = SplitMix64::from_key(config.seed, key);
    let amp = config.amount as f64;
    let raw = match config.distribution {
        JitterDistribution::Uniform => rng.next_signed_unit_f64() * amp,
        JitterDistribution::Triangular => {
            let tri = (rng.next_unit_f64() + rng.next_unit_f64()) - 1.0;
            tri * amp
        }
        JitterDistribution::GaussianApprox => {
            let mut acc = 0.0;
            for _ in 0..6 {
                acc += rng.next_unit_f64();
            }
            let normalized = ((acc - 3.0) / 3.0).clamp(-1.0, 1.0);
            normalized * amp
        }
        JitterDistribution::BipolarAccent {
            accent_prob_permille,
            accent_boost,
        } => {
            let base = rng.next_signed_unit_f64() * amp;
            let roll = (rng.next_unit_f64() * 1000.0) as u16;
            if roll < accent_prob_permille {
                let sign = if rng.next_unit_f64() >= 0.5 {
                    1.0
                } else {
                    -1.0
                };
                base + sign * (accent_boost as f64)
            } else {
                base
            }
        }
    };
    raw.round() as i16
}

#[cfg(test)]
mod tests;
