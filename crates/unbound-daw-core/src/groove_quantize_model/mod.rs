use std::error::Error;
use std::fmt;

pub const TEMPLATE_STEP_COUNT: usize = 16;
pub const MIN_PPQ: u32 = 24;
pub const MAX_PPQ: u32 = 9600;
pub const DEFAULT_PPQ: u32 = 480;
pub const MIN_SWING_PERCENT: f32 = 0.0;
pub const MAX_SWING_PERCENT: f32 = 100.0;
pub const MIN_STRENGTH_PERCENT: f32 = 0.0;
pub const MAX_STRENGTH_PERCENT: f32 = 100.0;
pub const MIN_VELOCITY_OFFSET: i16 = -127;
pub const MAX_VELOCITY_OFFSET: i16 = 127;
pub const MAX_MICRO_OFFSET_TICKS: i32 = 480;
pub const MAX_TEMPLATE_NAME_CHARS: usize = 64;
pub const DEFAULT_MAX_HISTORY: usize = 64;
pub const MAX_HISTORY_LIMIT: usize = 1024;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantizeGrid {
    Quarter,
    QuarterTriplet,
    Eighth,
    EighthTriplet,
    #[default]
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
    SixtyFourthTriplet,
}

impl QuantizeGrid {
    pub const ALL: [Self; 10] = [
        Self::Quarter,
        Self::QuarterTriplet,
        Self::Eighth,
        Self::EighthTriplet,
        Self::Sixteenth,
        Self::SixteenthTriplet,
        Self::ThirtySecond,
        Self::ThirtySecondTriplet,
        Self::SixtyFourth,
        Self::SixtyFourthTriplet,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::QuarterTriplet => "1/4T",
            Self::Eighth => "1/8",
            Self::EighthTriplet => "1/8T",
            Self::Sixteenth => "1/16",
            Self::SixteenthTriplet => "1/16T",
            Self::ThirtySecond => "1/32",
            Self::ThirtySecondTriplet => "1/32T",
            Self::SixtyFourth => "1/64",
            Self::SixtyFourthTriplet => "1/64T",
        }
    }

    pub const fn steps_per_bar(self) -> u16 {
        match self {
            Self::Quarter => 4,
            Self::QuarterTriplet => 6,
            Self::Eighth => 8,
            Self::EighthTriplet => 12,
            Self::Sixteenth => 16,
            Self::SixteenthTriplet => 24,
            Self::ThirtySecond => 32,
            Self::ThirtySecondTriplet => 48,
            Self::SixtyFourth => 64,
            Self::SixtyFourthTriplet => 96,
        }
    }

    pub const fn numerator_denominator(self) -> (u32, u32) {
        match self {
            Self::Quarter => (1, 1),
            Self::QuarterTriplet => (2, 3),
            Self::Eighth => (1, 2),
            Self::EighthTriplet => (1, 3),
            Self::Sixteenth => (1, 4),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecond => (1, 8),
            Self::ThirtySecondTriplet => (1, 12),
            Self::SixtyFourth => (1, 16),
            Self::SixtyFourthTriplet => (1, 24),
        }
    }

    pub fn ticks(self, ppq: u32) -> Result<u32, GrooveQuantizeError> {
        validate_ppq(ppq)?;
        let (num, den) = self.numerator_denominator();
        let numerator = u64::from(ppq)
            .checked_mul(u64::from(num))
            .ok_or(GrooveQuantizeError::NumericOverflow)?;
        let result = numerator / u64::from(den);
        if result == 0 {
            return Err(GrooveQuantizeError::GridTooFine {
                grid: self.label(),
                ppq,
            });
        }
        u32::try_from(result).map_err(|_| GrooveQuantizeError::NumericOverflow)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GrooveQuantizeError {
    InvalidPpq { ppq: u32 },
    GridTooFine { grid: &'static str, ppq: u32 },
    InvalidSwingPercent { value: f32 },
    InvalidStrengthPercent { value: f32 },
    InvalidVelocityStrengthPercent { value: f32 },
    EmptyTemplateName,
    TemplateNameTooLong { length: usize, max: usize },
    InvalidActiveSteps { steps: usize, max: usize },
    StepIndexOutOfRange { step: usize, active_steps: usize },
    VelocityOffsetOutOfRange { step: usize, offset: i16 },
    TimingOffsetOutOfRange { step: usize, offset_ticks: i32 },
    InvalidMaxHistory { max_history: usize, max: usize },
    InvalidMidiPitch { note_id: u64, pitch: u8 },
    InvalidMidiDuration { note_id: u64 },
    InvalidMidiVelocity { note_id: u64, velocity: u8 },
    NumericOverflow,
}

impl fmt::Display for GrooveQuantizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "每四分音符刻度数（PPQ）无效：{ppq}，合法范围为 {MIN_PPQ}..={MAX_PPQ}"
                )
            }
            Self::GridTooFine { grid, ppq } => {
                write!(f, "网格精度 {grid} 在 PPQ={ppq} 下小于 1 刻度，无法量化")
            }
            Self::InvalidSwingPercent { value } => {
                write!(
                    f,
                    "摇摆比例无效：{value}，必须为 {MIN_SWING_PERCENT}..={MAX_SWING_PERCENT} 的有限数值"
                )
            }
            Self::InvalidStrengthPercent { value } => {
                write!(
                    f,
                    "节奏量化强度无效：{value}，必须为 {MIN_STRENGTH_PERCENT}..={MAX_STRENGTH_PERCENT} 的有限数值"
                )
            }
            Self::InvalidVelocityStrengthPercent { value } => {
                write!(
                    f,
                    "力度模板强度无效：{value}，必须为 {MIN_STRENGTH_PERCENT}..={MAX_STRENGTH_PERCENT} 的有限数值"
                )
            }
            Self::EmptyTemplateName => write!(f, "律动模板名称不能为空"),
            Self::TemplateNameTooLong { length, max } => {
                write!(f, "律动模板名称过长：{length} 字符，最大允许 {max} 字符")
            }
            Self::InvalidActiveSteps { steps, max } => {
                write!(f, "律动模板有效步数无效：{steps}，合法范围为 1..={max}")
            }
            Self::StepIndexOutOfRange { step, active_steps } => {
                write!(
                    f,
                    "步进索引超出有效范围：{step}，当前有效步数为 {active_steps}"
                )
            }
            Self::VelocityOffsetOutOfRange { step, offset } => {
                write!(
                    f,
                    "第 {step} 步力度偏移量超出范围：{offset}，合法范围为 {MIN_VELOCITY_OFFSET}..={MAX_VELOCITY_OFFSET}"
                )
            }
            Self::TimingOffsetOutOfRange { step, offset_ticks } => {
                write!(
                    f,
                    "第 {step} 步微偏移量超出范围：{offset_ticks} 刻度，合法范围为 -{MAX_MICRO_OFFSET_TICKS}..={MAX_MICRO_OFFSET_TICKS}"
                )
            }
            Self::InvalidMaxHistory { max_history, max } => {
                write!(f, "撤销历史上限无效：{max_history}，合法范围为 1..={max}")
            }
            Self::InvalidMidiPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 音高无效：{pitch}，合法范围为 0..={MAX_MIDI_PITCH}"
                )
            }
            Self::InvalidMidiDuration { note_id } => {
                write!(f, "音符 {note_id} 时值无效，必须大于或等于 1 刻度")
            }
            Self::InvalidMidiVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 力度无效：{velocity}，合法范围为 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::NumericOverflow => write!(f, "计算过程发生数值溢出"),
        }
    }
}

