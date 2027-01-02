use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_RATCHET_COUNT: u8 = 16;
const MAX_OCTAVE_SPAN: u8 = 5;
const MAX_SWING_RATIO: f64 = 0.75;
const MAX_STEP_OVERRIDES: usize = 256;
const MAX_VELOCITY_DECAY: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArpSpecError {
    InvalidNoteNumber(u8),
    InvalidVelocity(u8),
    InvalidChannel(u8),
    InvalidStepTicks,
    InvalidRatchetCount(u8),
    InvalidGateRatio,
    InvalidOctaveSpan(u8),
    InvalidSwingRatio,
    InvalidVelocityDecay,
    InvalidVelocityBounds,
    InvalidStepOverridesLimit(usize),
    InvalidTimeRange { start_tick: u64, end_tick: u64 },
    StepTicksTooShortForRatchet { step_ticks: u64, ratchet_count: u8 },
    ArithmeticOverflow,
}

impl fmt::Display for ArpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNoteNumber(n) => {
                write!(f, "MIDI 音符号超出有效范围 0..=127: {n}")
            }
            Self::InvalidVelocity(v) => {
                write!(f, "MIDI 力度超出有效范围 1..=127: {v}")
            }
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道超出有效范围 0..=15: {ch}")
            }
            Self::InvalidStepTicks => write!(f, "步长 Tick 数必须大于 0"),
            Self::InvalidRatchetCount(r) => {
                write!(f, "棘轮连击次数超出有效范围 1..={MAX_RATCHET_COUNT}: {r}")
            }
            Self::InvalidGateRatio => {
                write!(f, "门限占空比必须为有限浮点数且位于 (0.0, 1.0] 区间内")
            }
            Self::InvalidOctaveSpan(o) => {
                write!(f, "八度跨距超出有效范围 1..={MAX_OCTAVE_SPAN}: {o}")
            }
            Self::InvalidSwingRatio => {
                write!(f, "摇摆比例必须为有限浮点数且位于 [0.0, 0.75] 区间内")
            }
            Self::InvalidVelocityDecay => {
                write!(
                    f,
                    "棘轮力度衰减系数必须为有限浮点数且位于 (0.0, 2.0] 区间内"
                )
            }
            Self::InvalidVelocityBounds => {
                write!(f, "力度上下限必须满足 1 <= 下限 <= 上限 <= 127")
            }
            Self::InvalidStepOverridesLimit(count) => {
                write!(f, "步进覆写表条目数超出上限 {MAX_STEP_OVERRIDES}: {count}")
            }
            Self::InvalidTimeRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "时间区间无效: 起始 {start_tick} 大于结束 {end_tick}")
            }
            Self::StepTicksTooShortForRatchet {
                step_ticks,
                ratchet_count,
            } => {
                write!(
                    f,
                    "步长 {step_ticks} Tick 过短，无法均分为 {ratchet_count} 次棘轮连击"
                )
            }
            Self::ArithmeticOverflow => write!(f, "音序时间或计数运算发生算术溢出"),
        }
    }
}

