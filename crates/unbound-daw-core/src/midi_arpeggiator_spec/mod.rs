use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

pub const ARP_PPQ: u64 = 960;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MIN_MIDI_VELOCITY: u8 = 1;
pub const MAX_MIDI_VELOCITY: u8 = 127;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MIN_OCTAVES: u8 = 1;
pub const MAX_OCTAVES: u8 = 4;
pub const MIN_GATE_RATIO_PERMILLE: u16 = 1;
pub const MAX_GATE_RATIO_PERMILLE: u16 = 1000;
pub const MIN_RATCHET_COUNT: u8 = 1;
pub const MAX_RATCHET_COUNT: u8 = 8;
pub const MIN_SWING_PERMILLE: u16 = 500;
pub const MAX_SWING_PERMILLE: u16 = 750;
pub const MAX_TOTAL_STEPS: usize = 4096;
pub const MAX_INPUT_NOTES: usize = 64;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
    Converge,
    Diverge,
    Random,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArpRate {
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
    SixtyFourth,
}

impl ArpRate {
    pub const fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => ARP_PPQ,
            Self::Eighth => ARP_PPQ / 2,
            Self::EighthTriplet => ARP_PPQ / 3,
            Self::Sixteenth => ARP_PPQ / 4,
            Self::SixteenthTriplet => ARP_PPQ / 6,
            Self::ThirtySecond => ARP_PPQ / 8,
            Self::ThirtySecondTriplet => ARP_PPQ / 12,
            Self::SixtyFourth => ARP_PPQ / 16,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpInputNote {
    pub note: u8,
    pub velocity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpConfig {
    pub mode: ArpMode,
    pub rate: ArpRate,
    pub octaves: u8,
    pub gate_ratio_permille: u16,
    pub ratchet_count: u8,
    pub ratchet_velocity_decay_permille: u16,
    pub swing_permille: u16,
    pub channel: u8,
    pub seed: u64,
    pub start_tick: u64,
    pub total_steps: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArpNoteEvent {
    pub step_index: usize,
    pub sub_index: u8,
    pub note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArpError {
    EmptyInputNotes,
    TooManyInputNotes { actual: usize, max: usize },
    InvalidMidiNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidChannel { channel: u8 },
    InvalidOctaves { octaves: u8 },
    InvalidGateRatio { permille: u16 },
    InvalidRatchetCount { count: u8 },
    InvalidRatchetDecay { permille: u16 },
    InvalidSwingRatio { permille: u16 },
    InvalidTotalSteps { steps: usize, max: usize },
    StepDurationTooShortForRatchet { step_ticks: u64, ratchet_count: u8 },
    NoValidExpandedNotes,
    TickOverflow { base_tick: u64, delta_tick: u64 },
}

impl fmt::Display for ArpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInputNotes => write!(f, "输入音符列表不能为空"),
            Self::TooManyInputNotes { actual, max } => {
                write!(f, "输入音符数量 {actual} 超出上限 {max}")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音高 {note} 超出有效范围 0..={MAX_MIDI_NOTE}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "音符力度 {velocity} 超出有效范围 {MIN_MIDI_VELOCITY}..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道 {channel} 超出有效范围 0..={MAX_MIDI_CHANNEL}")
            }
            Self::InvalidOctaves { octaves } => {
                write!(
                    f,
                    "八度跨度 {octaves} 超出有效范围 {MIN_OCTAVES}..={MAX_OCTAVES}"
                )
            }
            Self::InvalidGateRatio { permille } => {
                write!(
                    f,
                    "门限比例千分比 {permille} 超出有效范围 {MIN_GATE_RATIO_PERMILLE}..={MAX_GATE_RATIO_PERMILLE}"
                )
            }
            Self::InvalidRatchetCount { count } => {
                write!(
                    f,
                    "连击棘轮次数 {count} 超出有效范围 {MIN_RATCHET_COUNT}..={MAX_RATCHET_COUNT}"
                )
            }
            Self::InvalidRatchetDecay { permille } => {
                write!(f, "棘轮力度衰减千分比 {permille} 超出有效范围 0..=1000")
            }
            Self::InvalidSwingRatio { permille } => {
                write!(
                    f,
                    "摇摆比例千分比 {permille} 超出有效范围 {MIN_SWING_PERMILLE}..={MAX_SWING_PERMILLE}"
                )
            }
            Self::InvalidTotalSteps { steps, max } => {
                write!(f, "总步数 {steps} 超出有效范围 1..={max}")
            }
            Self::StepDurationTooShortForRatchet {
                step_ticks,
                ratchet_count,
            } => {
                write!(
                    f,
                    "单步时长 {step_ticks} ticks 无法均分为 {ratchet_count} 次棘轮触发"
                )
            }
            Self::NoValidExpandedNotes => {
                write!(f, "八度展开后不存在合法的 MIDI 音高")
            }
            Self::TickOverflow {
                base_tick,
                delta_tick,
            } => {
                write!(
                    f,
                    "时间戳溢出：基准 {base_tick} ticks 叠加偏移 {delta_tick} ticks"
                )
            }
        }
    }
}

