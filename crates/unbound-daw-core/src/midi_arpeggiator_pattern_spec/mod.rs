#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const PPQ_TICKS: u64 = 960;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_OCTAVE_SPAN: u8 = 1;
const MAX_OCTAVE_SPAN: u8 = 4;
const MIN_STEPS: usize = 1;
const MAX_STEPS: usize = 64;
const MIN_GATE_PERCENT: u16 = 5;
const MAX_GATE_PERCENT: u16 = 400;
const DEFAULT_GATE_PERCENT: u16 = 80;
const MIN_SWING_PERCENT: u8 = 50;
const MAX_SWING_PERCENT: u8 = 75;
const DEFAULT_SWING_PERCENT: u8 = 50;
const MAX_INPUT_NOTES: usize = 64;
const MIN_SEMITONE_SHIFT: i8 = -24;
const MAX_SEMITONE_SHIFT: i8 = 24;
const MIN_RATCHET_COUNT: u8 = 1;
const MAX_RATCHET_COUNT: u8 = 8;
const MAX_PROBABILITY_PERCENT: u8 = 100;
const SEMITONES_PER_OCTAVE: u8 = 12;
const DEFAULT_STEP_COUNT: usize = 16;
const DEFAULT_SEED: u64 = 0x5EED_A170_2027_0022;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArpeggiatorSpecError {
    EmptyInputNotes,
    TooManyInputNotes { count: usize, max: usize },
    InvalidMidiNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidOctaveSpan { span: u8 },
    InvalidStepCount { count: usize },
    InvalidStepIndex { index: usize, count: usize },
    InvalidStepDuration { ticks: u64 },
    InvalidGatePercent { gate_percent: u16 },
    InvalidSwingPercent { swing_percent: u8 },
    InvalidSemitoneShift { shift: i8 },
    InvalidRatchetCount { count: u8 },
    InvalidProbability { percent: u8 },
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    DuplicateStepLock { index: usize },
    TickOverflow,
}

impl fmt::Display for ArpeggiatorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInputNotes => write!(f, "输入音符列表不能为空"),
            Self::TooManyInputNotes { count, max } => {
                write!(f, "输入音符数量 {count} 超出上限 {max}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音高 {note}，合法范围为 0 到 127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的力度值 {velocity}，合法范围为 1 到 127")
            }
            Self::InvalidOctaveSpan { span } => {
                write!(f, "无效的八度跨度 {span}，合法范围为 1 到 4")
            }
            Self::InvalidStepCount { count } => {
                write!(f, "无效的步进数量 {count}，合法范围为 1 到 64")
            }
            Self::InvalidStepIndex { index, count } => {
                write!(f, "步进索引 {index} 越界，当前总步数为 {count}")
            }
            Self::InvalidStepDuration { ticks } => {
                write!(f, "无效的步进时值 {ticks} ticks，必须大于 0")
            }
            Self::InvalidGatePercent { gate_percent } => {
                write!(f, "无效的门长百分比 {gate_percent}%，合法范围为 5% 到 400%")
            }
            Self::InvalidSwingPercent { swing_percent } => {
                write!(f, "无效的摇摆比例 {swing_percent}%，合法范围为 50% 到 75%")
            }
            Self::InvalidSemitoneShift { shift } => {
                write!(f, "无效的半音偏移 {shift}，合法范围为 -24 到 24")
            }
            Self::InvalidRatchetCount { count } => {
                write!(f, "无效的步进重复次数 {count}，合法范围为 1 到 8")
            }
            Self::InvalidProbability { percent } => {
                write!(f, "无效的触发概率 {percent}%，合法范围为 0% 到 100%")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效的时间区间：起点 {start_tick} 必须小于终点 {end_tick}"
                )
            }
            Self::DuplicateStepLock { index } => {
                write!(f, "步进索引 {index} 存在重复锁定配置")
            }
            Self::TickOverflow => write!(f, "时间轴刻度计算发生整数溢出"),
        }
    }
}

impl Error for ArpeggiatorSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpDirection {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    Random,
    Chord,
}