impl Error for GrooveQuantizeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveTemplate {
    pub name: String,
    pub active_steps: usize,
    pub velocity_offsets: [i16; TEMPLATE_STEP_COUNT],
    pub timing_offsets_ticks: [i32; TEMPLATE_STEP_COUNT],
}

impl Default for GrooveTemplate {
    fn default() -> Self {
        Self::straight()
    }
}

impl GrooveTemplate {
    pub fn straight() -> Self {
        Self {
            name: String::from("直拍标准"),
            active_steps: TEMPLATE_STEP_COUNT,
            velocity_offsets: [0; TEMPLATE_STEP_COUNT],
            timing_offsets_ticks: [0; TEMPLATE_STEP_COUNT],
        }
    }

    pub fn classic_swing_16th() -> Self {
        Self {
            name: String::from("十六分经典摇摆"),
            active_steps: TEMPLATE_STEP_COUNT,
            velocity_offsets: [
                16, -12, 4, -10, 12, -12, 4, -10, 14, -12, 4, -10, 12, -12, 6, -8,
            ],
            timing_offsets_ticks: [0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18],
        }
    }

    pub fn laid_back_pocket() -> Self {
        Self {
            name: String::from("后仰律动"),
            active_steps: TEMPLATE_STEP_COUNT,
            velocity_offsets: [
                10, -8, -4, -10, 14, -8, -2, -12, 10, -8, -4, -10, 14, -8, 0, -10,
            ],
            timing_offsets_ticks: [0, 6, 10, 14, 12, 6, 10, 14, 0, 6, 10, 14, 12, 6, 10, 14],
        }
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeError> {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            return Err(GrooveQuantizeError::EmptyTemplateName);
        }
        let char_len = self.name.chars().count();
        if char_len > MAX_TEMPLATE_NAME_CHARS {
            return Err(GrooveQuantizeError::TemplateNameTooLong {
                length: char_len,
                max: MAX_TEMPLATE_NAME_CHARS,
            });
        }
        if self.active_steps == 0 || self.active_steps > TEMPLATE_STEP_COUNT {
            return Err(GrooveQuantizeError::InvalidActiveSteps {
                steps: self.active_steps,
                max: TEMPLATE_STEP_COUNT,
            });
        }
        for (step, &offset) in self.velocity_offsets.iter().enumerate() {
            if !(MIN_VELOCITY_OFFSET..=MAX_VELOCITY_OFFSET).contains(&offset) {
                return Err(GrooveQuantizeError::VelocityOffsetOutOfRange { step, offset });
            }
        }
        for (step, &offset_ticks) in self.timing_offsets_ticks.iter().enumerate() {
            if !(-MAX_MICRO_OFFSET_TICKS..=MAX_MICRO_OFFSET_TICKS).contains(&offset_ticks) {
                return Err(GrooveQuantizeError::TimingOffsetOutOfRange { step, offset_ticks });
            }
        }
        Ok(())
    }

