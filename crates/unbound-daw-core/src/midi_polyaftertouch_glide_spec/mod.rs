#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_MIDI_VALUE: u8 = 127;
const MAX_DEADZONE: f64 = 0.5;
const MIN_PITCH_SEMITONES: f64 = -127.0;
const MAX_PITCH_SEMITONES: f64 = 127.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum GlideSpecError {
    InvalidNoteNumber(u8),
    InvalidVelocity(u8),
    InvalidPressure(f64),
    InvalidSampleRate(f64),
    InvalidTimeMs(f64),
    InvalidDeadzone(f64),
    InvalidCurveExponent(f64),
    InvalidPitchSemitones(f64),
    InvalidMaxVoices(usize),
    InvalidStepCount(usize),
}

impl fmt::Display for GlideSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNoteNumber(note) => {
                write!(f, "音符编号超出有效范围（0..=127）：{note}")
            }
            Self::InvalidVelocity(vel) => {
                write!(f, "音符力度超出有效范围（0..=127）：{vel}")
            }
            Self::InvalidPressure(val) => {
                write!(f, "触后压力值必须是 0.0 到 1.0 之间的有限数值：{val}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率必须是大于 0 的有限数值：{rate}")
            }
            Self::InvalidTimeMs(ms) => {
                write!(f, "平滑时间或滑音时长必须是大于等于 0 的有限数值：{ms}")
            }
            Self::InvalidDeadzone(dz) => {
                write!(f, "死区阈值必须是 0.0 到 0.5 之间的有限数值：{dz}")
            }
            Self::InvalidCurveExponent(exp) => {
                write!(f, "曲线指数必须是大于 0 的有限数值：{exp}")
            }
            Self::InvalidPitchSemitones(semi) => {
                write!(f, "音高偏置必须是 -127.0 到 127.0 之间的有限数值：{semi}")
            }
            Self::InvalidMaxVoices(count) => {
                write!(f, "最大复音数必须至少为 1：{count}")
            }
            Self::InvalidStepCount(steps) => {
                write!(f, "步进采样数必须至少为 1：{steps}")
            }
        }
    }
}

impl Error for GlideSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InterpolationCurve {
    #[default]
    Linear,
    Exponential,
    SCurve,
    Step,
}

impl InterpolationCurve {
    pub fn evaluate(self, t: f64, exponent: f64) -> Result<f64, GlideSpecError> {
        if !exponent.is_finite() || exponent <= 0.0 {
            return Err(GlideSpecError::InvalidCurveExponent(exponent));
        }
        let clamped = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            return Err(GlideSpecError::InvalidPressure(t));
        };
        let shaped = match self {
            Self::Linear => clamped,
            Self::Exponential => clamped.powf(exponent),
            Self::SCurve => {
                let s = clamped * clamped * (3.0 - 2.0 * clamped);
                s.powf(exponent)
            }
            Self::Step => {
                if clamped >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Exponential => 1,
            Self::SCurve => 2,
            Self::Step => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AftertouchSmoothingConfig {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub deadzone: f64,
    pub curve: InterpolationCurve,
    pub curve_exponent: f64,
}

impl Default for AftertouchSmoothingConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            attack_ms: 12.0,
            release_ms: 40.0,
            deadzone: 0.01,
            curve: InterpolationCurve::SCurve,
            curve_exponent: 1.0,
        }
    }
}