impl ArpDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "上行",
            Self::Down => "下行",
            Self::UpDownInclusive => "往返（含端点）",
            Self::UpDownExclusive => "往返（不含端点）",
            Self::Random => "随机",
            Self::Chord => "和弦",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArpRateDivision {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl ArpRateDivision {
    pub fn ticks_at_ppq960(self) -> u64 {
        match self {
            Self::Quarter => PPQ_TICKS,
            Self::Eighth => PPQ_TICKS / 2,
            Self::EighthTriplet => PPQ_TICKS / 3,
            Self::Sixteenth => PPQ_TICKS / 4,
            Self::SixteenthTriplet => PPQ_TICKS / 6,
            Self::ThirtySecond => PPQ_TICKS / 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpInputNote {
    pub pitch: u8,
    pub velocity: u8,
}

impl ArpInputNote {
    pub fn new(pitch: u8, velocity: u8) -> Result<Self, ArpeggiatorSpecError> {
        if pitch > MAX_MIDI_NOTE {
            return Err(ArpeggiatorSpecError::InvalidMidiNote { note: pitch });
        }
        if velocity == 0 || velocity > MAX_MIDI_VELOCITY {
            return Err(ArpeggiatorSpecError::InvalidVelocity { velocity });
        }
        Ok(Self { pitch, velocity })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepLockMode {
    Normal,
    Tie,
    Rest,
    Accent { velocity: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpStepLock {
    pub step_index: usize,
    pub mode: StepLockMode,
    pub gate_percent: Option<u16>,
    pub semitone_shift: i8,
    pub ratchet: u8,
    pub probability_percent: u8,
    pub velocity_override: Option<u8>,
}

impl ArpStepLock {
    pub fn normal(step_index: usize) -> Self {
        Self {
            step_index,
            mode: StepLockMode::Normal,
            gate_percent: None,
            semitone_shift: 0,
            ratchet: MIN_RATCHET_COUNT,
            probability_percent: MAX_PROBABILITY_PERCENT,
            velocity_override: None,
        }
    }

    pub fn validate(&self, step_count: usize) -> Result<(), ArpeggiatorSpecError> {
        if self.step_index >= step_count {
            return Err(ArpeggiatorSpecError::InvalidStepIndex {
                index: self.step_index,
                count: step_count,
            });
        }
        if let StepLockMode::Accent { velocity } = self.mode
            && (velocity == 0 || velocity > MAX_MIDI_VELOCITY)
        {
            return Err(ArpeggiatorSpecError::InvalidVelocity { velocity });
        }
        if let Some(gate_percent) = self.gate_percent {
            validate_gate_percent(gate_percent)?;
        }
        if self.semitone_shift < MIN_SEMITONE_SHIFT || self.semitone_shift > MAX_SEMITONE_SHIFT {
            return Err(ArpeggiatorSpecError::InvalidSemitoneShift {
                shift: self.semitone_shift,
            });
        }
        if self.ratchet < MIN_RATCHET_COUNT || self.ratchet > MAX_RATCHET_COUNT {
            return Err(ArpeggiatorSpecError::InvalidRatchetCount {
                count: self.ratchet,
            });
        }
        if self.probability_percent > MAX_PROBABILITY_PERCENT {
            return Err(ArpeggiatorSpecError::InvalidProbability {
                percent: self.probability_percent,
            });
        }
        if let Some(velocity) = self.velocity_override
            && (velocity == 0 || velocity > MAX_MIDI_VELOCITY)
        {
            return Err(ArpeggiatorSpecError::InvalidVelocity { velocity });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpPatternConfig {
    pub direction: ArpDirection,
    pub octave_span: u8,
    pub step_count: usize,
    pub rate: ArpRateDivision,
    pub gate_percent: u16,
    pub swing_percent: u8,
    pub seed: u64,
    pub hold_sort_unique: bool,
    pub loop_steps: bool,
    pub step_locks: BTreeMap<usize, ArpStepLock>,
}

impl ArpPatternConfig {
    pub fn default_sixteenth_up() -> Self {
        Self {
            direction: ArpDirection::Up,
            octave_span: MIN_OCTAVE_SPAN,
            step_count: DEFAULT_STEP_COUNT,
            rate: ArpRateDivision::Sixteenth,
            gate_percent: DEFAULT_GATE_PERCENT,
            swing_percent: DEFAULT_SWING_PERCENT,
            seed: DEFAULT_SEED,
            hold_sort_unique: true,
            loop_steps: true,
            step_locks: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), ArpeggiatorSpecError> {
        if self.octave_span < MIN_OCTAVE_SPAN || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpeggiatorSpecError::InvalidOctaveSpan {
                span: self.octave_span,
            });
        }
        if self.step_count < MIN_STEPS || self.step_count > MAX_STEPS {
            return Err(ArpeggiatorSpecError::InvalidStepCount {
                count: self.step_count,
            });
        }
        let step_ticks = self.rate.ticks_at_ppq960();
        if step_ticks == 0 {
            return Err(ArpeggiatorSpecError::InvalidStepDuration { ticks: step_ticks });
        }
        validate_gate_percent(self.gate_percent)?;
        if self.swing_percent < MIN_SWING_PERCENT || self.swing_percent > MAX_SWING_PERCENT {
            return Err(ArpeggiatorSpecError::InvalidSwingPercent {
                swing_percent: self.swing_percent,
            });
        }
        for (key, lock) in &self.step_locks {
            if *key != lock.step_index {
                return Err(ArpeggiatorSpecError::DuplicateStepLock { index: *key });
            }
            lock.validate(self.step_count)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpEvent {
    pub step_index: usize,
    pub sub_index: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub tied: bool,
    pub probability_percent: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpSequencePlan {
    pub events: Vec<ArpEvent>,
    pub cycle_length_ticks: u64,
    pub active_step_count: usize,
    pub skipped_step_count: usize,
    pub chord_step_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArpEngineSpec {
    config: ArpPatternConfig,
}

impl ArpEngineSpec {
    pub fn ppq() -> u64 {
        PPQ_TICKS
    }

    pub fn new(config: ArpPatternConfig) -> Result<Self, ArpeggiatorSpecError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn default_sixteenth_up() -> Self {
        Self {
            config: ArpPatternConfig::default_sixteenth_up(),
        }
    }

    pub fn config(&self) -> &ArpPatternConfig {
        &self.config
    }

    pub fn set_step_lock(&mut self, lock: ArpStepLock) -> Result<(), ArpeggiatorSpecError> {
        lock.validate(self.config.step_count)?;
        self.config.step_locks.insert(lock.step_index, lock);
        Ok(())
    }

    pub fn clear_step_lock(&mut self, step_index: usize) -> Result<(), ArpeggiatorSpecError> {
        if step_index >= self.config.step_count {
            return Err(ArpeggiatorSpecError::InvalidStepIndex {
                index: step_index,
                count: self.config.step_count,
            });
        }
        self.config.step_locks.remove(&step_index);
        Ok(())
    }

    pub fn build_pitch_pool(
        &self,
        notes: &[ArpInputNote],
    ) -> Result<Vec<ArpInputNote>, ArpeggiatorSpecError> {
        validate_input_notes(notes)?;
        let base_notes = normalize_input_notes(notes, self.config.hold_sort_unique);
        let mut pool = Vec::with_capacity(base_notes.len() * usize::from(self.config.octave_span));
        for octave in 0..self.config.octave_span {
            let offset = octave.saturating_mul(SEMITONES_PER_OCTAVE);
            for note in &base_notes {
                if let Some(transposed) = note.pitch.checked_add(offset)
                    && transposed <= MAX_MIDI_NOTE
                {
                    pool.push(ArpInputNote {
                        pitch: transposed,
                        velocity: note.velocity,
                    });
                }
            }
        }
        if pool.is_empty() {
            return Err(ArpeggiatorSpecError::EmptyInputNotes);
        }
        Ok(pool)
    }

    pub fn render_cycle(
        &self,
        notes: &[ArpInputNote],
        start_tick: u64,
    ) -> Result<ArpSequencePlan, ArpeggiatorSpecError> {
        self.render_cycle_indexed(notes, start_tick, 0)
    }

    pub fn render_range(
        &self,
        notes: &[ArpInputNote],
        start_tick: u64,
        end_tick: u64,
    ) -> Result<ArpSequencePlan, ArpeggiatorSpecError> {
        if start_tick >= end_tick {
            return Err(ArpeggiatorSpecError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let step_ticks = self.config.rate.ticks_at_ppq960();
        let cycle_length_ticks = step_ticks
            .checked_mul(self.config.step_count as u64)
            .ok_or(ArpeggiatorSpecError::TickOverflow)?;
        if cycle_length_ticks == 0 {
            return Err(ArpeggiatorSpecError::InvalidStepDuration { ticks: 0 });
        }

        let mut events = Vec::new();
        let mut active_step_count = 0usize;
        let mut skipped_step_count = 0usize;
        let mut chord_step_count = 0usize;
        let mut cursor = start_tick;
        let mut cycle_idx = 0u64;

        while cursor < end_tick {
            let cycle_plan = self.render_cycle_indexed(notes, cursor, cycle_idx)?;
            for mut event in cycle_plan.events {
                if event.start_tick >= end_tick {
                    continue;
                }
                let max_duration = end_tick.saturating_sub(event.start_tick);
                if event.duration_ticks > max_duration {
                    event.duration_ticks = max_duration;
                }
                if event.duration_ticks > 0 {
                    events.push(event);
                }
            }
            active_step_count = active_step_count.saturating_add(cycle_plan.active_step_count);
            skipped_step_count = skipped_step_count.saturating_add(cycle_plan.skipped_step_count);
            chord_step_count = chord_step_count.saturating_add(cycle_plan.chord_step_count);
            if !self.config.loop_steps {
                break;
            }
            cursor = cursor
                .checked_add(cycle_length_ticks)
                .ok_or(ArpeggiatorSpecError::TickOverflow)?;
            cycle_idx = cycle_idx.saturating_add(1);
        }

        Ok(ArpSequencePlan {
            events,
            cycle_length_ticks,
            active_step_count,
            skipped_step_count,
            chord_step_count,
        })
    }

    fn render_cycle_indexed(
        &self,
        notes: &[ArpInputNote],
        cycle_start_tick: u64,
        cycle_idx: u64,
    ) -> Result<ArpSequencePlan, ArpeggiatorSpecError> {
        let pool = self.build_pitch_pool(notes)?;
        let step_ticks = self.config.rate.ticks_at_ppq960();
        let cycle_length_ticks = step_ticks
            .checked_mul(self.config.step_count as u64)
            .ok_or(ArpeggiatorSpecError::TickOverflow)?;
        let ordered_indices = build_direction_indices(
            self.config.direction,
            pool.len(),
            self.config.step_count,
            self.config.seed,
            cycle_idx,
        );

        let mut events: Vec<ArpEvent> = Vec::new();
        let mut last_step_event_range: Option<(usize, usize)> = None;
        let mut active_step_count = 0usize;
        let mut skipped_step_count = 0usize;
        let mut chord_step_count = 0usize;

        for step_index in 0..self.config.step_count {
            let step_start_tick = compute_step_start_tick(
                cycle_start_tick,
                step_index,
                step_ticks,
                self.config.swing_percent,
            )?;
            let lock = self.config.step_locks.get(&step_index).copied();
            let mode = lock.map_or(StepLockMode::Normal, |item| item.mode);
            let probability_percent =
                lock.map_or(MAX_PROBABILITY_PERCENT, |item| item.probability_percent);

            if matches!(mode, StepLockMode::Rest) {
                skipped_step_count = skipped_step_count.saturating_add(1);
                last_step_event_range = None;
                continue;
            }

            if matches!(mode, StepLockMode::Tie) {
                if let Some((start_idx, end_idx)) = last_step_event_range {
                    for event in &mut events[start_idx..end_idx] {
                        let extended_end = step_start_tick
                            .checked_add(step_ticks)
                            .ok_or(ArpeggiatorSpecError::TickOverflow)?;
                        let next_duration = extended_end.saturating_sub(event.start_tick);
                        event.duration_ticks = next_duration.max(event.duration_ticks);
                        event.tied = true;
                    }
                    active_step_count = active_step_count.saturating_add(1);
                } else {
                    skipped_step_count = skipped_step_count.saturating_add(1);
                }
                continue;
            }

            if probability_percent < MAX_PROBABILITY_PERCENT {
                let roll = probability_roll(self.config.seed, cycle_idx, step_index);
                if roll >= probability_percent {
                    skipped_step_count = skipped_step_count.saturating_add(1);
                    last_step_event_range = None;
                    continue;
                }
            }

            let gate_percent = lock
                .and_then(|item| item.gate_percent)
                .unwrap_or(self.config.gate_percent);
            let semitone_shift = lock.map_or(0, |item| item.semitone_shift);
            let ratchet = lock.map_or(MIN_RATCHET_COUNT, |item| item.ratchet);
            let velocity_override = lock.and_then(|item| item.velocity_override);

            let range_start = events.len();
            let sub_step_ticks = (step_ticks / u64::from(ratchet)).max(1);
            let gate_duration = compute_gate_duration(sub_step_ticks, gate_percent);

            for sub_index in 0..ratchet {
                let sub_offset = u64::from(sub_index)
                    .checked_mul(sub_step_ticks)
                    .ok_or(ArpeggiatorSpecError::TickOverflow)?;
                let event_start = step_start_tick
                    .checked_add(sub_offset)
                    .ok_or(ArpeggiatorSpecError::TickOverflow)?;

                if matches!(self.config.direction, ArpDirection::Chord) {
                    if sub_index == 0 {
                        chord_step_count = chord_step_count.saturating_add(1);
                    }
                    for note in &pool {
                        events.push(build_event(
                            step_index,
                            sub_index,
                            event_start,
                            gate_duration,
                            *note,
                            mode,
                            semitone_shift,
                            velocity_override,
                            probability_percent,
                        ));
                    }
                } else {
                    let pool_idx =
                        ordered_indices.get(step_index).copied().unwrap_or(0) % pool.len();
                    if let Some(note) = pool.get(pool_idx).copied() {
                        events.push(build_event(
                            step_index,
                            sub_index,
                            event_start,
                            gate_duration,
                            note,
                            mode,
                            semitone_shift,
                            velocity_override,
                            probability_percent,
                        ));
                    }
                }
            }

            let range_end = events.len();
            if range_end > range_start {
                last_step_event_range = Some((range_start, range_end));
                active_step_count = active_step_count.saturating_add(1);
            } else {
                last_step_event_range = None;
                skipped_step_count = skipped_step_count.saturating_add(1);
            }
        }

        Ok(ArpSequencePlan {
            events,
            cycle_length_ticks,
            active_step_count,
            skipped_step_count,
            chord_step_count,
        })
    }
}

fn validate_gate_percent(gate_percent: u16) -> Result<(), ArpeggiatorSpecError> {
    if !(MIN_GATE_PERCENT..=MAX_GATE_PERCENT).contains(&gate_percent) {
        return Err(ArpeggiatorSpecError::InvalidGatePercent { gate_percent });
    }
    Ok(())
}

fn validate_input_notes(notes: &[ArpInputNote]) -> Result<(), ArpeggiatorSpecError> {
    if notes.is_empty() {
        return Err(ArpeggiatorSpecError::EmptyInputNotes);
    }
    if notes.len() > MAX_INPUT_NOTES {
        return Err(ArpeggiatorSpecError::TooManyInputNotes {
            count: notes.len(),
            max: MAX_INPUT_NOTES,
        });
    }
    for note in notes {
        if note.pitch > MAX_MIDI_NOTE {
            return Err(ArpeggiatorSpecError::InvalidMidiNote { note: note.pitch });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(ArpeggiatorSpecError::InvalidVelocity {
                velocity: note.velocity,
            });
        }
    }
    Ok(())
}

fn normalize_input_notes(notes: &[ArpInputNote], sort_unique: bool) -> Vec<ArpInputNote> {
    if !sort_unique {
        return notes.to_vec();
    }
    let mut map: BTreeMap<u8, u8> = BTreeMap::new();
    for note in notes {
        let entry = map.entry(note.pitch).or_insert(note.velocity);
        if note.velocity > *entry {
            *entry = note.velocity;
        }
    }
    map.into_iter()
        .map(|(pitch, velocity)| ArpInputNote { pitch, velocity })
        .collect()
}

fn build_direction_indices(
    direction: ArpDirection,
    pool_len: usize,
    step_count: usize,
    seed: u64,
    cycle_idx: u64,
) -> Vec<usize> {
    if pool_len == 0 || step_count == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(step_count);
    match direction {
        ArpDirection::Up | ArpDirection::Chord => {
            for step in 0..step_count {
                out.push(step % pool_len);
            }
        }
        ArpDirection::Down => {
            for step in 0..step_count {
                let rev = step % pool_len;
                out.push(pool_len - 1 - rev);
            }
        }
        ArpDirection::UpDownInclusive => {
            if pool_len == 1 {
                out.resize(step_count, 0);
            } else {
                let period = pool_len * 2;
                for step in 0..step_count {
                    let pos = step % period;
                    if pos < pool_len {
                        out.push(pos);
                    } else {
                        out.push(period - 1 - pos);
                    }
                }
            }
        }
        ArpDirection::UpDownExclusive => {
            if pool_len <= 1 {
                out.resize(step_count, 0);
            } else {
                let period = (pool_len - 1) * 2;
                for step in 0..step_count {
                    let pos = step % period;
                    if pos < pool_len {
                        out.push(pos);
                    } else {
                        out.push(period - pos);
                    }
                }
            }
        }
        ArpDirection::Random => {
            for step in 0..step_count {
                let hash = splitmix64(
                    seed ^ cycle_idx.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (step as u64),
                );
                out.push((hash as usize) % pool_len);
            }
        }
    }
    out
}

fn compute_step_start_tick(
    cycle_start_tick: u64,
    step_index: usize,
    step_ticks: u64,
    swing_percent: u8,
) -> Result<u64, ArpeggiatorSpecError> {
    let base_offset = (step_index as u64)
        .checked_mul(step_ticks)
        .ok_or(ArpeggiatorSpecError::TickOverflow)?;
    let swing_offset = if step_index % 2 == 1 && swing_percent > MIN_SWING_PERCENT {
        let extra = u128::from(swing_percent - MIN_SWING_PERCENT);
        let pair_ticks = u128::from(step_ticks) * 2;
        ((pair_ticks * extra) / 100) as u64
    } else {
        0
    };
    cycle_start_tick
        .checked_add(base_offset)
        .and_then(|v| v.checked_add(swing_offset))
        .ok_or(ArpeggiatorSpecError::TickOverflow)
}

fn compute_gate_duration(step_ticks: u64, gate_percent: u16) -> u64 {
    let scaled = (u128::from(step_ticks) * u128::from(gate_percent) + 50) / 100;
    (scaled as u64).max(1)
}

fn build_event(
    step_index: usize,
    sub_index: u8,
    start_tick: u64,
    duration_ticks: u64,
    note: ArpInputNote,
    mode: StepLockMode,
    semitone_shift: i8,
    velocity_override: Option<u8>,
    probability_percent: u8,
) -> ArpEvent {
    let shifted = i16::from(note.pitch) + i16::from(semitone_shift);
    let pitch = shifted.clamp(0, i16::from(MAX_MIDI_NOTE)) as u8;
    let base_velocity = match mode {
        StepLockMode::Accent { velocity } => velocity,
        _ => note.velocity,
    };
    let velocity = velocity_override.unwrap_or(base_velocity);
    ArpEvent {
        step_index,
        sub_index,
        start_tick,
        duration_ticks,
        pitch,
        velocity,
        tied: false,
        probability_percent,
    }
}

fn probability_roll(seed: u64, cycle_idx: u64, step_index: usize) -> u8 {
    let mixed = splitmix64(
        seed ^ 0xA5A5_5A5A_C3C3_3C3C
            ^ cycle_idx.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ (step_index as u64),
    );
    (mixed % 100) as u8
}

fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = value;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
