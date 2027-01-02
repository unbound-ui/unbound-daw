use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_ACTIVE_VELOCITY: u8 = 1;
const MAX_LAYERS: usize = 32;
const MAX_OVERLAP_LIMIT: usize = 8;
const MAX_HYSTERESIS_WIDTH: u8 = 16;
const MIN_CURVE_EXPONENT_MILLI: u32 = 250;
const MAX_CURVE_EXPONENT_MILLI: u32 = 4000;
const MIN_GAIN_TRIM_DB_MILLI: i32 = -24000;
const MAX_GAIN_TRIM_DB_MILLI: i32 = 12000;
const MIN_TRANSPOSE_SEMITONES: i8 = -48;
const MAX_TRANSPOSE_SEMITONES: i8 = 48;
const MAX_CHANNEL_OFFSET: u8 = 15;
const MAX_DEBOUNCE_STEPS: u32 = 32;
const WEIGHT_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocitySplitError {
    EmptyLayers,
    TooManyLayers {
        count: usize,
        limit: usize,
    },
    DuplicateLayerId {
        id: u32,
    },
    InvalidVelocityRange {
        id: u32,
        low: u8,
        high: u8,
    },
    InvalidCrossfadeWidth {
        id: u32,
        low: u8,
        high: u8,
        fade_in: u8,
        fade_out: u8,
    },
    InvalidCurveExponent {
        id: u32,
        exponent_milli: u32,
    },
    InvalidGainTrim {
        id: u32,
        gain_trim_db_milli: i32,
    },
    InvalidChannelOffset {
        id: u32,
        channel_offset: u8,
    },
    InvalidTranspose {
        id: u32,
        transpose_semitones: i8,
    },
    InvalidHysteresis {
        width: u8,
        limit: u8,
    },
    InvalidDebounceSteps {
        steps: u32,
        limit: u32,
    },
    InvalidMaxOverlap {
        requested: usize,
        limit: usize,
    },
    OverlapTooDeep {
        velocity: u8,
        depth: usize,
        limit: usize,
    },
    InvalidVelocityValue {
        velocity: u8,
    },
    NoEnabledLayers,
}

impl fmt::Display for VelocitySplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLayers => write!(f, "力度分层配置不能为空"),
            Self::TooManyLayers { count, limit } => {
                write!(f, "力度分层数量超过上限：当前 {count}，上限 {limit}")
            }
            Self::DuplicateLayerId { id } => write!(f, "存在重复的力度分层编号：{id}"),
            Self::InvalidVelocityRange { id, low, high } => {
                write!(f, "分层 {id} 的力度范围非法：下限 {low}，上限 {high}")
            }
            Self::InvalidCrossfadeWidth {
                id,
                low,
                high,
                fade_in,
                fade_out,
            } => {
                write!(
                    f,
                    "分层 {id} 的交叉渐变宽度非法：范围 {low}..={high}，淡入 {fade_in}，淡出 {fade_out}"
                )
            }
            Self::InvalidCurveExponent { id, exponent_milli } => {
                write!(f, "分层 {id} 的渐变曲线指数非法：{exponent_milli} 千分比")
            }
            Self::InvalidGainTrim {
                id,
                gain_trim_db_milli,
            } => {
                write!(
                    f,
                    "分层 {id} 的增益微调超出范围：{gain_trim_db_milli} 毫分贝"
                )
            }
            Self::InvalidChannelOffset { id, channel_offset } => {
                write!(f, "分层 {id} 的通道偏移非法：{channel_offset}")
            }
            Self::InvalidTranspose {
                id,
                transpose_semitones,
            } => {
                write!(f, "分层 {id} 的移调半音数超出范围：{transpose_semitones}")
            }
            Self::InvalidHysteresis { width, limit } => {
                write!(f, "边界滞回宽度超出上限：当前 {width}，上限 {limit}")
            }
            Self::InvalidDebounceSteps { steps, limit } => {
                write!(f, "防抖确认步数超出上限：当前 {steps}，上限 {limit}")
            }
            Self::InvalidMaxOverlap { requested, limit } => {
                write!(f, "最大重叠层数配置非法：当前 {requested}，上限 {limit}")
            }
            Self::OverlapTooDeep {
                velocity,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "力度值 {velocity} 的重叠层数超限：当前 {depth}，上限 {limit}"
                )
            }
            Self::InvalidVelocityValue { velocity } => {
                write!(f, "MIDI 力度值超出有效范围 0..=127：{velocity}")
            }
            Self::NoEnabledLayers => write!(f, "至少需要启用一个力度分层"),
        }
    }
}