    pub fn velocity_offset_at(&self, step_index: usize) -> i16 {
        let idx = step_index % self.active_steps.max(1);
        self.velocity_offsets[idx]
    }

    pub fn timing_offset_at(&self, step_index: usize) -> i32 {
        let idx = step_index % self.active_steps.max(1);
        self.timing_offsets_ticks[idx]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveQuantizeState {
    pub grid: QuantizeGrid,
    pub swing_percent: f32,
    pub strength_percent: f32,
    pub velocity_strength_percent: f32,
    pub template: GrooveTemplate,
}

impl Default for GrooveQuantizeState {
    fn default() -> Self {
        Self {
            grid: QuantizeGrid::Sixteenth,
            swing_percent: 0.0,
            strength_percent: 100.0,
            velocity_strength_percent: 100.0,
            template: GrooveTemplate::straight(),
        }
    }
}

impl GrooveQuantizeState {
    pub fn validate(&self) -> Result<(), GrooveQuantizeError> {
        validate_percent_range(
            self.swing_percent,
            GrooveQuantizeError::InvalidSwingPercent {
                value: self.swing_percent,
            },
        )?;
        validate_percent_range(
            self.strength_percent,
            GrooveQuantizeError::InvalidStrengthPercent {
                value: self.strength_percent,
            },
        )?;
        validate_percent_range(
            self.velocity_strength_percent,
            GrooveQuantizeError::InvalidVelocityStrengthPercent {
                value: self.velocity_strength_percent,
            },
        )?;
        self.template.validate()
    }

    pub fn quantize_note(
        &self,
        note: &MidiNoteEvent,
        ppq: u32,
    ) -> Result<MidiNoteEvent, GrooveQuantizeError> {
        self.validate()?;
        note.validate()?;
        let grid_ticks = self.grid.ticks(ppq)?;
        let grid_ticks_f = f64::from(grid_ticks);
        let original_start = note.start_tick as f64;
        let nearest_index = (original_start / grid_ticks_f).round().max(0.0);
        let grid_index = nearest_index as u64;
        let snapped_tick = grid_index
            .checked_mul(u64::from(grid_ticks))
            .ok_or(GrooveQuantizeError::NumericOverflow)?;

        let swing_offset = if grid_index % 2 == 1 {
            grid_ticks_f * 0.5 * (f64::from(self.swing_percent) / 100.0)
        } else {
            0.0
        };

        let step_index = (grid_index as usize) % self.template.active_steps;
        let micro_offset = f64::from(self.template.timing_offset_at(step_index));
        let target_tick = ((snapped_tick as f64) + swing_offset + micro_offset).max(0.0);
        let strength = f64::from(self.strength_percent) / 100.0;
        let blended_start = (original_start + (target_tick - original_start) * strength)
            .round()
            .max(0.0);
        let new_start_tick = blended_start as u64;

        let velocity_offset = f64::from(self.template.velocity_offset_at(step_index));
        let velocity_strength = f64::from(self.velocity_strength_percent) / 100.0;
        let blended_velocity = (f64::from(note.velocity) + velocity_offset * velocity_strength)
            .round()
            .clamp(f64::from(MIN_MIDI_VELOCITY), f64::from(MAX_MIDI_VELOCITY));

        Ok(MidiNoteEvent {
            id: note.id,
            pitch: note.pitch,
            start_tick: new_start_tick,
            duration_ticks: note.duration_ticks,
            velocity: blended_velocity as u8,
        })
    }

    pub fn quantize_events(
        &self,
        events: &[MidiNoteEvent],
        ppq: u32,
    ) -> Result<Vec<MidiNoteEvent>, GrooveQuantizeError> {
        self.validate()?;
        let _ = self.grid.ticks(ppq)?;
        let mut output = Vec::with_capacity(events.len());
        for note in events {
            output.push(self.quantize_note(note, ppq)?);
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), GrooveQuantizeError> {
        if self.pitch > MAX_MIDI_PITCH {
            return Err(GrooveQuantizeError::InvalidMidiPitch {
                note_id: self.id,
                pitch: self.pitch,
            });
        }
        if self.duration_ticks == 0 {
            return Err(GrooveQuantizeError::InvalidMidiDuration { note_id: self.id });
        }
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(GrooveQuantizeError::InvalidMidiVelocity {
                note_id: self.id,
                velocity: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GrooveQuantizeCommand {
    SetGrid(QuantizeGrid),
    SetSwingPercent(f32),
    SetStrengthPercent(f32),
    SetVelocityStrengthPercent(f32),
    SetTemplate(GrooveTemplate),
    SetActiveSteps(usize),
    SetStepVelocityOffset { step: usize, offset: i16 },
    SetStepTimingOffset { step: usize, offset_ticks: i32 },
    ResetTemplate,
}

#[derive(Debug, Clone)]
pub struct GrooveQuantizeSession {
    state: GrooveQuantizeState,
    undo_stack: Vec<GrooveQuantizeState>,
    redo_stack: Vec<GrooveQuantizeState>,
    max_history: usize,
    revision: u64,
}

impl GrooveQuantizeSession {
    pub fn new(
        initial_state: GrooveQuantizeState,
        max_history: usize,
    ) -> Result<Self, GrooveQuantizeError> {
        if max_history == 0 || max_history > MAX_HISTORY_LIMIT {
            return Err(GrooveQuantizeError::InvalidMaxHistory {
                max_history,
                max: MAX_HISTORY_LIMIT,
            });
        }
        initial_state.validate()?;
        Ok(Self {
            state: initial_state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history,
            revision: 0,
        })
    }

    pub fn with_default_history(
        initial_state: GrooveQuantizeState,
    ) -> Result<Self, GrooveQuantizeError> {
        Self::new(initial_state, DEFAULT_MAX_HISTORY)
    }

    pub fn state(&self) -> &GrooveQuantizeState {
        &self.state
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

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply(&mut self, command: GrooveQuantizeCommand) -> Result<bool, GrooveQuantizeError> {
        let mut candidate = self.state.clone();
        match command {
            GrooveQuantizeCommand::SetGrid(grid) => {
                candidate.grid = grid;
            }
            GrooveQuantizeCommand::SetSwingPercent(value) => {
                candidate.swing_percent = value;
            }
            GrooveQuantizeCommand::SetStrengthPercent(value) => {
                candidate.strength_percent = value;
            }
            GrooveQuantizeCommand::SetVelocityStrengthPercent(value) => {
                candidate.velocity_strength_percent = value;
            }
            GrooveQuantizeCommand::SetTemplate(template) => {
                candidate.template = template;
            }
            GrooveQuantizeCommand::SetActiveSteps(steps) => {
                candidate.template.active_steps = steps;
            }
            GrooveQuantizeCommand::SetStepVelocityOffset { step, offset } => {
                if step >= candidate.template.active_steps {
                    return Err(GrooveQuantizeError::StepIndexOutOfRange {
                        step,
                        active_steps: candidate.template.active_steps,
                    });
                }
                candidate.template.velocity_offsets[step] = offset;
            }
            GrooveQuantizeCommand::SetStepTimingOffset { step, offset_ticks } => {
                if step >= candidate.template.active_steps {
                    return Err(GrooveQuantizeError::StepIndexOutOfRange {
                        step,
                        active_steps: candidate.template.active_steps,
                    });
                }
                candidate.template.timing_offsets_ticks[step] = offset_ticks;
            }
            GrooveQuantizeCommand::ResetTemplate => {
                candidate.template = GrooveTemplate::straight();
            }
        }

        candidate.validate()?;
        if candidate == self.state {
            return Ok(false);
        }

        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(GrooveQuantizeError::NumericOverflow)?;
        let previous = std::mem::replace(&mut self.state, candidate);
        self.undo_stack.push(previous);
        if self.undo_stack.len() > self.max_history {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.revision = next_revision;
        Ok(true)
    }

    pub fn undo(&mut self) -> Result<bool, GrooveQuantizeError> {
        let Some(previous) = self.undo_stack.last().cloned() else {
            return Ok(false);
        };
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(GrooveQuantizeError::NumericOverflow)?;
        let current = std::mem::replace(&mut self.state, previous);
        self.undo_stack.pop();
        self.redo_stack.push(current);
        self.revision = next_revision;
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool, GrooveQuantizeError> {
        let Some(next_state) = self.redo_stack.last().cloned() else {
            return Ok(false);
        };
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(GrooveQuantizeError::NumericOverflow)?;
        let current = std::mem::replace(&mut self.state, next_state);
        self.redo_stack.pop();
        self.undo_stack.push(current);
        self.revision = next_revision;
        Ok(true)
    }

    pub fn quantize_events(
        &self,
        events: &[MidiNoteEvent],
        ppq: u32,
    ) -> Result<Vec<MidiNoteEvent>, GrooveQuantizeError> {
        self.state.quantize_events(events, ppq)
    }
}

pub fn validate_ppq(ppq: u32) -> Result<(), GrooveQuantizeError> {
    if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
        return Err(GrooveQuantizeError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_percent_range(value: f32, err: GrooveQuantizeError) -> Result<(), GrooveQuantizeError> {
    if !value.is_finite() || !(MIN_STRENGTH_PERCENT..=MAX_STRENGTH_PERCENT).contains(&value) {
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