impl Error for ArpError {}

pub fn validate_config(input_notes: &[ArpInputNote], config: &ArpConfig) -> Result<(), ArpError> {
    if input_notes.is_empty() {
        return Err(ArpError::EmptyInputNotes);
    }
    if input_notes.len() > MAX_INPUT_NOTES {
        return Err(ArpError::TooManyInputNotes {
            actual: input_notes.len(),
            max: MAX_INPUT_NOTES,
        });
    }
    for entry in input_notes {
        if entry.note > MAX_MIDI_NOTE {
            return Err(ArpError::InvalidMidiNote { note: entry.note });
        }
        if entry.velocity < MIN_MIDI_VELOCITY || entry.velocity > MAX_MIDI_VELOCITY {
            return Err(ArpError::InvalidVelocity {
                velocity: entry.velocity,
            });
        }
    }
    if config.channel > MAX_MIDI_CHANNEL {
        return Err(ArpError::InvalidChannel {
            channel: config.channel,
        });
    }
    if config.octaves < MIN_OCTAVES || config.octaves > MAX_OCTAVES {
        return Err(ArpError::InvalidOctaves {
            octaves: config.octaves,
        });
    }
    if config.gate_ratio_permille < MIN_GATE_RATIO_PERMILLE
        || config.gate_ratio_permille > MAX_GATE_RATIO_PERMILLE
    {
        return Err(ArpError::InvalidGateRatio {
            permille: config.gate_ratio_permille,
        });
    }
    if config.ratchet_count < MIN_RATCHET_COUNT || config.ratchet_count > MAX_RATCHET_COUNT {
        return Err(ArpError::InvalidRatchetCount {
            count: config.ratchet_count,
        });
    }
    if config.ratchet_velocity_decay_permille > 1000 {
        return Err(ArpError::InvalidRatchetDecay {
            permille: config.ratchet_velocity_decay_permille,
        });
    }
    if config.swing_permille < MIN_SWING_PERMILLE || config.swing_permille > MAX_SWING_PERMILLE {
        return Err(ArpError::InvalidSwingRatio {
            permille: config.swing_permille,
        });
    }
    if config.total_steps == 0 || config.total_steps > MAX_TOTAL_STEPS {
        return Err(ArpError::InvalidTotalSteps {
            steps: config.total_steps,
            max: MAX_TOTAL_STEPS,
        });
    }
    let step_ticks = config.rate.step_ticks();
    if step_ticks < u64::from(config.ratchet_count) {
        return Err(ArpError::StepDurationTooShortForRatchet {
            step_ticks,
            ratchet_count: config.ratchet_count,
        });
    }
    Ok(())
}

