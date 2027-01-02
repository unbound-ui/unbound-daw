use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MIN_PPQ: u32 = 96;
const MAX_PPQ: u32 = 9600;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_PORTAMENTO_MS: u32 = 10_000;
const MAX_CURVATURE_MILLI: i32 = 4_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_HELD_NOTES_LIMIT: usize = 128;
const MAX_PROGRESS_MILLI: u16 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NotePriorityMode {
    Latest,
    Highest,
    Lowest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortamentoTimeMode {
    Off,
    FixedTimeMs,
    RatePerOctaveMs,
    RatePerSemitoneMs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortamentoCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LegatoTriggerMode {
    AlwaysGlide,
    LegatoOnly,
    AutoRetrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceError {
    InvalidMidiNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidPortamentoMs {
        time_ms: u32,
        max_ms: u32,
    },
    InvalidCurveCurvature {
        curvature_milli: i32,
        limit_milli: i32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidMaxHeldNotes {
        max_held_notes: usize,
    },
    InvalidTickOrder {
        previous_tick: u64,
        next_tick: u64,
    },
    StackCapacityExceeded {
        max_notes: usize,
    },
    EmptyEventSequence,
    InvalidProgressMilli {
        progress_milli: u16,
    },
    NoteOffWithoutMatch {
        note: u8,
        channel: u8,
    },
}

impl fmt::Display for VoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidMidiNote { note } => {
                write!(f, "音符编号超出范围：{note}，允许区间为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值超出范围：{velocity}，允许区间为 0..=127")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号超出范围：{channel}，允许区间为 0..=15")
            }
            Self::InvalidPortamentoMs { time_ms, max_ms } => {
                write!(f, "滑音时间超出范围：{time_ms} 毫秒，上限为 {max_ms} 毫秒")
            }
            Self::InvalidCurveCurvature {
                curvature_milli,
                limit_milli,
            } => {
                write!(
                    f,
                    "滑音曲率超出范围：{curvature_milli}，允许区间为 -{limit_milli}..={limit_milli}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许区间为 8000..=384000"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符刻度无效：{ppq}，允许区间为 96..=9600")
            }
            Self::InvalidMaxHeldNotes { max_held_notes } => {
                write!(
                    f,
                    "保持音符栈容量无效：{max_held_notes}，允许区间为 1..=128"
                )
            }
            Self::InvalidTickOrder {
                previous_tick,
                next_tick,
            } => {
                write!(
                    f,
                    "事件时刻非单调递增：前序刻度 {previous_tick} 大于当前刻度 {next_tick}"
                )
            }
            Self::StackCapacityExceeded { max_notes } => {
                write!(f, "同时保持音符数超过上限：{max_notes}")
            }
            Self::EmptyEventSequence => write!(f, "输入事件序列为空，无法计算连奏状态迁移"),
            Self::InvalidProgressMilli { progress_milli } => {
                write!(f, "滑音进度超出范围：{progress_milli}，允许区间为 0..=1000")
            }
            Self::NoteOffWithoutMatch { note, channel } => {
                write!(f, "未找到匹配的保持音符：通道 {channel} 音符 {note}")
            }
        }
    }
}

impl Error for VoiceError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortamentoConfig {
    pub priority_mode: NotePriorityMode,
    pub time_mode: PortamentoTimeMode,
    pub curve: PortamentoCurve,
    pub legato_trigger: LegatoTriggerMode,
    pub time_ms: u32,
    pub curvature_milli: i32,
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub max_held_notes: usize,
    pub retune_on_release: bool,
    pub preserve_velocity_on_legato: bool,
}

impl Default for PortamentoConfig {
    fn default() -> Self {
        Self {
            priority_mode: NotePriorityMode::Latest,
            time_mode: PortamentoTimeMode::FixedTimeMs,
            curve: PortamentoCurve::Linear,
            legato_trigger: LegatoTriggerMode::LegatoOnly,
            time_ms: 80,
            curvature_milli: 0,
            sample_rate_hz: 48_000,
            ppq: DEFAULT_PPQ,
            max_held_notes: 32,
            retune_on_release: true,
            preserve_velocity_on_legato: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldNoteRecord {
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub press_order: u64,
    pub start_tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceEventKind {
    NoteOn {
        note: u8,
        velocity: u8,
        channel: u8,
    },
    NoteOff {
        note: u8,
        channel: u8,
    },
    AllNotesOff {
        channel: Option<u8>,
    },
    SetPriority {
        mode: NotePriorityMode,
    },
    SetTimeMode {
        mode: PortamentoTimeMode,
        time_ms: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceInputEvent {
    pub tick: u64,
    pub kind: VoiceEventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionAction {
    Idle,
    Attack,
    LegatoSlide,
    Retrigger,
    ReleaseReturn,
    FullRelease,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceTransition {
    pub tick: u64,
    pub action: TransitionAction,
    pub active_note: Option<u8>,
    pub previous_note: Option<u8>,
    pub velocity: u8,
    pub retrigger_envelope: bool,
    pub glide_duration_ms: u32,
    pub glide_distance_semitones: f64,
    pub held_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchGlideSample {
    pub progress_milli: u16,
    pub current_pitch_semitones: f64,
    pub target_pitch_semitones: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionSummary {
    pub total_events: usize,
    pub attack_count: usize,
    pub legato_slide_count: usize,
    pub retrigger_count: usize,
    pub release_return_count: usize,
    pub full_release_count: usize,
    pub max_held_count: usize,
    pub total_glide_ms: u64,
    pub active_note_counts: BTreeMap<u8, usize>,
    pub unique_notes_played: BTreeSet<u8>,
}

pub fn validate_config(config: &PortamentoConfig) -> Result<(), VoiceError> {
    if config.time_ms > MAX_PORTAMENTO_MS {
        return Err(VoiceError::InvalidPortamentoMs {
            time_ms: config.time_ms,
            max_ms: MAX_PORTAMENTO_MS,
        });
    }
    if config.curvature_milli < -MAX_CURVATURE_MILLI || config.curvature_milli > MAX_CURVATURE_MILLI
    {
        return Err(VoiceError::InvalidCurveCurvature {
            curvature_milli: config.curvature_milli,
            limit_milli: MAX_CURVATURE_MILLI,
        });
    }
    if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(VoiceError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if config.ppq < MIN_PPQ || config.ppq > MAX_PPQ {
        return Err(VoiceError::InvalidPpq { ppq: config.ppq });
    }
    if config.max_held_notes == 0 || config.max_held_notes > MAX_HELD_NOTES_LIMIT {
        return Err(VoiceError::InvalidMaxHeldNotes {
            max_held_notes: config.max_held_notes,
        });
    }
    Ok(())
}

fn validate_note_and_channel(note: u8, channel: u8) -> Result<(), VoiceError> {
    if note > MAX_MIDI_NOTE {
        return Err(VoiceError::InvalidMidiNote { note });
    }
    if channel > MAX_MIDI_CHANNEL {
        return Err(VoiceError::InvalidChannel { channel });
    }
    Ok(())
}

pub fn compute_glide_duration_ms(
    from_note: u8,
    to_note: u8,
    mode: PortamentoTimeMode,
    base_time_ms: u32,
) -> Result<u32, VoiceError> {
    if from_note > MAX_MIDI_NOTE {
        return Err(VoiceError::InvalidMidiNote { note: from_note });
    }
    if to_note > MAX_MIDI_NOTE {
        return Err(VoiceError::InvalidMidiNote { note: to_note });
    }
    if base_time_ms > MAX_PORTAMENTO_MS {
        return Err(VoiceError::InvalidPortamentoMs {
            time_ms: base_time_ms,
            max_ms: MAX_PORTAMENTO_MS,
        });
    }
    let semitone_distance = u64::from(from_note.abs_diff(to_note));
    if semitone_distance == 0 || base_time_ms == 0 {
        return Ok(0);
    }
    let raw_ms = match mode {
        PortamentoTimeMode::Off => 0_u64,
        PortamentoTimeMode::FixedTimeMs => u64::from(base_time_ms),
        PortamentoTimeMode::RatePerOctaveMs => {
            (u64::from(base_time_ms) * semitone_distance + 6) / 12
        }
        PortamentoTimeMode::RatePerSemitoneMs => u64::from(base_time_ms) * semitone_distance,
    };
    let capped = raw_ms.min(u64::from(MAX_PORTAMENTO_MS));
    Ok(capped as u32)
}

pub fn evaluate_curve_norm(
    curve: PortamentoCurve,
    progress_norm: f64,
    curvature_milli: i32,
) -> f64 {
    let t = progress_norm.clamp(0.0, 1.0);
    let c = f64::from(curvature_milli.clamp(-MAX_CURVATURE_MILLI, MAX_CURVATURE_MILLI)) / 1_000.0;
    match curve {
        PortamentoCurve::Linear => t,
        PortamentoCurve::Exponential => {
            let k = 1.0 + c.abs();
            t.powf(1.0 + k)
        }
        PortamentoCurve::Logarithmic => {
            let k = 1.0 + c.abs();
            1.0 - (1.0 - t).powf(1.0 + k)
        }
        PortamentoCurve::SCurve => {
            let smooth = t * t * (3.0 - 2.0 * t);
            if c == 0.0 {
                smooth
            } else {
                let bend = 0.5 + (c * 0.1);
                let power = bend.clamp(0.15, 0.85);
                smooth.powf(power * 2.0)
            }
        }
    }
}

pub fn sample_pitch_glide(
    from_note: u8,
    to_note: u8,
    curve: PortamentoCurve,
    curvature_milli: i32,
    progress_milli: u16,
) -> Result<PitchGlideSample, VoiceError> {
    if from_note > MAX_MIDI_NOTE {
        return Err(VoiceError::InvalidMidiNote { note: from_note });
    }
    if to_note > MAX_MIDI_NOTE {
        return Err(VoiceError::InvalidMidiNote { note: to_note });
    }
    if curvature_milli < -MAX_CURVATURE_MILLI || curvature_milli > MAX_CURVATURE_MILLI {
        return Err(VoiceError::InvalidCurveCurvature {
            curvature_milli,
            limit_milli: MAX_CURVATURE_MILLI,
        });
    }
    if progress_milli > MAX_PROGRESS_MILLI {
        return Err(VoiceError::InvalidProgressMilli { progress_milli });
    }
    let progress_norm = f64::from(progress_milli) / f64::from(MAX_PROGRESS_MILLI);
    let shaped = evaluate_curve_norm(curve, progress_norm, curvature_milli);
    let start = f64::from(from_note);
    let target = f64::from(to_note);
    let current = start + (target - start) * shaped;
    Ok(PitchGlideSample {
        progress_milli,
        current_pitch_semitones: current,
        target_pitch_semitones: target,
    })
}

pub fn duration_ms_to_samples(duration_ms: u32, sample_rate_hz: u32) -> Result<u64, VoiceError> {
    if duration_ms > MAX_PORTAMENTO_MS {
        return Err(VoiceError::InvalidPortamentoMs {
            time_ms: duration_ms,
            max_ms: MAX_PORTAMENTO_MS,
        });
    }
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(VoiceError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(duration_ms) * u128::from(sample_rate_hz);
    let rounded = (numerator + 500) / 1_000;
    Ok(rounded as u64)
}

#[derive(Clone, Debug)]
pub struct MonophonicVoiceTracker {
    config: PortamentoConfig,
    held_notes: BTreeMap<(u8, u8), HeldNoteRecord>,
    active_note: Option<u8>,
    last_released_note: Option<u8>,
    active_velocity: u8,
    next_press_order: u64,
    last_tick: Option<u64>,
}

impl MonophonicVoiceTracker {
    pub fn new(config: PortamentoConfig) -> Result<Self, VoiceError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            held_notes: BTreeMap::new(),
            active_note: None,
            last_released_note: None,
            active_velocity: 0,
            next_press_order: 0,
            last_tick: None,
        })
    }

    pub fn config(&self) -> &PortamentoConfig {
        &self.config
    }

    pub fn active_note(&self) -> Option<u8> {
        self.active_note
    }

    pub fn active_velocity(&self) -> u8 {
        self.active_velocity
    }

    pub fn held_count(&self) -> usize {
        self.held_notes.len()
    }

    pub fn held_notes_sorted(&self) -> Vec<u8> {
        let mut unique = BTreeSet::new();
        for record in self.held_notes.values() {
            unique.insert(record.note);
        }
        unique.into_iter().collect()
    }

    pub fn select_priority_note(&self) -> Option<&HeldNoteRecord> {
        match self.config.priority_mode {
            NotePriorityMode::Latest => self
                .held_notes
                .values()
                .max_by_key(|record| (record.press_order, record.note)),
            NotePriorityMode::Highest => self
                .held_notes
                .values()
                .max_by_key(|record| (record.note, record.press_order)),
            NotePriorityMode::Lowest => self
                .held_notes
                .values()
                .min_by_key(|record| (record.note, std::cmp::Reverse(record.press_order))),
        }
    }

    pub fn reset(&mut self) {
        self.held_notes.clear();
        self.active_note = None;
        self.last_released_note = None;
        self.active_velocity = 0;
        self.next_press_order = 0;
        self.last_tick = None;
    }

    pub fn apply_event(&mut self, event: &VoiceInputEvent) -> Result<VoiceTransition, VoiceError> {
        if let Some(previous_tick) = self.last_tick
            && event.tick < previous_tick
        {
            return Err(VoiceError::InvalidTickOrder {
                previous_tick,
                next_tick: event.tick,
            });
        }
        self.last_tick = Some(event.tick);

        match event.kind {
            VoiceEventKind::NoteOn {
                note,
                velocity,
                channel,
            } => {
                validate_note_and_channel(note, channel)?;
                if velocity > MAX_MIDI_VELOCITY {
                    return Err(VoiceError::InvalidVelocity { velocity });
                }
                if velocity == 0 {
                    return self.handle_note_off(event.tick, note, channel, false);
                }
                self.handle_note_on(event.tick, note, velocity, channel)
            }
            VoiceEventKind::NoteOff { note, channel } => {
                validate_note_and_channel(note, channel)?;
                self.handle_note_off(event.tick, note, channel, false)
            }
            VoiceEventKind::AllNotesOff { channel } => {
                if let Some(ch) = channel
                    && ch > MAX_MIDI_CHANNEL
                {
                    return Err(VoiceError::InvalidChannel { channel: ch });
                }
                self.handle_all_notes_off(event.tick, channel)
            }
            VoiceEventKind::SetPriority { mode } => {
                self.config.priority_mode = mode;
                Ok(self.reevaluate_after_mode_change(event.tick))
            }
            VoiceEventKind::SetTimeMode { mode, time_ms } => {
                if time_ms > MAX_PORTAMENTO_MS {
                    return Err(VoiceError::InvalidPortamentoMs {
                        time_ms,
                        max_ms: MAX_PORTAMENTO_MS,
                    });
                }
                self.config.time_mode = mode;
                self.config.time_ms = time_ms;
                Ok(VoiceTransition {
                    tick: event.tick,
                    action: TransitionAction::Idle,
                    active_note: self.active_note,
                    previous_note: self.active_note,
                    velocity: self.active_velocity,
                    retrigger_envelope: false,
                    glide_duration_ms: 0,
                    glide_distance_semitones: 0.0,
                    held_count: self.held_notes.len(),
                })
            }
        }
    }

    pub fn process_sequence(
        &mut self,
        events: &[VoiceInputEvent],
    ) -> Result<Vec<VoiceTransition>, VoiceError> {
        if events.is_empty() {
            return Err(VoiceError::EmptyEventSequence);
        }
        let mut results = Vec::with_capacity(events.len());
        for event in events {
            let transition = self.apply_event(event)?;
            results.push(transition);
        }
        Ok(results)
    }

    fn handle_note_on(
        &mut self,
        tick: u64,
        note: u8,
        velocity: u8,
        channel: u8,
    ) -> Result<VoiceTransition, VoiceError> {
        let key = (channel, note);
        if !self.held_notes.contains_key(&key)
            && self.held_notes.len() >= self.config.max_held_notes
        {
            return Err(VoiceError::StackCapacityExceeded {
                max_notes: self.config.max_held_notes,
            });
        }
        let previous_active = self.active_note;
        let had_held = !self.held_notes.is_empty();
        self.next_press_order = self.next_press_order.saturating_add(1);
        let record = HeldNoteRecord {
            note,
            velocity,
            channel,
            press_order: self.next_press_order,
            start_tick: tick,
        };
        self.held_notes.insert(key, record);

        let selected = match self.select_priority_note() {
            Some(item) => *item,
            None => record,
        };

        if !had_held {
            let source_for_glide = match self.config.legato_trigger {
                LegatoTriggerMode::AlwaysGlide => self.last_released_note,
                LegatoTriggerMode::LegatoOnly | LegatoTriggerMode::AutoRetrigger => None,
            };
            let glide_ms = match source_for_glide {
                Some(prev) => compute_glide_duration_ms(
                    prev,
                    selected.note,
                    self.config.time_mode,
                    self.config.time_ms,
                )?,
                None => 0,
            };
            let glide_distance = match source_for_glide {
                Some(prev) => f64::from(selected.note) - f64::from(prev),
                None => 0.0,
            };
            self.active_note = Some(selected.note);
            self.active_velocity = selected.velocity;
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::Attack,
                active_note: Some(selected.note),
                previous_note: source_for_glide,
                velocity: selected.velocity,
                retrigger_envelope: true,
                glide_duration_ms: glide_ms,
                glide_distance_semitones: glide_distance,
                held_count: self.held_notes.len(),
            });
        }

        if previous_active == Some(selected.note) {
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::Idle,
                active_note: previous_active,
                previous_note: previous_active,
                velocity: self.active_velocity,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: self.held_notes.len(),
            });
        }

        let from_note = previous_active.unwrap_or(selected.note);
        let glide_ms = compute_glide_duration_ms(
            from_note,
            selected.note,
            self.config.time_mode,
            self.config.time_ms,
        )?;
        let glide_distance = f64::from(selected.note) - f64::from(from_note);
        let next_velocity = if self.config.preserve_velocity_on_legato {
            self.active_velocity
        } else {
            selected.velocity
        };
        self.active_note = Some(selected.note);
        self.active_velocity = next_velocity;
        let action = if glide_ms > 0 {
            TransitionAction::LegatoSlide
        } else {
            TransitionAction::Retrigger
        };
        Ok(VoiceTransition {
            tick,
            action,
            active_note: Some(selected.note),
            previous_note: previous_active,
            velocity: next_velocity,
            retrigger_envelope: false,
            glide_duration_ms: glide_ms,
            glide_distance_semitones: glide_distance,
            held_count: self.held_notes.len(),
        })
    }

    fn handle_note_off(
        &mut self,
        tick: u64,
        note: u8,
        channel: u8,
        strict_match: bool,
    ) -> Result<VoiceTransition, VoiceError> {
        let key = (channel, note);
        let removed = self.held_notes.remove(&key);
        if removed.is_none() && strict_match {
            return Err(VoiceError::NoteOffWithoutMatch { note, channel });
        }
        let previous_active = self.active_note;
        if self.held_notes.is_empty() {
            if let Some(prev) = previous_active {
                self.last_released_note = Some(prev);
            }
            self.active_note = None;
            self.active_velocity = 0;
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::FullRelease,
                active_note: None,
                previous_note: previous_active,
                velocity: 0,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: 0,
            });
        }

        if !self.config.retune_on_release {
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::Idle,
                active_note: previous_active,
                previous_note: previous_active,
                velocity: self.active_velocity,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: self.held_notes.len(),
            });
        }

        let next_record = match self.select_priority_note() {
            Some(item) => *item,
            None => {
                return Ok(VoiceTransition {
                    tick,
                    action: TransitionAction::FullRelease,
                    active_note: None,
                    previous_note: previous_active,
                    velocity: 0,
                    retrigger_envelope: false,
                    glide_duration_ms: 0,
                    glide_distance_semitones: 0.0,
                    held_count: 0,
                });
            }
        };

        if previous_active == Some(next_record.note) {
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::Idle,
                active_note: previous_active,
                previous_note: previous_active,
                velocity: self.active_velocity,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: self.held_notes.len(),
            });
        }

        let from_note = previous_active.unwrap_or(next_record.note);
        let glide_ms = compute_glide_duration_ms(
            from_note,
            next_record.note,
            self.config.time_mode,
            self.config.time_ms,
        )?;
        let glide_distance = f64::from(next_record.note) - f64::from(from_note);
        let next_velocity = if self.config.preserve_velocity_on_legato {
            self.active_velocity
        } else {
            next_record.velocity
        };
        self.active_note = Some(next_record.note);
        self.active_velocity = next_velocity;
        Ok(VoiceTransition {
            tick,
            action: TransitionAction::ReleaseReturn,
            active_note: Some(next_record.note),
            previous_note: previous_active,
            velocity: next_velocity,
            retrigger_envelope: false,
            glide_duration_ms: glide_ms,
            glide_distance_semitones: glide_distance,
            held_count: self.held_notes.len(),
        })
    }

    fn handle_all_notes_off(
        &mut self,
        tick: u64,
        channel: Option<u8>,
    ) -> Result<VoiceTransition, VoiceError> {
        let previous_active = self.active_note;
        match channel {
            None => self.held_notes.clear(),
            Some(target_ch) => {
                self.held_notes.retain(|&(ch, _), _| ch != target_ch);
            }
        }
        if self.held_notes.is_empty() {
            if let Some(prev) = previous_active {
                self.last_released_note = Some(prev);
            }
            self.active_note = None;
            self.active_velocity = 0;
            return Ok(VoiceTransition {
                tick,
                action: TransitionAction::FullRelease,
                active_note: None,
                previous_note: previous_active,
                velocity: 0,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: 0,
            });
        }
        Ok(self.reevaluate_after_mode_change(tick))
    }

    fn reevaluate_after_mode_change(&mut self, tick: u64) -> VoiceTransition {
        let previous_active = self.active_note;
        let selected = match self.select_priority_note() {
            Some(item) => *item,
            None => {
                return VoiceTransition {
                    tick,
                    action: TransitionAction::Idle,
                    active_note: None,
                    previous_note: previous_active,
                    velocity: 0,
                    retrigger_envelope: false,
                    glide_duration_ms: 0,
                    glide_distance_semitones: 0.0,
                    held_count: 0,
                };
            }
        };
        if previous_active == Some(selected.note) {
            return VoiceTransition {
                tick,
                action: TransitionAction::Idle,
                active_note: previous_active,
                previous_note: previous_active,
                velocity: self.active_velocity,
                retrigger_envelope: false,
                glide_duration_ms: 0,
                glide_distance_semitones: 0.0,
                held_count: self.held_notes.len(),
            };
        }
        let from_note = previous_active.unwrap_or(selected.note);
        let glide_ms = compute_glide_duration_ms(
            from_note,
            selected.note,
            self.config.time_mode,
            self.config.time_ms,
        )
        .unwrap_or(0);
        let glide_distance = f64::from(selected.note) - f64::from(from_note);
        self.active_note = Some(selected.note);
        VoiceTransition {
            tick,
            action: if glide_ms > 0 {
                TransitionAction::LegatoSlide
            } else {
                TransitionAction::Retrigger
            },
            active_note: Some(selected.note),
            previous_note: previous_active,
            velocity: self.active_velocity,
            retrigger_envelope: false,
            glide_duration_ms: glide_ms,
            glide_distance_semitones: glide_distance,
            held_count: self.held_notes.len(),
        }
    }
}

pub fn summarize_transitions(transitions: &[VoiceTransition]) -> TransitionSummary {
    let mut attack_count = 0_usize;
    let mut legato_slide_count = 0_usize;
    let mut retrigger_count = 0_usize;
    let mut release_return_count = 0_usize;
    let mut full_release_count = 0_usize;
    let mut max_held_count = 0_usize;
    let mut total_glide_ms = 0_u64;
    let mut unique_notes_played = BTreeSet::new();
    let mut active_note_counts = BTreeMap::new();

    for item in transitions {
        match item.action {
            TransitionAction::Idle => {}
            TransitionAction::Attack => attack_count += 1,
            TransitionAction::LegatoSlide => legato_slide_count += 1,
            TransitionAction::Retrigger => retrigger_count += 1,
            TransitionAction::ReleaseReturn => release_return_count += 1,
            TransitionAction::FullRelease => full_release_count += 1,
        }
        if item.held_count > max_held_count {
            max_held_count = item.held_count;
        }
        total_glide_ms = total_glide_ms.saturating_add(u64::from(item.glide_duration_ms));
        if let Some(note) = item.active_note {
            unique_notes_played.insert(note);
            *active_note_counts.entry(note).or_insert(0) += 1;
        }
    }

    TransitionSummary {
        total_events: transitions.len(),
        attack_count,
        legato_slide_count,
        retrigger_count,
        release_return_count,
        full_release_count,
        max_held_count,
        total_glide_ms,
        active_note_counts,
        unique_notes_played,
    }
}

#[cfg(test)]
mod tests;