impl Error for VelocitySplitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential { exponent_milli: u32 },
}

impl CrossfadeCurve {
    pub fn evaluate_in(self, position: f64) -> f64 {
        let t = position.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * FRAC_PI_2).sin(),
            Self::SCurve => t * t * (3.0 - 2.0 * t),
            Self::Exponential { exponent_milli } => {
                let exponent = f64::from(exponent_milli) / 1000.0;
                t.powf(exponent)
            }
        }
    }

    pub fn evaluate_out(self, position: f64) -> f64 {
        let t = position.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - t,
            Self::EqualPower => (t * FRAC_PI_2).cos(),
            Self::SCurve => {
                let inv = 1.0 - t;
                inv * inv * (3.0 - 2.0 * inv)
            }
            Self::Exponential { exponent_milli } => {
                let exponent = f64::from(exponent_milli) / 1000.0;
                (1.0 - t).powf(exponent)
            }
        }
    }

    fn validate(self, layer_id: u32) -> Result<(), VelocitySplitError> {
        if let Self::Exponential { exponent_milli } = self
            && !(MIN_CURVE_EXPONENT_MILLI..=MAX_CURVE_EXPONENT_MILLI).contains(&exponent_milli)
        {
            return Err(VelocitySplitError::InvalidCurveExponent {
                id: layer_id,
                exponent_milli,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NormalizationPolicy {
    None,
    #[default]
    SumToOne,
    EqualPowerRms,
    PeakClamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoutingMode {
    #[default]
    AllActive,
    ExclusiveHighest,
    ExclusivePriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HysteresisMode {
    Disabled,
    #[default]
    PerLayer,
    BoundarySticky,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLayer {
    pub id: u32,
    pub name: String,
    pub low_velocity: u8,
    pub high_velocity: u8,
    pub fade_in_width: u8,
    pub fade_out_width: u8,
    pub curve: CrossfadeCurve,
    pub priority: i32,
    pub gain_trim_db_milli: i32,
    pub enabled: bool,
    pub channel_offset: u8,
    pub transpose_semitones: i8,
}

impl VelocityLayer {
    pub fn new(id: u32, name: impl Into<String>, low_velocity: u8, high_velocity: u8) -> Self {
        Self {
            id,
            name: name.into(),
            low_velocity,
            high_velocity,
            fade_in_width: 0,
            fade_out_width: 0,
            curve: CrossfadeCurve::EqualPower,
            priority: 0,
            gain_trim_db_milli: 0,
            enabled: true,
            channel_offset: 0,
            transpose_semitones: 0,
        }
    }

    pub fn with_crossfade(mut self, fade_in_width: u8, fade_out_width: u8) -> Self {
        self.fade_in_width = fade_in_width;
        self.fade_out_width = fade_out_width;
        self
    }

    pub fn with_curve(mut self, curve: CrossfadeCurve) -> Self {
        self.curve = curve;
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_gain_trim_db_milli(mut self, gain_trim_db_milli: i32) -> Self {
        self.gain_trim_db_milli = gain_trim_db_milli;
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_channel_offset(mut self, channel_offset: u8) -> Self {
        self.channel_offset = channel_offset;
        self
    }

    pub fn with_transpose_semitones(mut self, transpose_semitones: i8) -> Self {
        self.transpose_semitones = transpose_semitones;
        self
    }

    pub fn span(&self) -> u8 {
        self.high_velocity.saturating_sub(self.low_velocity)
    }

    pub fn validate(&self) -> Result<(), VelocitySplitError> {
        if self.low_velocity < MIN_ACTIVE_VELOCITY
            || self.high_velocity > MAX_MIDI_VELOCITY
            || self.low_velocity > self.high_velocity
        {
            return Err(VelocitySplitError::InvalidVelocityRange {
                id: self.id,
                low: self.low_velocity,
                high: self.high_velocity,
            });
        }
        let max_width = u16::from(self.high_velocity) - u16::from(self.low_velocity) + 1;
        let combined = u16::from(self.fade_in_width) + u16::from(self.fade_out_width);
        if u16::from(self.fade_in_width) > max_width
            || u16::from(self.fade_out_width) > max_width
            || combined > max_width
        {
            return Err(VelocitySplitError::InvalidCrossfadeWidth {
                id: self.id,
                low: self.low_velocity,
                high: self.high_velocity,
                fade_in: self.fade_in_width,
                fade_out: self.fade_out_width,
            });
        }
        self.curve.validate(self.id)?;
        if !(MIN_GAIN_TRIM_DB_MILLI..=MAX_GAIN_TRIM_DB_MILLI).contains(&self.gain_trim_db_milli) {
            return Err(VelocitySplitError::InvalidGainTrim {
                id: self.id,
                gain_trim_db_milli: self.gain_trim_db_milli,
            });
        }
        if self.channel_offset > MAX_CHANNEL_OFFSET {
            return Err(VelocitySplitError::InvalidChannelOffset {
                id: self.id,
                channel_offset: self.channel_offset,
            });
        }
        if !(MIN_TRANSPOSE_SEMITONES..=MAX_TRANSPOSE_SEMITONES).contains(&self.transpose_semitones)
        {
            return Err(VelocitySplitError::InvalidTranspose {
                id: self.id,
                transpose_semitones: self.transpose_semitones,
            });
        }
        Ok(())
    }

    pub fn contains_velocity(&self, velocity: u8) -> bool {
        self.enabled && velocity >= self.low_velocity && velocity <= self.high_velocity
    }

    pub fn contains_with_hysteresis(&self, velocity: u8, margin: u8) -> bool {
        if !self.enabled {
            return false;
        }
        let low = self
            .low_velocity
            .saturating_sub(margin)
            .max(MIN_ACTIVE_VELOCITY);
        let high = self
            .high_velocity
            .saturating_add(margin)
            .min(MAX_MIDI_VELOCITY);
        velocity >= low && velocity <= high
    }

    pub fn overlap_width_with(&self, other: &Self) -> u8 {
        let start = self.low_velocity.max(other.low_velocity);
        let end = self.high_velocity.min(other.high_velocity);
        if start > end { 0 } else { end - start + 1 }
    }

    pub fn raw_weight(&self, velocity: u8) -> f64 {
        if !self.contains_velocity(velocity) {
            return 0.0;
        }
        let mut weight = 1.0_f64;
        if self.fade_in_width > 0 {
            let fade_in_end = self.low_velocity.saturating_add(self.fade_in_width - 1);
            if velocity <= fade_in_end {
                let pos =
                    (f64::from(velocity - self.low_velocity) + 0.5) / f64::from(self.fade_in_width);
                weight = weight.min(self.curve.evaluate_in(pos));
            }
        }
        if self.fade_out_width > 0 {
            let fade_out_start = self.high_velocity.saturating_sub(self.fade_out_width - 1);
            if velocity >= fade_out_start {
                let pos =
                    (f64::from(velocity - fade_out_start) + 0.5) / f64::from(self.fade_out_width);
                weight = weight.min(self.curve.evaluate_out(pos));
            }
        }
        weight.clamp(0.0, 1.0)
    }

    pub fn gain_trim_linear(&self) -> f64 {
        let db = f64::from(self.gain_trim_db_milli) / 1000.0;
        10.0_f64.powf(db / 20.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocitySplitConfig {
    pub layers: Vec<VelocityLayer>,
    pub normalization: NormalizationPolicy,
    pub routing_mode: RoutingMode,
    pub hysteresis_mode: HysteresisMode,
    pub hysteresis_width: u8,
    pub debounce_confirm_steps: u32,
    pub max_overlap_layers: usize,
    pub note_off_zero_velocity_silent: bool,
}

impl VelocitySplitConfig {
    pub fn new(layers: Vec<VelocityLayer>) -> Self {
        Self {
            layers,
            normalization: NormalizationPolicy::SumToOne,
            routing_mode: RoutingMode::AllActive,
            hysteresis_mode: HysteresisMode::PerLayer,
            hysteresis_width: 3,
            debounce_confirm_steps: 2,
            max_overlap_layers: 4,
            note_off_zero_velocity_silent: true,
        }
    }

    pub fn with_normalization(mut self, normalization: NormalizationPolicy) -> Self {
        self.normalization = normalization;
        self
    }

    pub fn with_routing_mode(mut self, routing_mode: RoutingMode) -> Self {
        self.routing_mode = routing_mode;
        self
    }

    pub fn with_hysteresis(mut self, mode: HysteresisMode, width: u8) -> Self {
        self.hysteresis_mode = mode;
        self.hysteresis_width = width;
        self
    }

    pub fn with_debounce_confirm_steps(mut self, steps: u32) -> Self {
        self.debounce_confirm_steps = steps;
        self
    }

    pub fn with_max_overlap_layers(mut self, limit: usize) -> Self {
        self.max_overlap_layers = limit;
        self
    }

    pub fn validate(&self) -> Result<(), VelocitySplitError> {
        if self.layers.is_empty() {
            return Err(VelocitySplitError::EmptyLayers);
        }
        if self.layers.len() > MAX_LAYERS {
            return Err(VelocitySplitError::TooManyLayers {
                count: self.layers.len(),
                limit: MAX_LAYERS,
            });
        }
        if self.hysteresis_width > MAX_HYSTERESIS_WIDTH {
            return Err(VelocitySplitError::InvalidHysteresis {
                width: self.hysteresis_width,
                limit: MAX_HYSTERESIS_WIDTH,
            });
        }
        if self.debounce_confirm_steps > MAX_DEBOUNCE_STEPS {
            return Err(VelocitySplitError::InvalidDebounceSteps {
                steps: self.debounce_confirm_steps,
                limit: MAX_DEBOUNCE_STEPS,
            });
        }
        if self.max_overlap_layers == 0 || self.max_overlap_layers > MAX_OVERLAP_LIMIT {
            return Err(VelocitySplitError::InvalidMaxOverlap {
                requested: self.max_overlap_layers,
                limit: MAX_OVERLAP_LIMIT,
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut enabled_count = 0usize;
        for layer in &self.layers {
            if !seen_ids.insert(layer.id) {
                return Err(VelocitySplitError::DuplicateLayerId { id: layer.id });
            }
            layer.validate()?;
            if layer.enabled {
                enabled_count += 1;
            }
        }
        if enabled_count == 0 {
            return Err(VelocitySplitError::NoEnabledLayers);
        }

        for velocity in MIN_ACTIVE_VELOCITY..=MAX_MIDI_VELOCITY {
            let depth = self
                .layers
                .iter()
                .filter(|layer| layer.contains_velocity(velocity))
                .count();
            if depth > self.max_overlap_layers {
                return Err(VelocitySplitError::OverlapTooDeep {
                    velocity,
                    depth,
                    limit: self.max_overlap_layers,
                });
            }
        }

        Ok(())
    }

    pub fn uncovered_velocities(&self) -> Vec<u8> {
        let mut uncovered = Vec::new();
        for velocity in MIN_ACTIVE_VELOCITY..=MAX_MIDI_VELOCITY {
            if !self
                .layers
                .iter()
                .any(|layer| layer.contains_velocity(velocity))
            {
                uncovered.push(velocity);
            }
        }
        uncovered
    }

    pub fn overlap_map(&self) -> BTreeMap<u8, Vec<u32>> {
        let mut map = BTreeMap::new();
        for velocity in MIN_ACTIVE_VELOCITY..=MAX_MIDI_VELOCITY {
            let ids: Vec<u32> = self
                .layers
                .iter()
                .filter(|layer| layer.contains_velocity(velocity))
                .map(|layer| layer.id)
                .collect();
            if ids.len() >= 2 {
                map.insert(velocity, ids);
            }
        }
        map
    }

    pub fn max_observed_overlap(&self) -> usize {
        let mut max_depth = 0usize;
        for velocity in MIN_ACTIVE_VELOCITY..=MAX_MIDI_VELOCITY {
            let depth = self
                .layers
                .iter()
                .filter(|layer| layer.contains_velocity(velocity))
                .count();
            if depth > max_depth {
                max_depth = depth;
            }
        }
        max_depth
    }

    pub fn find_layer(&self, id: u32) -> Option<&VelocityLayer> {
        self.layers.iter().find(|layer| layer.id == id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerWeight {
    pub layer_id: u32,
    pub raw_weight: f64,
    pub normalized_weight: f64,
    pub effective_gain: f64,
    pub scaled_velocity: u8,
    pub channel_offset: u8,
    pub transpose_semitones: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteEvaluation {
    pub input_velocity: u8,
    pub is_note_off: bool,
    pub weights: Vec<LayerWeight>,
    pub primary_layer_id: Option<u32>,
    pub total_normalized_weight: f64,
    pub rms_energy: f64,
    pub switched: bool,
    pub debounce_suppressed: bool,
}

#[derive(Debug, Clone)]
pub struct VelocitySplitRouter {
    config: VelocitySplitConfig,
    layer_index: BTreeMap<u32, usize>,
    active_primary: Option<u32>,
    active_layers: BTreeSet<u32>,
    pending_primary: Option<u32>,
    pending_streak: u32,
    last_velocity: Option<u8>,
    switch_count: u64,
    suppressed_count: u64,
    transition_counts: BTreeMap<(u32, u32), u64>,
}

impl VelocitySplitRouter {
    pub fn new(config: VelocitySplitConfig) -> Result<Self, VelocitySplitError> {
        config.validate()?;
        let mut layer_index = BTreeMap::new();
        for (idx, layer) in config.layers.iter().enumerate() {
            layer_index.insert(layer.id, idx);
        }
        Ok(Self {
            config,
            layer_index,
            active_primary: None,
            active_layers: BTreeSet::new(),
            pending_primary: None,
            pending_streak: 0,
            last_velocity: None,
            switch_count: 0,
            suppressed_count: 0,
            transition_counts: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &VelocitySplitConfig {
        &self.config
    }

    pub fn active_primary(&self) -> Option<u32> {
        self.active_primary
    }

    pub fn active_layers(&self) -> &BTreeSet<u32> {
        &self.active_layers
    }

    pub fn pending_primary(&self) -> Option<u32> {
        self.pending_primary
    }

    pub fn pending_streak(&self) -> u32 {
        self.pending_streak
    }

    pub fn last_velocity(&self) -> Option<u8> {
        self.last_velocity
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn suppressed_count(&self) -> u64 {
        self.suppressed_count
    }

    pub fn transition_counts(&self) -> &BTreeMap<(u32, u32), u64> {
        &self.transition_counts
    }

    pub fn reset_state(&mut self) {
        self.active_primary = None;
        self.active_layers.clear();
        self.pending_primary = None;
        self.pending_streak = 0;
        self.last_velocity = None;
        self.switch_count = 0;
        self.suppressed_count = 0;
        self.transition_counts.clear();
    }

    pub fn evaluate_stateless(&self, velocity: u8) -> Result<RouteEvaluation, VelocitySplitError> {
        if velocity > MAX_MIDI_VELOCITY {
            return Err(VelocitySplitError::InvalidVelocityValue { velocity });
        }
        if velocity == 0 && self.config.note_off_zero_velocity_silent {
            return Ok(RouteEvaluation {
                input_velocity: 0,
                is_note_off: true,
                weights: Vec::new(),
                primary_layer_id: None,
                total_normalized_weight: 0.0,
                rms_energy: 0.0,
                switched: false,
                debounce_suppressed: false,
            });
        }
        let mut weights = self.compute_weights(velocity, None);
        let primary_layer_id = self.select_primary(&weights);
        self.apply_routing_mode(&mut weights, primary_layer_id);
        let (total_normalized_weight, rms_energy) = compute_totals(&weights);
        Ok(RouteEvaluation {
            input_velocity: velocity,
            is_note_off: false,
            weights,
            primary_layer_id,
            total_normalized_weight,
            rms_energy,
            switched: false,
            debounce_suppressed: false,
        })
    }

    pub fn route_velocity(&mut self, velocity: u8) -> Result<RouteEvaluation, VelocitySplitError> {
        if velocity > MAX_MIDI_VELOCITY {
            return Err(VelocitySplitError::InvalidVelocityValue { velocity });
        }
        self.last_velocity = Some(velocity);
        if velocity == 0 && self.config.note_off_zero_velocity_silent {
            return Ok(RouteEvaluation {
                input_velocity: 0,
                is_note_off: true,
                weights: Vec::new(),
                primary_layer_id: self.active_primary,
                total_normalized_weight: 0.0,
                rms_energy: 0.0,
                switched: false,
                debounce_suppressed: false,
            });
        }

        let hold_set = if self.config.hysteresis_mode == HysteresisMode::Disabled {
            None
        } else {
            Some(&self.active_layers)
        };
        let mut weights = self.compute_weights(velocity, hold_set);
        let raw_candidate = self.select_primary(&weights);
        let candidate_primary = self.apply_hysteresis_hold(velocity, raw_candidate);

        let mut switched = false;
        let mut debounce_suppressed = false;
        let chosen_primary = match (self.active_primary, candidate_primary) {
            (None, Some(new_id)) => {
                self.active_primary = Some(new_id);
                self.pending_primary = None;
                self.pending_streak = 0;
                self.switch_count += 1;
                switched = true;
                Some(new_id)
            }
            (Some(current), Some(new_id)) if current == new_id => {
                self.pending_primary = None;
                self.pending_streak = 0;
                Some(current)
            }
            (Some(current), Some(new_id)) => {
                if self.config.debounce_confirm_steps == 0 {
                    self.active_primary = Some(new_id);
                    self.pending_primary = None;
                    self.pending_streak = 0;
                    self.switch_count += 1;
                    *self.transition_counts.entry((current, new_id)).or_insert(0) += 1;
                    switched = true;
                    Some(new_id)
                } else {
                    if self.pending_primary == Some(new_id) {
                        self.pending_streak = self.pending_streak.saturating_add(1);
                    } else {
                        self.pending_primary = Some(new_id);
                        self.pending_streak = 1;
                    }
                    if self.pending_streak >= self.config.debounce_confirm_steps {
                        self.active_primary = Some(new_id);
                        self.pending_primary = None;
                        self.pending_streak = 0;
                        self.switch_count += 1;
                        *self.transition_counts.entry((current, new_id)).or_insert(0) += 1;
                        switched = true;
                        Some(new_id)
                    } else {
                        self.suppressed_count += 1;
                        debounce_suppressed = true;
                        Some(current)
                    }
                }
            }
            (Some(current), None) => {
                if self.config.hysteresis_mode == HysteresisMode::BoundarySticky
                    && self.layer_by_id(current).is_some_and(|layer| {
                        layer.contains_with_hysteresis(velocity, self.config.hysteresis_width)
                    })
                {
                    self.suppressed_count += 1;
                    debounce_suppressed = true;
                    Some(current)
                } else {
                    self.active_primary = None;
                    self.pending_primary = None;
                    self.pending_streak = 0;
                    None
                }
            }
            (None, None) => None,
        };

        if debounce_suppressed
            && let Some(held_id) = chosen_primary
            && !weights.iter().any(|item| item.layer_id == held_id)
            && let Some(held_layer) = self.layer_by_id(held_id)
        {
            weights.push(LayerWeight {
                layer_id: held_layer.id,
                raw_weight: 1.0,
                normalized_weight: 1.0,
                effective_gain: held_layer.gain_trim_linear(),
                scaled_velocity: velocity.max(MIN_ACTIVE_VELOCITY),
                channel_offset: held_layer.channel_offset,
                transpose_semitones: held_layer.transpose_semitones,
            });
            self.normalize_weights(&mut weights, velocity);
        }

        self.apply_routing_mode(&mut weights, chosen_primary);
        self.active_layers = weights
            .iter()
            .filter(|item| item.normalized_weight > WEIGHT_EPSILON)
            .map(|item| item.layer_id)
            .collect();
        let (total_normalized_weight, rms_energy) = compute_totals(&weights);

        Ok(RouteEvaluation {
            input_velocity: velocity,
            is_note_off: false,
            weights,
            primary_layer_id: chosen_primary,
            total_normalized_weight,
            rms_energy,
            switched,
            debounce_suppressed,
        })
    }

    pub fn route_sequence(
        &mut self,
        velocities: &[u8],
    ) -> Result<Vec<RouteEvaluation>, VelocitySplitError> {
        let mut results = Vec::with_capacity(velocities.len());
        for &velocity in velocities {
            results.push(self.route_velocity(velocity)?);
        }
        Ok(results)
    }

    pub fn build_lookup_table(&self) -> [Option<u32>; 128] {
        let mut table = [None; 128];
        for (velocity, slot) in table.iter_mut().enumerate() {
            if let Ok(eval) = self.evaluate_stateless(velocity as u8) {
                *slot = eval.primary_layer_id;
            }
        }
        table
    }

    fn layer_by_id(&self, id: u32) -> Option<&VelocityLayer> {
        self.layer_index
            .get(&id)
            .and_then(|&idx| self.config.layers.get(idx))
    }

    fn compute_weights(&self, velocity: u8, hold_set: Option<&BTreeSet<u32>>) -> Vec<LayerWeight> {
        let mut items = Vec::new();
        for layer in &self.config.layers {
            let mut raw = layer.raw_weight(velocity);
            if raw <= WEIGHT_EPSILON
                && self.config.hysteresis_mode == HysteresisMode::PerLayer
                && self.config.hysteresis_width > 0
                && let Some(active) = hold_set
                && active.contains(&layer.id)
                && layer.contains_with_hysteresis(velocity, self.config.hysteresis_width)
            {
                let dist = if velocity < layer.low_velocity {
                    layer.low_velocity - velocity
                } else {
                    velocity.saturating_sub(layer.high_velocity)
                };
                let margin = f64::from(self.config.hysteresis_width) + 1.0;
                raw = ((margin - f64::from(dist)) / margin).clamp(0.0, 1.0);
            }
            if raw > WEIGHT_EPSILON {
                items.push(LayerWeight {
                    layer_id: layer.id,
                    raw_weight: raw,
                    normalized_weight: raw,
                    effective_gain: raw * layer.gain_trim_linear(),
                    scaled_velocity: scale_velocity(velocity, raw),
                    channel_offset: layer.channel_offset,
                    transpose_semitones: layer.transpose_semitones,
                });
            }
        }
        self.normalize_weights(&mut items, velocity);
        items
    }

    fn normalize_weights(&self, items: &mut [LayerWeight], velocity: u8) {
        if items.is_empty() {
            return;
        }
        match self.config.normalization {
            NormalizationPolicy::None => {
                for item in items.iter_mut() {
                    item.normalized_weight = item.raw_weight;
                }
            }
            NormalizationPolicy::SumToOne => {
                let sum: f64 = items.iter().map(|item| item.raw_weight).sum();
                if sum > WEIGHT_EPSILON {
                    for item in items.iter_mut() {
                        item.normalized_weight = item.raw_weight / sum;
                    }
                }
            }
            NormalizationPolicy::EqualPowerRms => {
                let rms = items
                    .iter()
                    .map(|item| item.raw_weight * item.raw_weight)
                    .sum::<f64>()
                    .sqrt();
                if rms > WEIGHT_EPSILON {
                    for item in items.iter_mut() {
                        item.normalized_weight = item.raw_weight / rms;
                    }
                }
            }
            NormalizationPolicy::PeakClamp => {
                let peak = items
                    .iter()
                    .map(|item| item.raw_weight)
                    .fold(0.0_f64, f64::max);
                let divisor = if peak > 1.0 { peak } else { 1.0 };
                for item in items.iter_mut() {
                    item.normalized_weight = (item.raw_weight / divisor).clamp(0.0, 1.0);
                }
            }
        }
        for item in items.iter_mut() {
            let trim = self
                .layer_by_id(item.layer_id)
                .map_or(1.0, VelocityLayer::gain_trim_linear);
            item.effective_gain = item.normalized_weight * trim;
            item.scaled_velocity = scale_velocity(velocity, item.normalized_weight);
        }
    }

    fn select_primary(&self, items: &[LayerWeight]) -> Option<u32> {
        let mut best: Option<(i32, f64, u32)> = None;
        for item in items {
            let priority = self
                .layer_by_id(item.layer_id)
                .map_or(0, |layer| layer.priority);
            let candidate = match self.config.routing_mode {
                RoutingMode::ExclusivePriority => {
                    is_better_priority_first(priority, item.normalized_weight, item.layer_id, best)
                }
                RoutingMode::AllActive | RoutingMode::ExclusiveHighest => {
                    is_better_weight_first(priority, item.normalized_weight, item.layer_id, best)
                }
            };
            if candidate {
                best = Some((priority, item.normalized_weight, item.layer_id));
            }
        }
        best.map(|(_, _, id)| id)
    }

    fn apply_hysteresis_hold(&self, velocity: u8, candidate: Option<u32>) -> Option<u32> {
        if self.config.hysteresis_mode == HysteresisMode::Disabled
            || self.config.hysteresis_width == 0
        {
            return candidate;
        }
        let Some(current) = self.active_primary else {
            return candidate;
        };
        if candidate == Some(current) {
            return candidate;
        }
        if self.config.hysteresis_mode == HysteresisMode::BoundarySticky
            && let Some(current_layer) = self.layer_by_id(current)
            && current_layer.contains_with_hysteresis(velocity, self.config.hysteresis_width)
        {
            return Some(current);
        }
        candidate
    }

    fn apply_routing_mode(&self, items: &mut Vec<LayerWeight>, primary: Option<u32>) {
        if self.config.routing_mode == RoutingMode::AllActive {
            return;
        }
        if let Some(primary_id) = primary {
            items.retain(|item| item.layer_id == primary_id);
            if let Some(only) = items.first_mut() {
                only.normalized_weight = 1.0;
                let trim = self
                    .layer_by_id(only.layer_id)
                    .map_or(1.0, VelocityLayer::gain_trim_linear);
                only.effective_gain = trim;
                only.scaled_velocity = only.scaled_velocity.max(MIN_ACTIVE_VELOCITY);
            }
        } else {
            items.clear();
        }
    }
}

fn is_better_weight_first(
    priority: i32,
    weight: f64,
    layer_id: u32,
    best: Option<(i32, f64, u32)>,
) -> bool {
    let Some((best_priority, best_weight, best_id)) = best else {
        return true;
    };
    if weight > best_weight + WEIGHT_EPSILON {
        return true;
    }
    if (weight - best_weight).abs() <= WEIGHT_EPSILON {
        if priority > best_priority {
            return true;
        }
        if priority == best_priority && layer_id < best_id {
            return true;
        }
    }
    false
}

fn is_better_priority_first(
    priority: i32,
    weight: f64,
    layer_id: u32,
    best: Option<(i32, f64, u32)>,
) -> bool {
    let Some((best_priority, best_weight, best_id)) = best else {
        return true;
    };
    if priority > best_priority {
        return true;
    }
    if priority == best_priority {
        if weight > best_weight + WEIGHT_EPSILON {
            return true;
        }
        if (weight - best_weight).abs() <= WEIGHT_EPSILON && layer_id < best_id {
            return true;
        }
    }
    false
}

fn scale_velocity(velocity: u8, weight: f64) -> u8 {
    if velocity == 0 || weight <= WEIGHT_EPSILON {
        return 0;
    }
    let scaled = (f64::from(velocity) * weight.clamp(0.0, 1.0)).round();
    (scaled as u8).clamp(MIN_ACTIVE_VELOCITY, MAX_MIDI_VELOCITY)
}

fn compute_totals(items: &[LayerWeight]) -> (f64, f64) {
    let sum = items.iter().map(|item| item.normalized_weight).sum();
    let rms = items
        .iter()
        .map(|item| item.normalized_weight * item.normalized_weight)
        .sum::<f64>()
        .sqrt();
    (sum, rms)
}

#[cfg(test)]
mod tests;
