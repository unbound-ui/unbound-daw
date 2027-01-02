use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

fn splitmix64_mix(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    let mut state = hash;
    for byte in value.to_le_bytes() {
        state ^= u64::from(byte);
        state = state.wrapping_mul(0x0000_0100_0000_01b3);
    }
    state
}

fn fnv1a_update_bytes(hash: u64, bytes: &[u8]) -> u64 {
    let mut state = hash;
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(0x0000_0100_0000_01b3);
    }
    state
}

fn clamp_unit(value: f64) -> f64 {
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn clamp_bipolar(value: f64) -> f64 {
    if value < -1.0 {
        -1.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModulatorSpecError {
    EmptyModulatorId,
    InvalidSampleRate,
    InvalidBpm,
    InvalidPpq,
    InvalidFreeRateMillihz,
    InvalidGlideRatio,
    InvalidDepth,
    InvalidOffset,
    InvalidSubStepPhase,
    DuplicateModulatorId(String),
    UnknownModulatorId(String),
    EmptyBatch,
    StepCountOverflow,
}

impl fmt::Display for ModulatorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyModulatorId => write!(f, "调制器标识不能为空"),
            Self::InvalidSampleRate => write!(f, "采样率必须为有限正数"),
            Self::InvalidBpm => write!(f, "速度参数必须为有限正数"),
            Self::InvalidPpq => write!(f, "每四分音符刻度数必须大于零"),
            Self::InvalidFreeRateMillihz => write!(f, "自由运行频率必须在有效毫赫兹范围内"),
            Self::InvalidGlideRatio => write!(f, "滑音比例必须在零到一之间"),
            Self::InvalidDepth => write!(f, "调制深度必须在零到一之间"),
            Self::InvalidOffset => write!(f, "双极性偏置必须在负一到正一之间"),
            Self::InvalidSubStepPhase => write!(f, "步内相位必须为有限数且位于零到一之间"),
            Self::DuplicateModulatorId(id) => write!(f, "调制器标识已存在：{id}"),
            Self::UnknownModulatorId(id) => write!(f, "未找到指定调制器标识：{id}"),
            Self::EmptyBatch => write!(f, "批量求值列表不能为空"),
            Self::StepCountOverflow => write!(f, "步进索引计算发生溢出"),
        }
    }
}

impl std::error::Error for ModulatorSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeedOrigin {
    Fixed(u64),
    DerivedFromSlot {
        project_seed: u64,
        track_id: u32,
        modulator_slot: u16,
    },
}