impl core::error::Error for ArpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpDirection {
    Up,
    Down,
    UpDownInclusive,
    UpDownExclusive,
    DownUpInclusive,
    DownUpExclusive,
    OrderPlayed,
    Converge,
    Diverge,
    RandomDeterministic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OctaveMode {
    Sequential,
    Interleaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RatchetCurve {
    Flat,
    RampDown,
    RampUp,
    AlternatingAccent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchMode {
    Off,
    Hold,
    Additive,
    MomentaryLatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceRetriggerPolicy {
    RestartOnFirstNote,
    PreservePhase,
    QuantizeToStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpEventKind {
    NoteOff,
    NoteOn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldNote {
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub pressed_order: u64,
    pub pressed_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepOverride {
    pub skip: bool,
    pub accent_delta: i8,
    pub gate_multiplier: f64,
    pub ratchet_count: Option<u8>,
    pub ratchet_curve: Option<RatchetCurve>,
    pub tie_to_next: bool,
}

impl Default for StepOverride {
    fn default() -> Self {
        Self {
            skip: false,
            accent_delta: 0,
            gate_multiplier: 1.0,
            ratchet_count: None,
            ratchet_curve: None,
            tie_to_next: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpConfig {
    pub direction: ArpDirection,
    pub octave_span: u8,
    pub octave_mode: OctaveMode,
    pub step_ticks: u64,
    pub default_gate_ratio: f64,
    pub default_ratchet_count: u8,
    pub default_ratchet_curve: RatchetCurve,
    pub ratchet_velocity_decay: f64,
    pub ratchet_gate_ratio: f64,
    pub swing_ratio: f64,
    pub latch_mode: LatchMode,
    pub retrigger_policy: VoiceRetriggerPolicy,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub seed: u64,
    pub step_overrides: BTreeMap<usize, StepOverride>,
}

impl Default for ArpConfig {
    fn default() -> Self {
        Self {
            direction: ArpDirection::Up,
            octave_span: 1,
            octave_mode: OctaveMode::Sequential,
            step_ticks: 120,
            default_gate_ratio: 0.75,
            default_ratchet_count: 1,
            default_ratchet_curve: RatchetCurve::Flat,
            ratchet_velocity_decay: 0.85,
            ratchet_gate_ratio: 0.8,
            swing_ratio: 0.0,
            latch_mode: LatchMode::Off,
            retrigger_policy: VoiceRetriggerPolicy::RestartOnFirstNote,
            velocity_floor: 1,
            velocity_ceiling: MAX_MIDI_NOTE,
            seed: 0x5EED_CAFE_1160_0001,
            step_overrides: BTreeMap::new(),
        }
    }
}

impl ArpConfig {
    pub fn validate(&self) -> Result<(), ArpSpecError> {
        if self.step_ticks == 0 {
            return Err(ArpSpecError::InvalidStepTicks);
        }
        if self.octave_span == 0 || self.octave_span > MAX_OCTAVE_SPAN {
            return Err(ArpSpecError::InvalidOctaveSpan(self.octave_span));
        }
        if self.default_ratchet_count == 0 || self.default_ratchet_count > MAX_RATCHET_COUNT {
            return Err(ArpSpecError::InvalidRatchetCount(
                self.default_ratchet_count,
            ));
        }
        if !self.default_gate_ratio.is_finite()
            || self.default_gate_ratio <= 0.0
            || self.default_gate_ratio > 1.0
        {
            return Err(ArpSpecError::InvalidGateRatio);
        }
        if !self.ratchet_gate_ratio.is_finite()
            || self.ratchet_gate_ratio <= 0.0
            || self.ratchet_gate_ratio > 1.0
        {
            return Err(ArpSpecError::InvalidGateRatio);
        }
        if !self.ratchet_velocity_decay.is_finite()
            || self.ratchet_velocity_decay <= 0.0
            || self.ratchet_velocity_decay > MAX_VELOCITY_DECAY
        {
            return Err(ArpSpecError::InvalidVelocityDecay);
        }
        if !self.swing_ratio.is_finite()
            || self.swing_ratio < 0.0
            || self.swing_ratio > MAX_SWING_RATIO
        {
            return Err(ArpSpecError::InvalidSwingRatio);
        }
        if self.velocity_floor == 0
            || self.velocity_ceiling > MAX_MIDI_NOTE
            || self.velocity_floor > self.velocity_ceiling
        {
            return Err(ArpSpecError::InvalidVelocityBounds);
        }
        if self.step_ticks < u64::from(self.default_ratchet_count) {
            return Err(ArpSpecError::StepTicksTooShortForRatchet {
                step_ticks: self.step_ticks,
                ratchet_count: self.default_ratchet_count,
            });
        }
        if self.step_overrides.len() > MAX_STEP_OVERRIDES {
            return Err(ArpSpecError::InvalidStepOverridesLimit(
                self.step_overrides.len(),
            ));
        }
        for ov in self.step_overrides.values() {
            if !ov.gate_multiplier.is_finite() || ov.gate_multiplier <= 0.0 {
                return Err(ArpSpecError::InvalidGateRatio);
            }
            if let Some(r) = ov.ratchet_count {
                if r == 0 || r > MAX_RATCHET_COUNT {
                    return Err(ArpSpecError::InvalidRatchetCount(r));
                }
                if self.step_ticks < u64::from(r) {
                    return Err(ArpSpecError::StepTicksTooShortForRatchet {
                        step_ticks: self.step_ticks,
                        ratchet_count: r,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedStepNote {
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub octave_offset: u8,
    pub source_order: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledArpEvent {
    pub tick: u64,
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub kind: ArpEventKind,
    pub step_index: usize,
    pub ratchet_index: u8,
    pub ratchet_total: u8,
    pub octave_offset: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpSnapshot {
    pub active_notes: BTreeMap<u8, HeldNote>,
    pub latched_notes: BTreeMap<u8, HeldNote>,
    pub sounding_notes: BTreeSet<u8>,
    pub step_cursor: usize,
    pub cycle_count: u64,
    pub next_order: u64,
    pub rng_state: u64,
    pub last_step_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArpRenderMetrics {
    pub note_on_count: usize,
    pub note_off_count: usize,
    pub ratchet_subdivision_events: usize,
    pub min_note: Option<u8>,
    pub max_note: Option<u8>,
    pub min_velocity: Option<u8>,
    pub max_velocity: Option<u8>,
    pub unique_octaves: BTreeSet<u8>,
}

#[derive(Debug, Clone)]
pub struct ArpEngine {
    config: ArpConfig,
    active_notes: BTreeMap<u8, HeldNote>,
    latched_notes: BTreeMap<u8, HeldNote>,
    sounding_notes: BTreeSet<u8>,
    step_cursor: usize,
    cycle_count: u64,
    next_order: u64,
    rng_state: u64,
    last_step_tick: Option<u64>,
}

fn next_lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn validate_note_params(note: u8, velocity: u8, channel: u8) -> Result<(), ArpSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ArpSpecError::InvalidNoteNumber(note));
    }
    if velocity == 0 || velocity > MAX_MIDI_NOTE {
        return Err(ArpSpecError::InvalidVelocity(velocity));
    }
    if channel > MAX_MIDI_CHANNEL {
        return Err(ArpSpecError::InvalidChannel(channel));
    }
    Ok(())
}

fn clamp_velocity(raw: f64, floor: u8, ceiling: u8) -> u8 {
    let rounded = raw.round();
    if !rounded.is_finite() || rounded <= f64::from(floor) {
        return floor;
    }
    if rounded >= f64::from(ceiling) {
        return ceiling;
    }
    rounded as u8
}

fn ratchet_velocity(
    base_velocity: u8,
    accent_delta: i8,
    ratchet_index: u8,
    ratchet_total: u8,
    curve: RatchetCurve,
    decay: f64,
    floor: u8,
    ceiling: u8,
) -> u8 {
    let accented = i32::from(base_velocity) + i32::from(accent_delta);
    let base = accented.clamp(i32::from(floor), i32::from(ceiling)) as f64;
    let factor = match curve {
        RatchetCurve::Flat => 1.0,
        RatchetCurve::RampDown => decay.powi(i32::from(ratchet_index)),
        RatchetCurve::RampUp => {
            let reverse_idx = ratchet_total
                .saturating_sub(1)
                .saturating_sub(ratchet_index);
            decay.powi(i32::from(reverse_idx))
        }
        RatchetCurve::AlternatingAccent => {
            if ratchet_index % 2 == 0 {
                1.0
            } else {
                decay
            }
        }
    };
    clamp_velocity(base * factor, floor, ceiling)
}

fn order_base_notes(
    pool: &[HeldNote],
    direction: ArpDirection,
    rng_state: &mut u64,
) -> Vec<HeldNote> {
    if pool.is_empty() {
        return Vec::new();
    }
    let mut asc: Vec<HeldNote> = pool.to_vec();
    asc.sort_by_key(|item| (item.note, item.pressed_order));

    match direction {
        ArpDirection::Up => asc,
        ArpDirection::Down => {
            asc.reverse();
            asc
        }
        ArpDirection::UpDownInclusive => {
            if asc.len() <= 1 {
                return asc;
            }
            let mut out = asc.clone();
            let mut tail = asc;
            tail.reverse();
            out.extend(tail);
            out
        }
        ArpDirection::UpDownExclusive => {
            if asc.len() <= 2 {
                return asc;
            }
            let mut out = asc.clone();
            for item in asc.iter().skip(1).rev().skip(1) {
                out.push(item.clone());
            }
            out
        }
        ArpDirection::DownUpInclusive => {
            if asc.len() <= 1 {
                return asc;
            }
            let mut down = asc.clone();
            down.reverse();
            down.extend(asc);
            down
        }
        ArpDirection::DownUpExclusive => {
            if asc.len() <= 2 {
                let mut down = asc;
                down.reverse();
                return down;
            }
            let mut out = asc.clone();
            out.reverse();
            for item in asc.iter().skip(1).take(asc.len() - 2) {
                out.push(item.clone());
            }
            out
        }
        ArpDirection::OrderPlayed => {
            let mut by_order: Vec<HeldNote> = pool.to_vec();
            by_order.sort_by_key(|item| (item.pressed_order, item.note));
            by_order
        }
        ArpDirection::Converge => {
            let mut out = Vec::with_capacity(asc.len());
            let mut left = 0usize;
            let mut right = asc.len();
            let mut take_left = true;
            while left < right {
                if take_left {
                    if let Some(item) = asc.get(left) {
                        out.push(item.clone());
                    }
                    left += 1;
                } else {
                    right -= 1;
                    if let Some(item) = asc.get(right) {
                        out.push(item.clone());
                    }
                }
                take_left = !take_left;
            }
            out
        }
        ArpDirection::Diverge => {
            let mut out = Vec::with_capacity(asc.len());
            let mid = asc.len() / 2;
            let mut left = mid;
            let mut right = mid;
            if let Some(item) = asc.get(mid) {
                out.push(item.clone());
            }
            let mut step = 1usize;
            while out.len() < asc.len() {
                if left >= step {
                    let idx = left - step;
                    if let Some(item) = asc.get(idx) {
                        out.push(item.clone());
                    }
                }
                let ridx = right + step;
                if ridx < asc.len() {
                    if let Some(item) = asc.get(ridx) {
                        out.push(item.clone());
                    }
                }
                step += 1;
                if step > asc.len() {
                    break;
                }
            }
            left = mid;
            right = mid;
            let _ = (left, right);
            out
        }
        ArpDirection::RandomDeterministic => {
            let mut shuffled = asc;
            let len = shuffled.len();
            let mut i = len;
            while i > 1 {
                i -= 1;
                let j = (next_lcg(rng_state) as usize) % (i + 1);
                shuffled.swap(i, j);
            }
            shuffled
        }
    }
}

impl ArpEngine {
    pub fn new(config: ArpConfig) -> Result<Self, ArpSpecError> {
        config.validate()?;
        let seed = config.seed;
        Ok(Self {
            config,
            active_notes: BTreeMap::new(),
            latched_notes: BTreeMap::new(),
            sounding_notes: BTreeSet::new(),
            step_cursor: 0,
            cycle_count: 0,
            next_order: 0,
            rng_state: seed,
            last_step_tick: None,
        })
    }

    pub fn config(&self) -> &ArpConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: ArpConfig) -> Result<(), ArpSpecError> {
        config.validate()?;
        self.rng_state = config.seed;
        self.config = config;
        Ok(())
    }

    pub fn active_count(&self) -> usize {
        self.active_notes.len()
    }

    pub fn latched_count(&self) -> usize {
        self.latched_notes.len()
    }

    pub fn step_cursor(&self) -> usize {
        self.step_cursor
    }

    pub fn cycle_count(&self) -> u64 {
        self.cycle_count
    }

    pub fn reset_phase(&mut self) {
        self.step_cursor = 0;
        self.cycle_count = 0;
        self.rng_state = self.config.seed;
        self.last_step_tick = None;
    }

    pub fn note_on(
        &mut self,
        note: u8,
        velocity: u8,
        channel: u8,
        tick: u64,
    ) -> Result<(), ArpSpecError> {
        validate_note_params(note, velocity, channel)?;
        let was_empty = self.active_notes.is_empty();
        let order = self.next_order;
        self.next_order = self
            .next_order
            .checked_add(1)
            .ok_or(ArpSpecError::ArithmeticOverflow)?;
        let held = HeldNote {
            note,
            velocity,
            channel,
            pressed_order: order,
            pressed_tick: tick,
        };
        if was_empty && self.config.retrigger_policy == VoiceRetriggerPolicy::RestartOnFirstNote {
            self.step_cursor = 0;
        }
        match self.config.latch_mode {
            LatchMode::Off => {
                self.active_notes.insert(note, held);
            }
            LatchMode::Hold => {
                if was_empty {
                    self.latched_notes.clear();
                }
                self.active_notes.insert(note, held.clone());
                self.latched_notes.insert(note, held);
            }
            LatchMode::Additive => {
                self.active_notes.insert(note, held.clone());
                self.latched_notes.insert(note, held);
            }
            LatchMode::MomentaryLatch => {
                self.active_notes.insert(note, held.clone());
                self.latched_notes.insert(note, held);
            }
        }
        Ok(())
    }

    pub fn note_off(&mut self, note: u8, _tick: u64) -> Result<(), ArpSpecError> {
        if note > MAX_MIDI_NOTE {
            return Err(ArpSpecError::InvalidNoteNumber(note));
        }
        self.active_notes.remove(&note);
        if self.config.latch_mode == LatchMode::Off {
            self.latched_notes.remove(&note);
        }
        Ok(())
    }

    pub fn clear_latch_at(&mut self, tick: u64) -> Vec<ScheduledArpEvent> {
        self.latched_notes.clear();
        self.flush_sounding(tick)
    }

    pub fn flush_sounding(&mut self, tick: u64) -> Vec<ScheduledArpEvent> {
        let mut events = Vec::with_capacity(self.sounding_notes.len());
        let notes: Vec<u8> = self.sounding_notes.iter().copied().collect();
        self.sounding_notes.clear();
        for note in notes {
            events.push(ScheduledArpEvent {
                tick,
                note,
                velocity: 0,
                channel: 0,
                kind: ArpEventKind::NoteOff,
                step_index: self.step_cursor,
                ratchet_index: 0,
                ratchet_total: 1,
                octave_offset: 0,
            });
        }
        events
    }

    pub fn effective_pool(&self) -> Vec<HeldNote> {
        match self.config.latch_mode {
            LatchMode::Off => self.active_notes.values().cloned().collect(),
            LatchMode::Hold | LatchMode::Additive | LatchMode::MomentaryLatch => {
                if !self.latched_notes.is_empty() {
                    self.latched_notes.values().cloned().collect()
                } else {
                    self.active_notes.values().cloned().collect()
                }
            }
        }
    }

    pub fn expand_pattern(&self) -> Result<Vec<ExpandedStepNote>, ArpSpecError> {
        let pool = self.effective_pool();
        if pool.is_empty() {
            return Ok(Vec::new());
        }
        let mut local_rng = self.rng_state;
        let ordered = order_base_notes(&pool, self.config.direction, &mut local_rng);
        let mut out = Vec::with_capacity(ordered.len() * usize::from(self.config.octave_span));

        match self.config.octave_mode {
            OctaveMode::Sequential => {
                for oct in 0..self.config.octave_span {
                    let shift = u16::from(oct) * 12;
                    for item in &ordered {
                        let transposed = u16::from(item.note) + shift;
                        if transposed <= u16::from(MAX_MIDI_NOTE) {
                            out.push(ExpandedStepNote {
                                note: transposed as u8,
                                velocity: item.velocity,
                                channel: item.channel,
                                octave_offset: oct,
                                source_order: item.pressed_order,
                            });
                        }
                    }
                }
            }
            OctaveMode::Interleaved => {
                for item in &ordered {
                    for oct in 0..self.config.octave_span {
                        let transposed = u16::from(item.note) + u16::from(oct) * 12;
                        if transposed <= u16::from(MAX_MIDI_NOTE) {
                            out.push(ExpandedStepNote {
                                note: transposed as u8,
                                velocity: item.velocity,
                                channel: item.channel,
                                octave_offset: oct,
                                source_order: item.pressed_order,
                            });
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn step_once(&mut self, base_tick: u64) -> Result<Vec<ScheduledArpEvent>, ArpSpecError> {
        self.config.validate()?;
        let pattern = self.expand_pattern()?;
        if pattern.is_empty() {
            return Ok(Vec::new());
        }
        let pat_len = pattern.len();
        let idx = self.step_cursor % pat_len;
        let selected = match pattern.get(idx) {
            Some(item) => item.clone(),
            None => return Ok(Vec::new()),
        };

        let override_cfg = self
            .config
            .step_overrides
            .get(&idx)
            .cloned()
            .unwrap_or_default();

        let swing_offset = if self.step_cursor % 2 == 1 {
            (self.config.step_ticks as f64 * self.config.swing_ratio * 0.5).round() as u64
        } else {
            0
        };
        let step_start = base_tick
            .checked_add(swing_offset)
            .ok_or(ArpSpecError::ArithmeticOverflow)?;
        let step_end = step_start
            .checked_add(self.config.step_ticks)
            .ok_or(ArpSpecError::ArithmeticOverflow)?;

        let mut events = Vec::new();
        if !override_cfg.skip {
            let ratchet_count = override_cfg
                .ratchet_count
                .unwrap_or(self.config.default_ratchet_count);
            let curve = override_cfg
                .ratchet_curve
                .unwrap_or(self.config.default_ratchet_curve);
            let base_gate = if ratchet_count > 1 {
                self.config.ratchet_gate_ratio
            } else {
                self.config.default_gate_ratio
            };
            let effective_gate = (base_gate * override_cfg.gate_multiplier).clamp(0.01, 1.0);
            let total_ratchets = u64::from(ratchet_count);
            let base_sub_len = self.config.step_ticks / total_ratchets;
            let remainder = self.config.step_ticks % total_ratchets;
            let mut sub_cursor = step_start;

            for r in 0..ratchet_count {
                let extra = if u64::from(r) < remainder { 1 } else { 0 };
                let sub_len = base_sub_len + extra;
                let sub_start = sub_cursor;
                let sub_end = sub_start
                    .checked_add(sub_len)
                    .ok_or(ArpSpecError::ArithmeticOverflow)?;
                sub_cursor = sub_end;

                let is_last_sub = r + 1 == ratchet_count;
                let gate_len = if override_cfg.tie_to_next && is_last_sub {
                    sub_len
                } else {
                    ((sub_len as f64) * effective_gate).round().max(1.0) as u64
                };
                let off_tick = sub_start
                    .checked_add(gate_len)
                    .ok_or(ArpSpecError::ArithmeticOverflow)?
                    .min(step_end);
                let vel = ratchet_velocity(
                    selected.velocity,
                    override_cfg.accent_delta,
                    r,
                    ratchet_count,
                    curve,
                    self.config.ratchet_velocity_decay,
                    self.config.velocity_floor,
                    self.config.velocity_ceiling,
                );

                events.push(ScheduledArpEvent {
                    tick: sub_start,
                    note: selected.note,
                    velocity: vel,
                    channel: selected.channel,
                    kind: ArpEventKind::NoteOn,
                    step_index: idx,
                    ratchet_index: r,
                    ratchet_total: ratchet_count,
                    octave_offset: selected.octave_offset,
                });
                events.push(ScheduledArpEvent {
                    tick: off_tick,
                    note: selected.note,
                    velocity: 0,
                    channel: selected.channel,
                    kind: ArpEventKind::NoteOff,
                    step_index: idx,
                    ratchet_index: r,
                    ratchet_total: ratchet_count,
                    octave_offset: selected.octave_offset,
                });
                self.sounding_notes.insert(selected.note);
            }
        }

        self.last_step_tick = Some(step_start);
        self.step_cursor = self
            .step_cursor
            .checked_add(1)
            .ok_or(ArpSpecError::ArithmeticOverflow)?;
        if self.step_cursor % pat_len == 0 {
            self.cycle_count = self
                .cycle_count
                .checked_add(1)
                .ok_or(ArpSpecError::ArithmeticOverflow)?;
            if self.config.direction == ArpDirection::RandomDeterministic {
                let _ = next_lcg(&mut self.rng_state);
            }
        }

        events.sort_by_key(|ev| (ev.tick, ev.kind, ev.note, ev.ratchet_index));
        Ok(events)
    }

    pub fn step_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<ScheduledArpEvent>, ArpSpecError> {
        if end_tick < start_tick {
            return Err(ArpSpecError::InvalidTimeRange {
                start_tick,
                end_tick,
            });
        }
        self.config.validate()?;
        let mut events = Vec::new();
        let mut tick = start_tick;
        while tick < end_tick {
            let step_events = self.step_once(tick)?;
            events.extend(step_events);
            tick = tick
                .checked_add(self.config.step_ticks)
                .ok_or(ArpSpecError::ArithmeticOverflow)?;
        }
        events.sort_by_key(|ev| (ev.tick, ev.kind, ev.note, ev.ratchet_index));
        Ok(events)
    }

    pub fn snapshot(&self) -> ArpSnapshot {
        ArpSnapshot {
            active_notes: self.active_notes.clone(),
            latched_notes: self.latched_notes.clone(),
            sounding_notes: self.sounding_notes.clone(),
            step_cursor: self.step_cursor,
            cycle_count: self.cycle_count,
            next_order: self.next_order,
            rng_state: self.rng_state,
            last_step_tick: self.last_step_tick,
        }
    }

    pub fn restore(&mut self, snapshot: ArpSnapshot) {
        self.active_notes = snapshot.active_notes;
        self.latched_notes = snapshot.latched_notes;
        self.sounding_notes = snapshot.sounding_notes;
        self.step_cursor = snapshot.step_cursor;
        self.cycle_count = snapshot.cycle_count;
        self.next_order = snapshot.next_order;
        self.rng_state = snapshot.rng_state;
        self.last_step_tick = snapshot.last_step_tick;
    }

    pub fn render_summary_metrics(&self, events: &[ScheduledArpEvent]) -> ArpRenderMetrics {
        let mut note_on_count = 0usize;
        let mut note_off_count = 0usize;
        let mut ratchet_subdivision_events = 0usize;
        let mut min_note: Option<u8> = None;
        let mut max_note: Option<u8> = None;
        let mut min_velocity: Option<u8> = None;
        let mut max_velocity: Option<u8> = None;
        let mut unique_octaves = BTreeSet::new();

        for ev in events {
            match ev.kind {
                ArpEventKind::NoteOn => {
                    note_on_count += 1;
                    if ev.ratchet_total > 1 {
                        ratchet_subdivision_events += 1;
                    }
                    min_note = Some(min_note.map_or(ev.note, |m| m.min(ev.note)));
                    max_note = Some(max_note.map_or(ev.note, |m| m.max(ev.note)));
                    min_velocity = Some(min_velocity.map_or(ev.velocity, |m| m.min(ev.velocity)));
                    max_velocity = Some(max_velocity.map_or(ev.velocity, |m| m.max(ev.velocity)));
                    unique_octaves.insert(ev.octave_offset);
                }
                ArpEventKind::NoteOff => {
                    note_off_count += 1;
                }
            }
        }

        ArpRenderMetrics {
            note_on_count,
            note_off_count,
            ratchet_subdivision_events,
            min_note,
            max_note,
            min_velocity,
            max_velocity,
            unique_octaves,
        }
    }
}

#[cfg(test)]
mod tests;