pub fn expand_octave_pool(
    input_notes: &[ArpInputNote],
    octaves: u8,
) -> Result<Vec<ArpInputNote>, ArpError> {
    let mut seen = BTreeSet::new();
    let mut sorted_unique = Vec::new();

    for entry in input_notes {
        if entry.note > MAX_MIDI_NOTE {
            return Err(ArpError::InvalidMidiNote { note: entry.note });
        }
        if entry.velocity < MIN_MIDI_VELOCITY || entry.velocity > MAX_MIDI_VELOCITY {
            return Err(ArpError::InvalidVelocity {
                velocity: entry.velocity,
            });
        }
        if seen.insert(entry.note) {
            sorted_unique.push(*entry);
        }
    }

    sorted_unique.sort_by_key(|item| item.note);

    let mut pool = Vec::new();
    for octave in 0..octaves {
        let semitone_offset = u16::from(octave) * 12;
        for entry in &sorted_unique {
            let candidate = u16::from(entry.note) + semitone_offset;
            if candidate <= u16::from(MAX_MIDI_NOTE) {
                pool.push(ArpInputNote {
                    note: candidate as u8,
                    velocity: entry.velocity,
                });
            }
        }
    }

    if pool.is_empty() {
        return Err(ArpError::NoValidExpandedNotes);
    }

    Ok(pool)
}

pub fn build_pattern_indices(len: usize, mode: ArpMode) -> Vec<usize> {
    if len == 0 {
        return Vec::new();
    }
    if len == 1 {
        return vec![0];
    }

    match mode {
        ArpMode::Up | ArpMode::Random => (0..len).collect(),
        ArpMode::Down => (0..len).rev().collect(),
        ArpMode::UpDown => {
            let mut order = Vec::with_capacity(len * 2 - 2);
            for idx in 0..len {
                order.push(idx);
            }
            if len > 2 {
                for idx in (1..len - 1).rev() {
                    order.push(idx);
                }
            }
            order
        }
        ArpMode::Converge => {
            let mut order = Vec::with_capacity(len);
            let mut left = 0usize;
            let mut right = len - 1;
            while left < right {
                order.push(left);
                order.push(right);
                left += 1;
                right -= 1;
            }
            if left == right {
                order.push(left);
            }
            order
        }
        ArpMode::Diverge => {
            let mut order = Vec::with_capacity(len);
            let mid = (len - 1) / 2;
            order.push(mid);
            let mut step = 1usize;
            while order.len() < len {
                if let Some(right) = mid.checked_add(step)
                    && right < len
                {
                    order.push(right);
                }
                if order.len() < len
                    && let Some(left) = mid.checked_sub(step)
                {
                    order.push(left);
                }
                step += 1;
            }
            order
        }
    }
}