impl SeedOrigin {
    pub fn resolve_seed(&self) -> u64 {
        match *self {
            Self::Fixed(seed) => splitmix64_mix(seed ^ 0x517c_c1b7_2722_0a95),
            Self::DerivedFromSlot {
                project_seed,
                track_id,
                modulator_slot,
            } => {
                let folded = (u64::from(track_id) << 16) | u64::from(modulator_slot);
                splitmix64_mix(project_seed ^ splitmix64_mix(folded ^ 0x9e37_79b9_7f4a_7c15))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepSyncDivision {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletEighth,
    TripletSixteenth,
    DottedEighth,
    FreeRunningMillihz(u32),
}

impl StepSyncDivision {
    pub fn validate(&self) -> Result<(), ModulatorSpecError> {
        match *self {
            Self::FreeRunningMillihz(mhz) if !(50..=200_000).contains(&mhz) => {
                Err(ModulatorSpecError::InvalidFreeRateMillihz)
            }
            _ => Ok(()),
        }
    }

    pub fn ticks_per_step(&self, ppq: u64) -> Result<Option<u64>, ModulatorSpecError> {
        if ppq == 0 {
            return Err(ModulatorSpecError::InvalidPpq);
        }
        let ticks = match *self {
            Self::Quarter => Some(ppq),
            Self::Eighth => Some(ppq / 2),
            Self::Sixteenth => Some(ppq / 4),
            Self::ThirtySecond => Some(ppq / 8),
            Self::TripletEighth => Some(ppq / 3),
            Self::TripletSixteenth => Some(ppq / 6),
            Self::DottedEighth => Some((ppq * 3) / 4),
            Self::FreeRunningMillihz(_) => None,
        };
        if let Some(value) = ticks
            && value == 0
        {
            return Err(ModulatorSpecError::InvalidPpq);
        }
        Ok(ticks)
    }

    pub fn step_duration_samples(
        &self,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, ModulatorSpecError> {
        self.validate()?;
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(ModulatorSpecError::InvalidSampleRate);
        }
        match *self {
            Self::FreeRunningMillihz(mhz) => {
                let hz = f64::from(mhz) / 1000.0;
                Ok(sample_rate_hz / hz)
            }
            _ => {
                if !bpm.is_finite() || bpm <= 0.0 {
                    return Err(ModulatorSpecError::InvalidBpm);
                }
                let quarter_samples = sample_rate_hz * (60.0 / bpm);
                let factor = match *self {
                    Self::Quarter => 1.0,
                    Self::Eighth => 0.5,
                    Self::Sixteenth => 0.25,
                    Self::ThirtySecond => 0.125,
                    Self::TripletEighth => 1.0 / 3.0,
                    Self::TripletSixteenth => 1.0 / 6.0,
                    Self::DottedEighth => 0.75,
                    Self::FreeRunningMillihz(_) => 1.0,
                };
                Ok(quarter_samples * factor)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideCurveMode {
    None,
    Linear,
    Exponential,
    SCurve,
}

impl GlideCurveMode {
    pub fn apply_curve(&self, normalized_phase: f64) -> f64 {
        let t = clamp_unit(normalized_phase);
        match *self {
            Self::None => 1.0,
            Self::Linear => t,
            Self::Exponential => {
                let k = 4.0;
                let denom = 1.0 - (-k_f64(k)).exp();
                (1.0 - (-(k * t)).exp()) / denom
            }
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }
}

fn k_f64(v: f64) -> f64 {
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleHoldPolarity {
    Unipolar,
    Bipolar,
}

impl SampleHoldPolarity {
    pub fn map_raw(&self, raw_unit: f64) -> f64 {
        let clamped = clamp_unit(raw_unit);
        match *self {
            Self::Unipolar => clamped,
            Self::Bipolar => clamped * 2.0 - 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RandomShModulatorConfig {
    pub modulator_id: String,
    pub seed_origin: SeedOrigin,
    pub sync_division: StepSyncDivision,
    pub glide_mode: GlideCurveMode,
    pub glide_ratio: f64,
    pub polarity: SampleHoldPolarity,
    pub depth: f64,
    pub bipolar_offset: f64,
    pub phase_offset_steps: u64,
}

impl RandomShModulatorConfig {
    pub fn validate(&self) -> Result<(), ModulatorSpecError> {
        if self.modulator_id.trim().is_empty() {
            return Err(ModulatorSpecError::EmptyModulatorId);
        }
        self.sync_division.validate()?;
        if !self.glide_ratio.is_finite() || !(0.0..=1.0).contains(&self.glide_ratio) {
            return Err(ModulatorSpecError::InvalidGlideRatio);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(ModulatorSpecError::InvalidDepth);
        }
        if !self.bipolar_offset.is_finite() || !(-1.0..=1.0).contains(&self.bipolar_offset) {
            return Err(ModulatorSpecError::InvalidOffset);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        splitmix64_mix(self.state)
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let shifted = self.next_u64() >> 11;
        (shifted as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn sample_at_step(base_seed: u64, step_index: u64) -> f64 {
        let step_hash = splitmix64_mix(base_seed ^ step_index.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let shifted = step_hash >> 11;
        (shifted as f64) * (1.0 / ((1_u64 << 53) as f64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulatorStepSnapshot {
    pub step_index: u64,
    pub previous_raw: f64,
    pub target_raw: f64,
    pub sub_step_phase: f64,
    pub glided_raw: f64,
    pub output_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RandomShModulatorEngine {
    config: RandomShModulatorConfig,
    resolved_seed: u64,
    last_step_index: u64,
    previous_raw: f64,
    current_raw: f64,
}

impl RandomShModulatorEngine {
    pub fn new(config: RandomShModulatorConfig) -> Result<Self, ModulatorSpecError> {
        config.validate()?;
        let resolved_seed = config.seed_origin.resolve_seed();
        let initial_raw =
            DeterministicPrng::sample_at_step(resolved_seed, config.phase_offset_steps);
        Ok(Self {
            config,
            resolved_seed,
            last_step_index: 0,
            previous_raw: initial_raw,
            current_raw: initial_raw,
        })
    }

    pub fn resolved_seed(&self) -> u64 {
        self.resolved_seed
    }

    pub fn last_step_index(&self) -> u64 {
        self.last_step_index
    }

    pub fn reset(&mut self) {
        self.last_step_index = 0;
        let initial_raw =
            DeterministicPrng::sample_at_step(self.resolved_seed, self.config.phase_offset_steps);
        self.previous_raw = initial_raw;
        self.current_raw = initial_raw;
    }

    pub fn evaluate_at_step(
        &self,
        step_index: u64,
        sub_step_phase: f64,
    ) -> Result<ModulatorStepSnapshot, ModulatorSpecError> {
        if !sub_step_phase.is_finite() || !(0.0..=1.0).contains(&sub_step_phase) {
            return Err(ModulatorSpecError::InvalidSubStepPhase);
        }
        let shifted_step = step_index
            .checked_add(self.config.phase_offset_steps)
            .ok_or(ModulatorSpecError::StepCountOverflow)?;
        let target_raw = DeterministicPrng::sample_at_step(self.resolved_seed, shifted_step);
        let previous_raw = if shifted_step == 0 {
            target_raw
        } else {
            DeterministicPrng::sample_at_step(self.resolved_seed, shifted_step - 1)
        };
        let glided_raw = if self.config.glide_mode == GlideCurveMode::None
            || self.config.glide_ratio <= 0.0
            || sub_step_phase >= self.config.glide_ratio
        {
            target_raw
        } else {
            let local_phase = sub_step_phase / self.config.glide_ratio;
            let shaped = self.config.glide_mode.apply_curve(local_phase);
            previous_raw + (target_raw - previous_raw) * shaped
        };
        let polarized = self.config.polarity.map_raw(glided_raw);
        let scaled = polarized * self.config.depth + self.config.bipolar_offset;
        let output_value = match self.config.polarity {
            SampleHoldPolarity::Unipolar => clamp_unit(scaled),
            SampleHoldPolarity::Bipolar => clamp_bipolar(scaled),
        };
        Ok(ModulatorStepSnapshot {
            step_index,
            previous_raw,
            target_raw,
            sub_step_phase,
            glided_raw,
            output_value,
        })
    }

    pub fn evaluate_at_sample(
        &self,
        sample_index: u64,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<ModulatorStepSnapshot, ModulatorSpecError> {
        let step_samples = self
            .config
            .sync_division
            .step_duration_samples(bpm, sample_rate_hz)?;
        let position = (sample_index as f64) / step_samples;
        if !position.is_finite() || position < 0.0 || position >= (u64::MAX as f64) {
            return Err(ModulatorSpecError::StepCountOverflow);
        }
        let step_index = position.floor() as u64;
        let sub_step_phase = clamp_unit(position - (step_index as f64));
        self.evaluate_at_step(step_index, sub_step_phase)
    }

    pub fn evaluate_at_tick(
        &self,
        tick_index: u64,
        ppq: u64,
    ) -> Result<Option<ModulatorStepSnapshot>, ModulatorSpecError> {
        let Some(step_ticks) = self.config.sync_division.ticks_per_step(ppq)? else {
            return Ok(None);
        };
        let step_index = tick_index / step_ticks;
        let remainder = tick_index % step_ticks;
        let sub_step_phase = (remainder as f64) / (step_ticks as f64);
        let snapshot = self.evaluate_at_step(step_index, sub_step_phase)?;
        Ok(Some(snapshot))
    }

    pub fn advance_to_step(
        &mut self,
        step_index: u64,
        sub_step_phase: f64,
    ) -> Result<ModulatorStepSnapshot, ModulatorSpecError> {
        let snapshot = self.evaluate_at_step(step_index, sub_step_phase)?;
        self.last_step_index = step_index;
        self.previous_raw = snapshot.previous_raw;
        self.current_raw = snapshot.glided_raw;
        Ok(snapshot)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModulatorSyncRegistry {
    entries: BTreeMap<String, RandomShModulatorConfig>,
    locked_ids: BTreeSet<String>,
}

impl ModulatorSyncRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            locked_ids: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, config: RandomShModulatorConfig) -> Result<(), ModulatorSpecError> {
        config.validate()?;
        if self.entries.contains_key(&config.modulator_id) {
            return Err(ModulatorSpecError::DuplicateModulatorId(
                config.modulator_id,
            ));
        }
        self.entries.insert(config.modulator_id.clone(), config);
        Ok(())
    }

    pub fn set_locked(
        &mut self,
        modulator_id: &str,
        locked: bool,
    ) -> Result<(), ModulatorSpecError> {
        if !self.entries.contains_key(modulator_id) {
            return Err(ModulatorSpecError::UnknownModulatorId(
                modulator_id.to_owned(),
            ));
        }
        if locked {
            self.locked_ids.insert(modulator_id.to_owned());
        } else {
            self.locked_ids.remove(modulator_id);
        }
        Ok(())
    }

    pub fn is_locked(&self, modulator_id: &str) -> bool {
        self.locked_ids.contains(modulator_id)
    }

    pub fn get(&self, modulator_id: &str) -> Option<&RandomShModulatorConfig> {
        self.entries.get(modulator_id)
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn evaluate_batch_at_sample(
        &self,
        sample_index: u64,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<BTreeMap<String, ModulatorStepSnapshot>, ModulatorSpecError> {
        if self.entries.is_empty() {
            return Err(ModulatorSpecError::EmptyBatch);
        }
        let mut results = BTreeMap::new();
        for (id, config) in &self.entries {
            let engine = RandomShModulatorEngine::new(config.clone())?;
            let snapshot = engine.evaluate_at_sample(sample_index, bpm, sample_rate_hz)?;
            results.insert(id.clone(), snapshot);
        }
        Ok(results)
    }

    pub fn compute_sync_digest(
        &self,
        sample_index: u64,
        bpm: f64,
        sample_rate_hz: f64,
    ) -> Result<u64, ModulatorSpecError> {
        let snapshots = self.evaluate_batch_at_sample(sample_index, bpm, sample_rate_hz)?;
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for (id, snap) in &snapshots {
            hash = fnv1a_update_bytes(hash, id.as_bytes());
            hash = fnv1a_update_u64(hash, snap.step_index);
            hash = fnv1a_update_u64(hash, snap.output_value.to_bits());
            hash = fnv1a_update_u64(hash, u64::from(self.is_locked(id)));
        }
        Ok(hash)
    }
}

#[cfg(test)]
mod tests;