impl AftertouchSmoothingConfig {
    pub fn validate(&self) -> Result<(), GlideSpecError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(GlideSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 {
            return Err(GlideSpecError::InvalidTimeMs(self.attack_ms));
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 {
            return Err(GlideSpecError::InvalidTimeMs(self.release_ms));
        }
        if !self.deadzone.is_finite() || self.deadzone < 0.0 || self.deadzone > MAX_DEADZONE {
            return Err(GlideSpecError::InvalidDeadzone(self.deadzone));
        }
        if !self.curve_exponent.is_finite() || self.curve_exponent <= 0.0 {
            return Err(GlideSpecError::InvalidCurveExponent(self.curve_exponent));
        }
        Ok(())
    }

    pub fn apply_deadzone(&self, pressure: f64) -> Result<f64, GlideSpecError> {
        validate_pressure(pressure)?;
        if pressure <= self.deadzone {
            return Ok(0.0);
        }
        if self.deadzone >= 1.0 {
            return Ok(0.0);
        }
        let scaled = (pressure - self.deadzone) / (1.0 - self.deadzone);
        Ok(scaled.clamp(0.0, 1.0))
    }

    pub fn normalized_response(&self, t: f64) -> Result<f64, GlideSpecError> {
        self.validate()?;
        self.curve.evaluate(t, self.curve_exponent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct NoteAftertouchState {
    start_pressure: f64,
    current_pressure: f64,
    target_pressure: f64,
    elapsed_ms: f64,
    duration_ms: f64,
}

impl NoteAftertouchState {
    fn new(initial: f64) -> Self {
        Self {
            start_pressure: initial,
            current_pressure: initial,
            target_pressure: initial,
            elapsed_ms: 0.0,
            duration_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolyAftertouchInterpolator {
    config: AftertouchSmoothingConfig,
    states: BTreeMap<u8, NoteAftertouchState>,
}

impl PolyAftertouchInterpolator {
    pub fn new(config: AftertouchSmoothingConfig) -> Result<Self, GlideSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            states: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> AftertouchSmoothingConfig {
        self.config
    }

    pub fn set_target(&mut self, note: u8, pressure: f64) -> Result<(), GlideSpecError> {
        validate_note(note)?;
        let filtered = self.config.apply_deadzone(pressure)?;
        let state = self
            .states
            .entry(note)
            .or_insert_with(|| NoteAftertouchState::new(0.0));
        if (filtered - state.target_pressure).abs() <= f64::EPSILON {
            return Ok(());
        }
        let duration_ms = if filtered >= state.current_pressure {
            self.config.attack_ms
        } else {
            self.config.release_ms
        };
        state.start_pressure = state.current_pressure;
        state.target_pressure = filtered;
        state.elapsed_ms = 0.0;
        state.duration_ms = duration_ms;
        if duration_ms <= 0.0 {
            state.current_pressure = filtered;
        }
        Ok(())
    }

    pub fn advance_frames(&mut self, frames: usize) -> Result<BTreeMap<u8, f64>, GlideSpecError> {
        let delta_ms = (frames as f64 / self.config.sample_rate_hz) * 1000.0;
        let mut snapshot = BTreeMap::new();
        for (&note, state) in &mut self.states {
            if state.duration_ms <= 0.0 {
                state.current_pressure = state.target_pressure;
            } else {
                state.elapsed_ms = (state.elapsed_ms + delta_ms).min(state.duration_ms);
                let ratio = (state.elapsed_ms / state.duration_ms).clamp(0.0, 1.0);
                let shaped = self
                    .config
                    .curve
                    .evaluate(ratio, self.config.curve_exponent)?;
                let value =
                    state.start_pressure + (state.target_pressure - state.start_pressure) * shaped;
                state.current_pressure = value.clamp(0.0, 1.0);
            }
            snapshot.insert(note, state.current_pressure);
        }
        Ok(snapshot)
    }

    pub fn current_pressure(&self, note: u8) -> Result<f64, GlideSpecError> {
        validate_note(note)?;
        Ok(self
            .states
            .get(&note)
            .map_or(0.0, |state| state.current_pressure))
    }

    pub fn remove_note(&mut self, note: u8) -> Result<(), GlideSpecError> {
        validate_note(note)?;
        self.states.remove(&note);
        Ok(())
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }

    pub fn active_note_count(&self) -> usize {
        self.states.len()
    }

    pub fn digest_fnv1a(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.config.curve.code());
        hash = fnv1a_u64(hash, self.config.sample_rate_hz.to_bits());
        hash = fnv1a_u64(hash, self.config.attack_ms.to_bits());
        hash = fnv1a_u64(hash, self.config.release_ms.to_bits());
        hash = fnv1a_u64(hash, self.config.deadzone.to_bits());
        for (&note, state) in &self.states {
            hash = fnv1a_byte(hash, note);
            hash = fnv1a_u64(hash, state.current_pressure.to_bits());
            hash = fnv1a_u64(hash, state.target_pressure.to_bits());
            hash = fnv1a_u64(hash, state.elapsed_ms.to_bits());
        }
        hash
    }
}

pub fn evaluate_aftertouch_ramp(
    config: &AftertouchSmoothingConfig,
    start: f64,
    target: f64,
    steps: usize,
) -> Result<Vec<f64>, GlideSpecError> {
    config.validate()?;
    validate_pressure(start)?;
    validate_pressure(target)?;
    if steps == 0 {
        return Err(GlideSpecError::InvalidStepCount(steps));
    }
    let filtered_start = config.apply_deadzone(start)?;
    let filtered_target = config.apply_deadzone(target)?;
    let mut values = Vec::with_capacity(steps);
    for idx in 0..steps {
        let ratio = if steps == 1 {
            1.0
        } else {
            idx as f64 / (steps - 1) as f64
        };
        let shaped = config.curve.evaluate(ratio, config.curve_exponent)?;
        let val = filtered_start + (filtered_target - filtered_start) * shaped;
        values.push(val.clamp(0.0, 1.0));
    }
    Ok(values)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlideMode {
    Off,
    Always,
    #[default]
    Legato,
}

impl GlideMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Always => 1,
            Self::Legato => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RetriggerPriority {
    #[default]
    LastNote,
    FirstNote,
    LowNote,
    HighNote,
    HighestVelocity,
}

impl RetriggerPriority {
    pub fn code(self) -> u8 {
        match self {
            Self::LastNote => 0,
            Self::FirstNote => 1,
            Self::LowNote => 2,
            Self::HighNote => 3,
            Self::HighestVelocity => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideConfig {
    pub mode: GlideMode,
    pub priority: RetriggerPriority,
    pub glide_time_ms: f64,
    pub curve: InterpolationCurve,
    pub curve_exponent: f64,
    pub max_held_notes: usize,
    pub retrigger_on_release: bool,
}

impl Default for GlideConfig {
    fn default() -> Self {
        Self {
            mode: GlideMode::Legato,
            priority: RetriggerPriority::LastNote,
            glide_time_ms: 65.0,
            curve: InterpolationCurve::Exponential,
            curve_exponent: 1.0,
            max_held_notes: 16,
            retrigger_on_release: true,
        }
    }
}

impl GlideConfig {
    pub fn validate(&self) -> Result<(), GlideSpecError> {
        if !self.glide_time_ms.is_finite() || self.glide_time_ms < 0.0 {
            return Err(GlideSpecError::InvalidTimeMs(self.glide_time_ms));
        }
        if !self.curve_exponent.is_finite() || self.curve_exponent <= 0.0 {
            return Err(GlideSpecError::InvalidCurveExponent(self.curve_exponent));
        }
        if self.max_held_notes == 0 {
            return Err(GlideSpecError::InvalidMaxVoices(self.max_held_notes));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldNote {
    note: u8,
    velocity: u8,
    order: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideEvent {
    pub note: u8,
    pub from_pitch_semitones: f64,
    pub to_pitch_semitones: f64,
    pub glide_duration_ms: f64,
    pub retriggered: bool,
}

#[derive(Debug, Clone)]
pub struct GlidePriorityResolver {
    config: GlideConfig,
    held: BTreeMap<u8, HeldNote>,
    active_note: Option<u8>,
    last_pitch_semitones: Option<f64>,
    next_order: u64,
}

impl GlidePriorityResolver {
    pub fn new(config: GlideConfig) -> Result<Self, GlideSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            held: BTreeMap::new(),
            active_note: None,
            last_pitch_semitones: None,
            next_order: 0,
        })
    }

    pub fn config(&self) -> GlideConfig {
        self.config
    }

    pub fn note_on(
        &mut self,
        note: u8,
        velocity: u8,
    ) -> Result<Option<GlideEvent>, GlideSpecError> {
        validate_note(note)?;
        validate_velocity(velocity)?;
        if velocity == 0 {
            return self.note_off(note);
        }

        let was_legato = !self.held.is_empty();
        if !self.held.contains_key(&note) && self.held.len() >= self.config.max_held_notes {
            if let Some(evict_note) = self.oldest_held_note() {
                self.held.remove(&evict_note);
            }
        }

        let order = self.next_order;
        self.next_order = self.next_order.saturating_add(1);
        self.held.insert(
            note,
            HeldNote {
                note,
                velocity,
                order,
            },
        );

        let selected = self.select_priority_note();
        let previous_active = self.active_note;
        let previous_pitch = self.last_pitch_semitones;

        if selected == Some(note) || selected != previous_active {
            if let Some(target_note) = selected {
                let target_pitch = target_note as f64;
                let from_pitch = previous_pitch.unwrap_or(target_pitch);
                let should_glide = match self.config.mode {
                    GlideMode::Off => false,
                    GlideMode::Always => {
                        previous_pitch.is_some()
                            && target_note != previous_active.unwrap_or(target_note)
                    }
                    GlideMode::Legato => {
                        was_legato
                            && previous_pitch.is_some()
                            && target_note != previous_active.unwrap_or(target_note)
                    }
                };
                let duration_ms = if should_glide {
                    self.config.glide_time_ms
                } else {
                    0.0
                };
                let retriggered = match self.config.mode {
                    GlideMode::Legato => !was_legato,
                    GlideMode::Off | GlideMode::Always => true,
                };
                self.active_note = Some(target_note);
                self.last_pitch_semitones = Some(target_pitch);
                return Ok(Some(GlideEvent {
                    note: target_note,
                    from_pitch_semitones: from_pitch,
                    to_pitch_semitones: target_pitch,
                    glide_duration_ms: duration_ms,
                    retriggered,
                }));
            }
        }
        Ok(None)
    }

    pub fn note_off(&mut self, note: u8) -> Result<Option<GlideEvent>, GlideSpecError> {
        validate_note(note)?;
        let removed = self.held.remove(&note);
        if removed.is_none() {
            return Ok(None);
        }
        let previous_active = self.active_note;
        if previous_active != Some(note) {
            return Ok(None);
        }
        let next = self.select_priority_note();
        match next {
            Some(target_note) => {
                let from_pitch = self.last_pitch_semitones.unwrap_or(target_note as f64);
                let to_pitch = target_note as f64;
                let duration_ms = match self.config.mode {
                    GlideMode::Off => 0.0,
                    GlideMode::Always | GlideMode::Legato => self.config.glide_time_ms,
                };
                self.active_note = Some(target_note);
                self.last_pitch_semitones = Some(to_pitch);
                Ok(Some(GlideEvent {
                    note: target_note,
                    from_pitch_semitones: from_pitch,
                    to_pitch_semitones: to_pitch,
                    glide_duration_ms: duration_ms,
                    retriggered: self.config.retrigger_on_release,
                }))
            }
            None => {
                self.active_note = None;
                Ok(None)
            }
        }
    }

    pub fn sample_pitch_at(
        &self,
        event: &GlideEvent,
        elapsed_ms: f64,
    ) -> Result<f64, GlideSpecError> {
        validate_pitch(event.from_pitch_semitones)?;
        validate_pitch(event.to_pitch_semitones)?;
        if !elapsed_ms.is_finite() || elapsed_ms < 0.0 {
            return Err(GlideSpecError::InvalidTimeMs(elapsed_ms));
        }
        if event.glide_duration_ms <= 0.0 || elapsed_ms >= event.glide_duration_ms {
            return Ok(event.to_pitch_semitones);
        }
        let ratio = (elapsed_ms / event.glide_duration_ms).clamp(0.0, 1.0);
        let shaped = self
            .config
            .curve
            .evaluate(ratio, self.config.curve_exponent)?;
        Ok(event.from_pitch_semitones
            + (event.to_pitch_semitones - event.from_pitch_semitones) * shaped)
    }

    pub fn current_note(&self) -> Option<u8> {
        self.active_note
    }

    pub fn held_count(&self) -> usize {
        self.held.len()
    }

    pub fn clear(&mut self) {
        self.held.clear();
        self.active_note = None;
        self.last_pitch_semitones = None;
    }

    pub fn digest_fnv1a(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.config.mode.code());
        hash = fnv1a_byte(hash, self.config.priority.code());
        hash = fnv1a_byte(hash, self.config.curve.code());
        hash = fnv1a_u64(hash, self.config.glide_time_ms.to_bits());
        hash = fnv1a_byte(hash, self.active_note.unwrap_or(u8::MAX));
        for (&note, entry) in &self.held {
            hash = fnv1a_byte(hash, note);
            hash = fnv1a_byte(hash, entry.velocity);
            hash = fnv1a_u64(hash, entry.order);
        }
        hash
    }

    fn oldest_held_note(&self) -> Option<u8> {
        self.held
            .values()
            .min_by_key(|entry| entry.order)
            .map(|entry| entry.note)
    }

    fn select_priority_note(&self) -> Option<u8> {
        match self.config.priority {
            RetriggerPriority::LastNote => self
                .held
                .values()
                .max_by_key(|entry| entry.order)
                .map(|entry| entry.note),
            RetriggerPriority::FirstNote => self
                .held
                .values()
                .min_by_key(|entry| entry.order)
                .map(|entry| entry.note),
            RetriggerPriority::LowNote => self.held.keys().next().copied(),
            RetriggerPriority::HighNote => self.held.keys().next_back().copied(),
            RetriggerPriority::HighestVelocity => self
                .held
                .values()
                .max_by_key(|entry| (entry.velocity, entry.order))
                .map(|entry| entry.note),
        }
    }
}

pub fn evaluate_glide_ramp(
    config: &GlideConfig,
    from_pitch: f64,
    to_pitch: f64,
    steps: usize,
) -> Result<Vec<f64>, GlideSpecError> {
    config.validate()?;
    validate_pitch(from_pitch)?;
    validate_pitch(to_pitch)?;
    if steps == 0 {
        return Err(GlideSpecError::InvalidStepCount(steps));
    }
    let mut values = Vec::with_capacity(steps);
    for idx in 0..steps {
        let ratio = if steps == 1 {
            1.0
        } else {
            idx as f64 / (steps - 1) as f64
        };
        let shaped = config.curve.evaluate(ratio, config.curve_exponent)?;
        values.push(from_pitch + (to_pitch - from_pitch) * shaped);
    }
    Ok(values)
}

fn validate_note(note: u8) -> Result<(), GlideSpecError> {
    if note > MAX_MIDI_VALUE {
        return Err(GlideSpecError::InvalidNoteNumber(note));
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), GlideSpecError> {
    if velocity > MAX_MIDI_VALUE {
        return Err(GlideSpecError::InvalidVelocity(velocity));
    }
    Ok(())
}

fn validate_pressure(pressure: f64) -> Result<(), GlideSpecError> {
    if !pressure.is_finite() || !(0.0..=1.0).contains(&pressure) {
        return Err(GlideSpecError::InvalidPressure(pressure));
    }
    Ok(())
}

fn validate_pitch(semitones: f64) -> Result<(), GlideSpecError> {
    if !semitones.is_finite() || !(MIN_PITCH_SEMITONES..=MAX_PITCH_SEMITONES).contains(&semitones) {
        return Err(GlideSpecError::InvalidPitchSemitones(semitones));
    }
    Ok(())
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_byte(hash, byte);
    }
    hash
}