pub const fn splitmix64_next(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn compute_step_bounds(
    start_tick: u64,
    step_ticks: u64,
    step_index: usize,
    swing_permille: u16,
) -> Result<(u64, u64), ArpError> {
    let step_idx_u64 = u64::try_from(step_index).map_err(|_| ArpError::TickOverflow {
        base_tick: start_tick,
        delta_tick: u64::MAX,
    })?;
    let base_offset = step_idx_u64
        .checked_mul(step_ticks)
        .ok_or(ArpError::TickOverflow {
            base_tick: start_tick,
            delta_tick: step_ticks,
        })?;
    let unswung_start = start_tick
        .checked_add(base_offset)
        .ok_or(ArpError::TickOverflow {
            base_tick: start_tick,
            delta_tick: base_offset,
        })?;

    if swing_permille == MIN_SWING_PERMILLE {
        return Ok((unswung_start, step_ticks));
    }

    let pair_ticks = step_ticks.checked_mul(2).ok_or(ArpError::TickOverflow {
        base_tick: unswung_start,
        delta_tick: step_ticks,
    })?;
    let first_len = ((u128::from(pair_ticks) * u128::from(swing_permille)) + 500) / 1000;
    let first_len_u64 = u64::try_from(first_len).map_err(|_| ArpError::TickOverflow {
        base_tick: unswung_start,
        delta_tick: pair_ticks,
    })?;
    let first_clamped = first_len_u64.clamp(1, pair_ticks.saturating_sub(1));
    let second_len = pair_ticks.saturating_sub(first_clamped);

    if step_index % 2 == 0 {
        Ok((unswung_start, first_clamped))
    } else {
        let swing_delta = first_clamped.saturating_sub(step_ticks);
        let delayed_start =
            unswung_start
                .checked_add(swing_delta)
                .ok_or(ArpError::TickOverflow {
                    base_tick: unswung_start,
                    delta_tick: swing_delta,
                })?;
        Ok((delayed_start, second_len))
    }
}

fn compute_ratchet_velocity(base_velocity: u8, sub_index: u8, decay_permille: u16) -> u8 {
    if sub_index == 0 || decay_permille == 1000 {
        return base_velocity;
    }
    let mut scaled = u128::from(base_velocity);
    for _ in 0..sub_index {
        scaled = (scaled * u128::from(decay_permille) + 500) / 1000;
    }
    let clamped = scaled.clamp(u128::from(MIN_MIDI_VELOCITY), u128::from(MAX_MIDI_VELOCITY));
    clamped as u8
}

pub fn render_arpeggiator_events(
    input_notes: &[ArpInputNote],
    config: &ArpConfig,
) -> Result<Vec<ArpNoteEvent>, ArpError> {
    validate_config(input_notes, config)?;
    let pool = expand_octave_pool(input_notes, config.octaves)?;
    let pattern = build_pattern_indices(pool.len(), config.mode);
    let step_ticks = config.rate.step_ticks();
    let ratchet_u64 = u64::from(config.ratchet_count);

    let capacity = config
        .total_steps
        .saturating_mul(usize::from(config.ratchet_count));
    let mut events = Vec::with_capacity(capacity);

    for step_index in 0..config.total_steps {
        let pool_index = match config.mode {
            ArpMode::Random => {
                let hash_input =
                    config.seed ^ (step_index as u64).wrapping_mul(0x517C_C1B7_2722_0A95);
                let rnd = splitmix64_next(hash_input);
                (rnd as usize) % pool.len()
            }
            _ => pattern[step_index % pattern.len()],
        };
        let active_note = pool[pool_index];
        let (step_start, actual_step_ticks) = compute_step_bounds(
            config.start_tick,
            step_ticks,
            step_index,
            config.swing_permille,
        )?;
        if actual_step_ticks < ratchet_u64 {
            return Err(ArpError::StepDurationTooShortForRatchet {
                step_ticks: actual_step_ticks,
                ratchet_count: config.ratchet_count,
            });
        }

        let base_sub_ticks = actual_step_ticks / ratchet_u64;
        let remainder = actual_step_ticks % ratchet_u64;
        let mut cursor = step_start;

        for sub_index in 0..config.ratchet_count {
            let extra = if sub_index + 1 == config.ratchet_count {
                remainder
            } else {
                0
            };
            let sub_span = base_sub_ticks + extra;
            let raw_gate =
                (u128::from(sub_span) * u128::from(config.gate_ratio_permille) + 500) / 1000;
            let duration_ticks = u64::try_from(raw_gate)
                .unwrap_or(sub_span)
                .clamp(1, sub_span);
            let velocity = compute_ratchet_velocity(
                active_note.velocity,
                sub_index,
                config.ratchet_velocity_decay_permille,
            );

            events.push(ArpNoteEvent {
                step_index,
                sub_index,
                note: active_note.note,
                velocity,
                channel: config.channel,
                start_tick: cursor,
                duration_ticks,
            });

            cursor = cursor.checked_add(sub_span).ok_or(ArpError::TickOverflow {
                base_tick: cursor,
                delta_tick: sub_span,
            })?;
        }
    }

    Ok(events)
}
