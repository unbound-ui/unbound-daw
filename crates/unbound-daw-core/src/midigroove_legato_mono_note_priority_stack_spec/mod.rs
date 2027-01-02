use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_STACK_DEPTH: usize = 64;
const HARD_MAX_STACK_DEPTH: usize = 128;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const CENTS_PER_SEMITONE: i32 = 100;
const MAX_GLIDE_TICKS: u64 = 15_360;
const MAX_RATE_TICKS_PER_SEMITONE: u64 = 3_840;
const DEFAULT_GLIDE_TICKS: u64 = 240;
const DEFAULT_RATE_TICKS_PER_SEMITONE: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotePriorityMode {
    LastNote,
    LowNote,
    HighNote,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerMode {
    Legato,
    AlwaysRetrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortamentoMode {
    Off,
    Always,
    LegatoOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortamentoCurve {
    Linear,
    ConstantTime,
    ConstantRate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeAction {
    Idle,
    TriggerAttack,
    LegatoHold,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonoSpecError {
    InvalidPitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidMaxDepth {
        max_depth: usize,
    },
    StackOverflow {
        limit: usize,
    },
    NoteNotHeld {
        pitch: u8,
    },
    InvalidGlideTicks {
        ticks: u64,
        limit: u64,
    },
    InvalidGlideRateTicksPerSemitone {
        ticks: u64,
        limit: u64,
    },
    TimestampRegression {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidSampleTick {
        tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidQueryRange {
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for MonoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidPitch { pitch } => {
                write!(f, "MIDI 音高超出合法范围 0..=127：{}", pitch)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度超出合法范围 0..=127：{}", velocity)
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出合法范围 0..=15：{}", channel)
            }
            Self::InvalidMaxDepth { max_depth } => {
                write!(
                    f,
                    "单音栈最大深度无效：{}（须位于 1..={}）",
                    max_depth, HARD_MAX_STACK_DEPTH
                )
            }
            Self::StackOverflow { limit } => {
                write!(f, "单音音符栈已满，超出上限：{}", limit)
            }
            Self::NoteNotHeld { pitch } => {
                write!(f, "尝试释放未处于按住状态的音高：{}", pitch)
            }
            Self::InvalidGlideTicks { ticks, limit } => {
                write!(f, "滑音时长超出上限：{} > {} ticks", ticks, limit)
            }
            Self::InvalidGlideRateTicksPerSemitone { ticks, limit } => {
                write!(f, "滑音速率超出上限：{} > {} ticks/半音", ticks, limit)
            }
            Self::TimestampRegression {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "事件时间戳回退：当前 {} tick 小于上一次 {} tick",
                    current_tick, previous_tick
                )
            }
            Self::InvalidSampleTick {
                tick,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "采样时间点 {} tick 超出滑音区间 [{}..={}]",
                    tick, start_tick, end_tick
                )
            }
            Self::InvalidQueryRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "查询时间区间无效：起始 {} tick 大于结束 {} tick",
                    start_tick, end_tick
                )
            }
        }
    }
}

impl Error for MonoSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonoLegatoConfig {
    pub priority: NotePriorityMode,
    pub retrigger: RetriggerMode,
    pub portamento_mode: PortamentoMode,
    pub portamento_curve: PortamentoCurve,
    pub glide_ticks: u64,
    pub rate_ticks_per_semitone: u64,
    pub max_stack_depth: usize,
    pub velocity_inherit_on_legato: bool,
    pub channel_filter: Option<u8>,
}

impl MonoLegatoConfig {
    pub fn default_spec() -> Self {
        Self {
            priority: NotePriorityMode::LastNote,
            retrigger: RetriggerMode::Legato,
            portamento_mode: PortamentoMode::LegatoOnly,
            portamento_curve: PortamentoCurve::Linear,
            glide_ticks: DEFAULT_GLIDE_TICKS,
            rate_ticks_per_semitone: DEFAULT_RATE_TICKS_PER_SEMITONE,
            max_stack_depth: DEFAULT_MAX_STACK_DEPTH,
            velocity_inherit_on_legato: true,
            channel_filter: None,
        }
    }

    pub fn validate(&self) -> Result<(), MonoSpecError> {
        if self.max_stack_depth == 0 || self.max_stack_depth > HARD_MAX_STACK_DEPTH {
            return Err(MonoSpecError::InvalidMaxDepth {
                max_depth: self.max_stack_depth,
            });
        }
        if self.glide_ticks > MAX_GLIDE_TICKS {
            return Err(MonoSpecError::InvalidGlideTicks {
                ticks: self.glide_ticks,
                limit: MAX_GLIDE_TICKS,
            });
        }
        if self.rate_ticks_per_semitone > MAX_RATE_TICKS_PER_SEMITONE {
            return Err(MonoSpecError::InvalidGlideRateTicksPerSemitone {
                ticks: self.rate_ticks_per_semitone,
                limit: MAX_RATE_TICKS_PER_SEMITONE,
            });
        }
        if let Some(channel) = self.channel_filter {
            validate_channel(channel)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldNoteEntry {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub order: u64,
    pub note_on_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlideSegment {
    pub from_pitch_cents: i32,
    pub to_pitch_cents: i32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub curve: PortamentoCurve,
}

impl GlideSegment {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_active_at(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn sample_cents(&self, tick: u64) -> Result<i32, MonoSpecError> {
        if tick < self.start_tick || tick > self.end_tick {
            return Err(MonoSpecError::InvalidSampleTick {
                tick,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        let duration = self.duration_ticks();
        if duration == 0 || tick == self.end_tick {
            return Ok(self.to_pitch_cents);
        }
        if tick == self.start_tick {
            return Ok(self.from_pitch_cents);
        }
        let elapsed = i128::from(tick.saturating_sub(self.start_tick));
        let span = i128::from(duration);
        let delta = i128::from(self.to_pitch_cents) - i128::from(self.from_pitch_cents);
        let offset = match self.curve {
            PortamentoCurve::Linear
            | PortamentoCurve::ConstantTime
            | PortamentoCurve::ConstantRate => div_round_i128(delta.saturating_mul(elapsed), span),
        };
        let value = i128::from(self.from_pitch_cents).saturating_add(offset);
        Ok(value.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonoTransitionDecision {
    pub active_note: Option<HeldNoteEntry>,
    pub envelope_action: EnvelopeAction,
    pub gate_open: bool,
    pub glide: Option<GlideSegment>,
    pub retriggered: bool,
    pub stack_len: usize,
    pub decision_tick: u64,
    pub output_velocity: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonoNoteStackState {
    config: MonoLegatoConfig,
    held_notes: BTreeMap<u8, HeldNoteEntry>,
    next_order: u64,
    last_tick: u64,
    has_event: bool,
    active_pitch: Option<u8>,
    active_velocity: Option<u8>,
    last_known_pitch_cents: Option<i32>,
    current_glide: Option<GlideSegment>,
    transition_ticks: BTreeSet<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonoInputEvent {
    NoteOn {
        tick: u64,
        pitch: u8,
        velocity: u8,
        channel: u8,
    },
    NoteOff {
        tick: u64,
        pitch: u8,
        channel: u8,
    },
    AllNotesOff {
        tick: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonoSequenceReport {
    pub decisions: Vec<MonoTransitionDecision>,
    pub attack_count: usize,
    pub legato_hold_count: usize,
    pub release_count: usize,
    pub glide_count: usize,
    pub final_active_pitch: Option<u8>,
    pub final_gate_open: bool,
}

impl MonoNoteStackState {
    pub fn new(config: MonoLegatoConfig) -> Result<Self, MonoSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            held_notes: BTreeMap::new(),
            next_order: 1,
            last_tick: 0,
            has_event: false,
            active_pitch: None,
            active_velocity: None,
            last_known_pitch_cents: None,
            current_glide: None,
            transition_ticks: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> MonoLegatoConfig {
        self.config
    }

    pub fn set_config(&mut self, config: MonoLegatoConfig) -> Result<(), MonoSpecError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn stack_len(&self) -> usize {
        self.held_notes.len()
    }

    pub fn is_gate_open(&self) -> bool {
        self.active_pitch.is_some()
    }

    pub fn active_pitch(&self) -> Option<u8> {
        self.active_pitch
    }

    pub fn current_glide(&self) -> Option<GlideSegment> {
        self.current_glide
    }

    pub fn held_pitches(&self) -> Vec<u8> {
        self.held_notes.keys().copied().collect()
    }

    pub fn held_entries_snapshot(&self) -> BTreeMap<u8, HeldNoteEntry> {
        self.held_notes.clone()
    }

    pub fn transition_tick_count(&self) -> usize {
        self.transition_ticks.len()
    }

    pub fn resolve_winner(&self) -> Option<HeldNoteEntry> {
        match self.config.priority {
            NotePriorityMode::LastNote => self
                .held_notes
                .values()
                .max_by_key(|entry| (entry.order, entry.pitch))
                .copied(),
            NotePriorityMode::LowNote => self.held_notes.values().next().copied(),
            NotePriorityMode::HighNote => self.held_notes.values().next_back().copied(),
        }
    }

    pub fn sample_pitch_cents(&self, tick: u64) -> Option<i32> {
        if let Some(glide) = self.current_glide {
            if tick <= glide.start_tick {
                return Some(glide.from_pitch_cents);
            }
            if tick >= glide.end_tick {
                return Some(glide.to_pitch_cents);
            }
            if let Ok(value) = glide.sample_cents(tick) {
                return Some(value);
            }
        }
        self.active_pitch
            .map(pitch_to_cents)
            .or(self.last_known_pitch_cents)
    }

    pub fn note_on(
        &mut self,
        pitch: u8,
        velocity: u8,
        channel: u8,
        tick: u64,
    ) -> Result<MonoTransitionDecision, MonoSpecError> {
        validate_pitch(pitch)?;
        validate_velocity(velocity)?;
        validate_channel(channel)?;
        self.advance_tick(tick)?;

        if let Some(filter_channel) = self.config.channel_filter
            && filter_channel != channel
        {
            return Ok(self.build_noop_decision(tick));
        }

        if velocity == 0 {
            return self.release_note_internal(pitch, tick, false);
        }

        let already_held = self.held_notes.contains_key(&pitch);
        if !already_held && self.held_notes.len() >= self.config.max_stack_depth {
            return Err(MonoSpecError::StackOverflow {
                limit: self.config.max_stack_depth,
            });
        }

        let was_gate_open = self.active_pitch.is_some();
        let previous_pitch = self.active_pitch;
        let previous_velocity = self.active_velocity;
        let from_cents = self.capture_current_cents(tick);

        let entry = HeldNoteEntry {
            pitch,
            velocity,
            channel,
            order: self.next_order,
            note_on_tick: tick,
        };
        self.next_order = self.next_order.saturating_add(1);
        self.held_notes.insert(pitch, entry);

        let winner = self.resolve_winner();
        let Some(winner_entry) = winner else {
            return Ok(self.build_noop_decision(tick));
        };

        let pitch_changed = previous_pitch != Some(winner_entry.pitch);
        let (envelope_action, retriggered) = if !was_gate_open {
            (EnvelopeAction::TriggerAttack, true)
        } else {
            match self.config.retrigger {
                RetriggerMode::AlwaysRetrigger => (EnvelopeAction::TriggerAttack, true),
                RetriggerMode::Legato => (EnvelopeAction::LegatoHold, false),
            }
        };

        let glide = self.plan_glide(
            from_cents,
            pitch_to_cents(winner_entry.pitch),
            tick,
            was_gate_open,
            pitch_changed,
        );

        let output_velocity = if matches!(envelope_action, EnvelopeAction::LegatoHold)
            && self.config.velocity_inherit_on_legato
        {
            previous_velocity.unwrap_or(winner_entry.velocity)
        } else {
            winner_entry.velocity
        };

        self.active_pitch = Some(winner_entry.pitch);
        self.active_velocity = Some(output_velocity);
        self.last_known_pitch_cents = Some(pitch_to_cents(winner_entry.pitch));
        self.current_glide = glide;
        self.transition_ticks.insert(tick);

        Ok(MonoTransitionDecision {
            active_note: Some(winner_entry),
            envelope_action,
            gate_open: true,
            glide,
            retriggered,
            stack_len: self.held_notes.len(),
            decision_tick: tick,
            output_velocity: Some(output_velocity),
        })
    }

    pub fn note_off(
        &mut self,
        pitch: u8,
        channel: u8,
        tick: u64,
    ) -> Result<MonoTransitionDecision, MonoSpecError> {
        validate_pitch(pitch)?;
        validate_channel(channel)?;
        self.advance_tick(tick)?;

        if let Some(filter_channel) = self.config.channel_filter
            && filter_channel != channel
        {
            return Ok(self.build_noop_decision(tick));
        }

        self.release_note_internal(pitch, tick, true)
    }

    pub fn all_notes_off(&mut self, tick: u64) -> Result<MonoTransitionDecision, MonoSpecError> {
        self.advance_tick(tick)?;
        let was_gate_open = self.active_pitch.is_some();
        let current_cents = self.capture_current_cents(tick);
        self.held_notes.clear();
        self.active_pitch = None;
        self.active_velocity = None;
        self.current_glide = None;
        if let Some(cents) = current_cents {
            self.last_known_pitch_cents = Some(cents);
        }
        self.transition_ticks.insert(tick);

        Ok(MonoTransitionDecision {
            active_note: None,
            envelope_action: if was_gate_open {
                EnvelopeAction::Release
            } else {
                EnvelopeAction::Idle
            },
            gate_open: false,
            glide: None,
            retriggered: false,
            stack_len: 0,
            decision_tick: tick,
            output_velocity: None,
        })
    }

    pub fn audit_range_count(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<usize, MonoSpecError> {
        if start_tick > end_tick {
            return Err(MonoSpecError::InvalidQueryRange {
                start_tick,
                end_tick,
            });
        }
        Ok(self.transition_ticks.range(start_tick..=end_tick).count())
    }

    fn release_note_internal(
        &mut self,
        pitch: u8,
        tick: u64,
        strict: bool,
    ) -> Result<MonoTransitionDecision, MonoSpecError> {
        if !self.held_notes.contains_key(&pitch) {
            if strict {
                return Err(MonoSpecError::NoteNotHeld { pitch });
            }
            return Ok(self.build_noop_decision(tick));
        }

        let previous_pitch = self.active_pitch;
        let previous_velocity = self.active_velocity;
        let from_cents = self.capture_current_cents(tick);
        self.held_notes.remove(&pitch);

        let next_winner = self.resolve_winner();
        let Some(winner_entry) = next_winner else {
            self.active_pitch = None;
            self.active_velocity = None;
            self.current_glide = None;
            if let Some(cents) = from_cents {
                self.last_known_pitch_cents = Some(cents);
            }
            self.transition_ticks.insert(tick);
            return Ok(MonoTransitionDecision {
                active_note: None,
                envelope_action: EnvelopeAction::Release,
                gate_open: false,
                glide: None,
                retriggered: false,
                stack_len: 0,
                decision_tick: tick,
                output_velocity: None,
            });
        };

        let pitch_changed = previous_pitch != Some(winner_entry.pitch);
        let (envelope_action, retriggered) = if pitch_changed {
            match self.config.retrigger {
                RetriggerMode::AlwaysRetrigger => (EnvelopeAction::TriggerAttack, true),
                RetriggerMode::Legato => (EnvelopeAction::LegatoHold, false),
            }
        } else {
            (EnvelopeAction::LegatoHold, false)
        };

        let glide = self.plan_glide(
            from_cents,
            pitch_to_cents(winner_entry.pitch),
            tick,
            true,
            pitch_changed,
        );

        let output_velocity = if matches!(envelope_action, EnvelopeAction::LegatoHold)
            && self.config.velocity_inherit_on_legato
        {
            previous_velocity.unwrap_or(winner_entry.velocity)
        } else {
            winner_entry.velocity
        };

        self.active_pitch = Some(winner_entry.pitch);
        self.active_velocity = Some(output_velocity);
        self.last_known_pitch_cents = Some(pitch_to_cents(winner_entry.pitch));
        self.current_glide = glide;
        self.transition_ticks.insert(tick);

        Ok(MonoTransitionDecision {
            active_note: Some(winner_entry),
            envelope_action,
            gate_open: true,
            glide,
            retriggered,
            stack_len: self.held_notes.len(),
            decision_tick: tick,
            output_velocity: Some(output_velocity),
        })
    }

    fn plan_glide(
        &self,
        from_cents: Option<i32>,
        to_cents: i32,
        tick: u64,
        was_gate_open: bool,
        pitch_changed: bool,
    ) -> Option<GlideSegment> {
        let source_cents = from_cents?;
        if !should_enable_glide(
            self.config.portamento_mode,
            was_gate_open,
            true,
            pitch_changed,
        ) {
            return None;
        }
        let duration = compute_glide_duration_ticks(&self.config, source_cents, to_cents);
        if duration == 0 || source_cents == to_cents {
            return None;
        }
        Some(GlideSegment {
            from_pitch_cents: source_cents,
            to_pitch_cents: to_cents,
            start_tick: tick,
            end_tick: tick.saturating_add(duration),
            curve: self.config.portamento_curve,
        })
    }

    fn capture_current_cents(&self, tick: u64) -> Option<i32> {
        self.sample_pitch_cents(tick)
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), MonoSpecError> {
        if self.has_event && tick < self.last_tick {
            return Err(MonoSpecError::TimestampRegression {
                previous_tick: self.last_tick,
                current_tick: tick,
            });
        }
        self.last_tick = tick;
        self.has_event = true;
        Ok(())
    }

    fn build_noop_decision(&self, tick: u64) -> MonoTransitionDecision {
        MonoTransitionDecision {
            active_note: self.resolve_winner(),
            envelope_action: EnvelopeAction::Idle,
            gate_open: self.active_pitch.is_some(),
            glide: self.current_glide,
            retriggered: false,
            stack_len: self.held_notes.len(),
            decision_tick: tick,
            output_velocity: self.active_velocity,
        }
    }
}

pub fn should_enable_glide(
    mode: PortamentoMode,
    was_gate_open: bool,
    previous_pitch_exists: bool,
    changed_pitch: bool,
) -> bool {
    if !previous_pitch_exists || !changed_pitch {
        return false;
    }
    match mode {
        PortamentoMode::Off => false,
        PortamentoMode::Always => true,
        PortamentoMode::LegatoOnly => was_gate_open,
    }
}

pub fn compute_glide_duration_ticks(
    config: &MonoLegatoConfig,
    from_pitch_cents: i32,
    to_pitch_cents: i32,
) -> u64 {
    let distance_cents = i128::from(to_pitch_cents) - i128::from(from_pitch_cents);
    let abs_cents = distance_cents.unsigned_abs();
    if abs_cents == 0 {
        return 0;
    }
    match config.portamento_curve {
        PortamentoCurve::Linear | PortamentoCurve::ConstantTime => config.glide_ticks,
        PortamentoCurve::ConstantRate => {
            let rate = u128::from(config.rate_ticks_per_semitone);
            let denom = u128::from(CENTS_PER_SEMITONE as u32);
            let ticks = (abs_cents.saturating_mul(rate) + denom / 2) / denom;
            ticks.min(u128::from(MAX_GLIDE_TICKS)) as u64
        }
    }
}

pub fn evaluate_sequence(
    config: MonoLegatoConfig,
    events: &[MonoInputEvent],
) -> Result<MonoSequenceReport, MonoSpecError> {
    let mut state = MonoNoteStackState::new(config)?;
    let mut decisions = Vec::with_capacity(events.len());
    let mut attack_count = 0usize;
    let mut legato_hold_count = 0usize;
    let mut release_count = 0usize;
    let mut glide_count = 0usize;

    for event in events {
        let decision = match *event {
            MonoInputEvent::NoteOn {
                tick,
                pitch,
                velocity,
                channel,
            } => state.note_on(pitch, velocity, channel, tick)?,
            MonoInputEvent::NoteOff {
                tick,
                pitch,
                channel,
            } => state.note_off(pitch, channel, tick)?,
            MonoInputEvent::AllNotesOff { tick } => state.all_notes_off(tick)?,
        };
        match decision.envelope_action {
            EnvelopeAction::TriggerAttack => attack_count += 1,
            EnvelopeAction::LegatoHold => legato_hold_count += 1,
            EnvelopeAction::Release => release_count += 1,
            EnvelopeAction::Idle => {}
        }
        if decision.glide.is_some() {
            glide_count += 1;
        }
        decisions.push(decision);
    }

    Ok(MonoSequenceReport {
        decisions,
        attack_count,
        legato_hold_count,
        release_count,
        glide_count,
        final_active_pitch: state.active_pitch(),
        final_gate_open: state.is_gate_open(),
    })
}

pub fn audit_stack_integrity(state: &MonoNoteStackState) -> Result<(), MonoSpecError> {
    let config = state.config();
    config.validate()?;
    if state.stack_len() > config.max_stack_depth {
        return Err(MonoSpecError::StackOverflow {
            limit: config.max_stack_depth,
        });
    }
    if let Some(active) = state.active_pitch()
        && !state.held_notes.contains_key(&active)
    {
        return Err(MonoSpecError::NoteNotHeld { pitch: active });
    }
    Ok(())
}

fn validate_pitch(pitch: u8) -> Result<(), MonoSpecError> {
    if pitch > MAX_MIDI_VALUE {
        return Err(MonoSpecError::InvalidPitch { pitch });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), MonoSpecError> {
    if velocity > MAX_MIDI_VALUE {
        return Err(MonoSpecError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), MonoSpecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(MonoSpecError::InvalidChannel { channel });
    }
    Ok(())
}

fn pitch_to_cents(pitch: u8) -> i32 {
    i32::from(pitch) * CENTS_PER_SEMITONE
}

fn div_round_i128(numerator: i128, denominator: i128) -> i128 {
    if denominator == 0 {
        return 0;
    }
    let half = denominator / 2;
    if numerator >= 0 {
        (numerator + half) / denominator
    } else {
        (numerator - half) / denominator
    }
}

#[cfg(test)]
mod tests;
