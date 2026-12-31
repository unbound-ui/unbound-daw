use core::fmt;

const DEFAULT_PPQ: u64 = 960;
const MIN_PPQ: u64 = 96;
const MAX_PPQ: u64 = 9_600;
const MIN_SWING_PERCENT_MILLI: u32 = 50_000;
const MAX_SWING_PERCENT_MILLI: u32 = 75_000;
const SWING_SCALE_BASE_MILLI: u32 = 100_000;
const MAX_STRENGTH_BPS: u16 = 10_000;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_TIMING_JITTER_TICKS: u32 = 480;
const MAX_VELOCITY_JITTER: u8 = 64;
const MAX_GATE_JITTER_TICKS: u32 = 480;
const MIN_GATE_FLOOR_TICKS: u64 = 1;
const MAX_ANTI_OVERLAP_GAP_TICKS: u32 = 120;
const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MUL1: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MUL2: u64 = 0x94D0_49BB_1331_11EB;
const XORSHIFT_MUL: u64 = 0x2545_F491_4F6C_DD1D;
const DOMAIN_TAG_TIMING: u64 = 0x5449_4D45;
const DOMAIN_TAG_VELOCITY: u64 = 0x5645_4C4F;
const DOMAIN_TAG_GATE: u64 = 0x4741_5445;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumanizeSwingError {
    InvalidPpq,
    InvalidGridTicks,
    SwingPercentOutOfRange,
    SwingStrengthOutOfRange,
    TimingJitterOutOfRange,
    VelocityJitterOutOfRange,
    GateJitterOutOfRange,
    InvalidMinGateTicks,
    InvalidNoteDuration,
    InvalidNoteVelocity,
    InvalidNotePitch,
    InvalidNoteChannel,
    AntiOverlapGapOutOfRange,
    NoteOverlapDetected,
    TickOverflow,
}

impl HumanizeSwingError {
    pub const fn as_zh_message(self) -> &'static str {
        match self {
            Self::InvalidPpq => "每四分音符刻度数超出允许范围",
            Self::InvalidGridTicks => "量化网格刻度长度无效",
            Self::SwingPercentOutOfRange => "摇摆百分比超出允许范围",
            Self::SwingStrengthOutOfRange => "摇摆强度超出允许范围",
            Self::TimingJitterOutOfRange => "时值微抖动上限超出允许范围",
            Self::VelocityJitterOutOfRange => "力度微抖动上限超出允许范围",
            Self::GateJitterOutOfRange => "门长微抖动上限超出允许范围",
            Self::InvalidMinGateTicks => "最小门长刻度数无效",
            Self::InvalidNoteDuration => "音符持续刻度数必须大于零",
            Self::InvalidNoteVelocity => "音符力度超出有效范围",
            Self::InvalidNotePitch => "音符音高超出有效范围",
            Self::InvalidNoteChannel => "音符通道超出有效范围",
            Self::AntiOverlapGapOutOfRange => "防重叠最小间隔超出允许范围",
            Self::NoteOverlapDetected => "检测到同通道同音高音符重叠",
            Self::TickOverflow => "时间刻度计算发生溢出",
        }
    }
}

impl fmt::Display for HumanizeSwingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh_message())
    }
}

impl std::error::Error for HumanizeSwingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrngKind {
    SplitMix64,
    Xorshift64Star,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
    kind: PrngKind,
}

impl DeterministicRng {
    pub const fn new(seed: u64, kind: PrngKind) -> Self {
        let state = match kind {
            PrngKind::SplitMix64 => seed,
            PrngKind::Xorshift64Star => {
                if seed == 0 {
                    SPLITMIX_INCREMENT
                } else {
                    seed
                }
            }
        };
        Self { state, kind }
    }

    pub const fn from_note_context(
        seed: u64,
        note_id: u64,
        channel: u8,
        domain_tag: u64,
        kind: PrngKind,
    ) -> Self {
        let mixed = splitmix_hash(
            seed ^ note_id.rotate_left(17) ^ (channel as u64).rotate_left(7) ^ domain_tag,
        );
        Self::new(mixed, kind)
    }

    pub fn next_u64(&mut self) -> u64 {
        match self.kind {
            PrngKind::SplitMix64 => {
                self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
                splitmix_hash(self.state)
            }
            PrngKind::Xorshift64Star => {
                let mut x = self.state;
                x ^= x >> 12;
                x ^= x << 25;
                x ^= x >> 27;
                if x == 0 {
                    x = SPLITMIX_INCREMENT;
                }
                self.state = x;
                x.wrapping_mul(XORSHIFT_MUL)
            }
        }
    }

    pub fn next_signed_bounded(&mut self, max_abs: u32) -> i32 {
        if max_abs == 0 {
            return 0;
        }
        let span = (u64::from(max_abs)).saturating_mul(2).saturating_add(1);
        let raw = self.next_u64() % span;
        raw as i32 - max_abs as i32
    }
}

const fn splitmix_hash(value: u64) -> u64 {
    let mut z = value;
    z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MUL1);
    z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MUL2);
    z ^ (z >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl SwingGrid {
    pub const fn step_ticks(self, ppq: u64) -> Result<u64, HumanizeSwingError> {
        if ppq < MIN_PPQ || ppq > MAX_PPQ {
            return Err(HumanizeSwingError::InvalidPpq);
        }
        let divisor = match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Sixteenth => 4,
            Self::ThirtySecond => 8,
        };
        let step = ppq / divisor;
        if step < 2 {
            return Err(HumanizeSwingError::InvalidGridTicks);
        }
        Ok(step)
    }

    pub const fn pair_ticks(self, ppq: u64) -> Result<u64, HumanizeSwingError> {
        let step = match self.step_ticks(ppq) {
            Ok(val) => val,
            Err(err) => return Err(err),
        };
        match step.checked_mul(2) {
            Some(pair) => Ok(pair),
            None => Err(HumanizeSwingError::TickOverflow),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwingConfig {
    pub ppq: u64,
    pub grid: SwingGrid,
    pub swing_percent_milli: u32,
    pub strength_bps: u16,
}

impl SwingConfig {
    pub const fn default_straight() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            grid: SwingGrid::Sixteenth,
            swing_percent_milli: MIN_SWING_PERCENT_MILLI,
            strength_bps: MAX_STRENGTH_BPS,
        }
    }

    pub const fn from_percent(
        ppq: u64,
        grid: SwingGrid,
        percent: u32,
        strength_bps: u16,
    ) -> Result<Self, HumanizeSwingError> {
        let swing_percent_milli = match percent.checked_mul(1_000) {
            Some(val) => val,
            None => return Err(HumanizeSwingError::SwingPercentOutOfRange),
        };
        let cfg = Self {
            ppq,
            grid,
            swing_percent_milli,
            strength_bps,
        };
        match cfg.validate() {
            Ok(()) => Ok(cfg),
            Err(err) => Err(err),
        }
    }

    pub const fn validate(&self) -> Result<(), HumanizeSwingError> {
        if self.ppq < MIN_PPQ || self.ppq > MAX_PPQ {
            return Err(HumanizeSwingError::InvalidPpq);
        }
        if let Err(err) = self.grid.step_ticks(self.ppq) {
            return Err(err);
        }
        if self.swing_percent_milli < MIN_SWING_PERCENT_MILLI
            || self.swing_percent_milli > MAX_SWING_PERCENT_MILLI
        {
            return Err(HumanizeSwingError::SwingPercentOutOfRange);
        }
        if self.strength_bps > MAX_STRENGTH_BPS {
            return Err(HumanizeSwingError::SwingStrengthOutOfRange);
        }
        Ok(())
    }

    const fn effective_midpoint(&self, step: u64, pair: u64) -> Result<u64, HumanizeSwingError> {
        let delta_milli = self.swing_percent_milli - MIN_SWING_PERCENT_MILLI;
        let scaled_delta = ((delta_milli as u128) * (self.strength_bps as u128) + 5_000) / 10_000;
        let eff_percent_milli = (MIN_SWING_PERCENT_MILLI as u128) + scaled_delta;
        let numerator = (pair as u128) * eff_percent_milli;
        let base = SWING_SCALE_BASE_MILLI as u128;
        let mid_u128 = (numerator + base / 2) / base;
        let mut mid = mid_u128 as u64;
        if mid < step {
            mid = step;
        }
        if mid >= pair {
            mid = pair - 1;
        }
        if mid == 0 {
            return Err(HumanizeSwingError::InvalidGridTicks);
        }
        Ok(mid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub rng_kind: PrngKind,
    pub max_timing_ticks: u32,
    pub max_velocity_delta: u8,
    pub max_gate_ticks: u32,
    pub min_gate_ticks: u64,
    pub anti_overlap_gap_ticks: u32,
}

impl HumanizeConfig {
    pub const fn default_subtle(seed: u64) -> Self {
        Self {
            seed,
            rng_kind: PrngKind::SplitMix64,
            max_timing_ticks: 12,
            max_velocity_delta: 8,
            max_gate_ticks: 16,
            min_gate_ticks: 16,
            anti_overlap_gap_ticks: 1,
        }
    }

    pub const fn validate(&self) -> Result<(), HumanizeSwingError> {
        if self.max_timing_ticks > MAX_TIMING_JITTER_TICKS {
            return Err(HumanizeSwingError::TimingJitterOutOfRange);
        }
        if self.max_velocity_delta > MAX_VELOCITY_JITTER {
            return Err(HumanizeSwingError::VelocityJitterOutOfRange);
        }
        if self.max_gate_ticks > MAX_GATE_JITTER_TICKS {
            return Err(HumanizeSwingError::GateJitterOutOfRange);
        }
        if self.min_gate_ticks < MIN_GATE_FLOOR_TICKS {
            return Err(HumanizeSwingError::InvalidMinGateTicks);
        }
        if self.anti_overlap_gap_ticks > MAX_ANTI_OVERLAP_GAP_TICKS {
            return Err(HumanizeSwingError::AntiOverlapGapOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl MidiNoteEvent {
    pub const fn end_tick(&self) -> Result<u64, HumanizeSwingError> {
        match self.start_tick.checked_add(self.duration_ticks) {
            Some(end) => Ok(end),
            None => Err(HumanizeSwingError::TickOverflow),
        }
    }

    pub const fn validate(&self) -> Result<(), HumanizeSwingError> {
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(HumanizeSwingError::InvalidNoteChannel);
        }
        if self.pitch > MAX_MIDI_PITCH {
            return Err(HumanizeSwingError::InvalidNotePitch);
        }
        if self.velocity < MIN_VELOCITY || self.velocity > MAX_VELOCITY {
            return Err(HumanizeSwingError::InvalidNoteVelocity);
        }
        if self.duration_ticks < MIN_GATE_FLOOR_TICKS {
            return Err(HumanizeSwingError::InvalidNoteDuration);
        }
        if self.start_tick.checked_add(self.duration_ticks).is_none() {
            return Err(HumanizeSwingError::TickOverflow);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizedNoteResult {
    pub original: MidiNoteEvent,
    pub processed: MidiNoteEvent,
    pub swing_offset_ticks: i64,
    pub timing_offset_ticks: i64,
    pub velocity_offset: i16,
    pub gate_offset_ticks: i64,
    pub trimmed_for_overlap: bool,
}

const fn div_round_u128(numerator: u128, denom: u128) -> u128 {
    (numerator + denom / 2) / denom
}

pub fn warp_tick_swing(tick: u64, config: &SwingConfig) -> Result<u64, HumanizeSwingError> {
    config.validate()?;
    let step = config.grid.step_ticks(config.ppq)?;
    let pair = config.grid.pair_ticks(config.ppq)?;
    let mid = config.effective_midpoint(step, pair)?;
    let pair_index = tick / pair;
    let local = tick % pair;
    let warped_local = if local <= step {
        div_round_u128(u128::from(local) * u128::from(mid), u128::from(step)) as u64
    } else {
        let upper = pair - mid;
        let offset = div_round_u128(
            u128::from(local - step) * u128::from(upper),
            u128::from(step),
        ) as u64;
        mid + offset
    };
    pair_index
        .checked_mul(pair)
        .and_then(|base| base.checked_add(warped_local))
        .ok_or(HumanizeSwingError::TickOverflow)
}

pub fn restore_tick_swing(
    warped_tick: u64,
    config: &SwingConfig,
) -> Result<u64, HumanizeSwingError> {
    config.validate()?;
    let step = config.grid.step_ticks(config.ppq)?;
    let pair = config.grid.pair_ticks(config.ppq)?;
    let mid = config.effective_midpoint(step, pair)?;
    let pair_index = warped_tick / pair;
    let local = warped_tick % pair;
    let restored_local = if local <= mid {
        div_round_u128(u128::from(local) * u128::from(step), u128::from(mid)) as u64
    } else {
        let upper = pair - mid;
        let offset = div_round_u128(
            u128::from(local - mid) * u128::from(step),
            u128::from(upper),
        ) as u64;
        step + offset
    };
    pair_index
        .checked_mul(pair)
        .and_then(|base| base.checked_add(restored_local))
        .ok_or(HumanizeSwingError::TickOverflow)
}

pub fn humanize_note(
    note: &MidiNoteEvent,
    config: &HumanizeConfig,
    swing: Option<&SwingConfig>,
) -> Result<HumanizedNoteResult, HumanizeSwingError> {
    note.validate()?;
    config.validate()?;

    let swung_start = match swing {
        Some(cfg) => warp_tick_swing(note.start_tick, cfg)?,
        None => note.start_tick,
    };
    let swing_offset_ticks = swung_start as i128 - note.start_tick as i128;
    let swing_offset_ticks =
        i64::try_from(swing_offset_ticks).map_err(|_| HumanizeSwingError::TickOverflow)?;

    let mut timing_rng = DeterministicRng::from_note_context(
        config.seed,
        note.note_id,
        note.channel,
        DOMAIN_TAG_TIMING,
        config.rng_kind,
    );
    let mut velocity_rng = DeterministicRng::from_note_context(
        config.seed,
        note.note_id,
        note.channel,
        DOMAIN_TAG_VELOCITY,
        config.rng_kind,
    );
    let mut gate_rng = DeterministicRng::from_note_context(
        config.seed,
        note.note_id,
        note.channel,
        DOMAIN_TAG_GATE,
        config.rng_kind,
    );

    let timing_jitter = i64::from(timing_rng.next_signed_bounded(config.max_timing_ticks));
    let next_start = if timing_jitter >= 0 {
        swung_start
            .checked_add(timing_jitter as u64)
            .ok_or(HumanizeSwingError::TickOverflow)?
    } else {
        swung_start.saturating_sub(timing_jitter.unsigned_abs())
    };
    let timing_offset_ticks = i64::try_from(next_start as i128 - swung_start as i128)
        .map_err(|_| HumanizeSwingError::TickOverflow)?;

    let velocity_jitter =
        i16::try_from(velocity_rng.next_signed_bounded(u32::from(config.max_velocity_delta)))
            .map_err(|_| HumanizeSwingError::VelocityJitterOutOfRange)?;
    let raw_velocity = i16::from(note.velocity) + velocity_jitter;
    let next_velocity = raw_velocity.clamp(i16::from(MIN_VELOCITY), i16::from(MAX_VELOCITY)) as u8;
    let velocity_offset = i16::from(next_velocity) - i16::from(note.velocity);

    let gate_jitter = i64::from(gate_rng.next_signed_bounded(config.max_gate_ticks));
    let raw_duration = if gate_jitter >= 0 {
        note.duration_ticks
            .checked_add(gate_jitter as u64)
            .ok_or(HumanizeSwingError::TickOverflow)?
    } else {
        note.duration_ticks
            .saturating_sub(gate_jitter.unsigned_abs())
    };
    let next_duration = raw_duration.max(config.min_gate_ticks);
    let gate_offset_ticks = i64::try_from(next_duration as i128 - note.duration_ticks as i128)
        .map_err(|_| HumanizeSwingError::TickOverflow)?;

    let processed = MidiNoteEvent {
        note_id: note.note_id,
        channel: note.channel,
        pitch: note.pitch,
        velocity: next_velocity,
        start_tick: next_start,
        duration_ticks: next_duration,
    };
    processed.validate()?;

    Ok(HumanizedNoteResult {
        original: *note,
        processed,
        swing_offset_ticks,
        timing_offset_ticks,
        velocity_offset,
        gate_offset_ticks,
        trimmed_for_overlap: false,
    })
}

pub fn trim_same_pitch_overlaps(
    notes: &mut [MidiNoteEvent],
    min_gap_ticks: u32,
    min_gate_ticks: u64,
) -> Result<usize, HumanizeSwingError> {
    if min_gap_ticks > MAX_ANTI_OVERLAP_GAP_TICKS {
        return Err(HumanizeSwingError::AntiOverlapGapOutOfRange);
    }
    if min_gate_ticks < MIN_GATE_FLOOR_TICKS {
        return Err(HumanizeSwingError::InvalidMinGateTicks);
    }
    for note in notes.iter() {
        note.validate()?;
    }

    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&idx| {
        let note = &notes[idx];
        (note.channel, note.pitch, note.start_tick, note.note_id)
    });

    let mut trimmed_count = 0usize;
    let gap = u64::from(min_gap_ticks);

    for pair in order.windows(2) {
        let prev_idx = pair[0];
        let curr_idx = pair[1];
        if notes[prev_idx].channel != notes[curr_idx].channel
            || notes[prev_idx].pitch != notes[curr_idx].pitch
        {
            continue;
        }
        let curr_start = notes[curr_idx].start_tick;
        let prev_start = notes[prev_idx].start_tick;
        let prev_end = notes[prev_idx].end_tick()?;
        let allowed_end = curr_start.saturating_sub(gap);
        if prev_end > allowed_end {
            let max_duration = allowed_end.saturating_sub(prev_start).max(min_gate_ticks);
            if max_duration < notes[prev_idx].duration_ticks {
                notes[prev_idx].duration_ticks = max_duration;
                trimmed_count += 1;
            }
        }
    }

    Ok(trimmed_count)
}

pub fn validate_no_overlaps(
    notes: &[MidiNoteEvent],
    min_gap_ticks: u32,
) -> Result<(), HumanizeSwingError> {
    if min_gap_ticks > MAX_ANTI_OVERLAP_GAP_TICKS {
        return Err(HumanizeSwingError::AntiOverlapGapOutOfRange);
    }
    for note in notes {
        note.validate()?;
    }

    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&idx| {
        let note = &notes[idx];
        (note.channel, note.pitch, note.start_tick, note.note_id)
    });

    let gap = u64::from(min_gap_ticks);
    for pair in order.windows(2) {
        let prev = &notes[pair[0]];
        let curr = &notes[pair[1]];
        if prev.channel == curr.channel && prev.pitch == curr.pitch {
            let required_start = prev
                .end_tick()?
                .checked_add(gap)
                .ok_or(HumanizeSwingError::TickOverflow)?;
            if required_start > curr.start_tick {
                return Err(HumanizeSwingError::NoteOverlapDetected);
            }
        }
    }

    Ok(())
}

pub fn process_sequence(
    notes: &[MidiNoteEvent],
    config: &HumanizeConfig,
    swing: Option<&SwingConfig>,
) -> Result<Vec<HumanizedNoteResult>, HumanizeSwingError> {
    config.validate()?;
    if let Some(cfg) = swing {
        cfg.validate()?;
    }

    let mut results = Vec::with_capacity(notes.len());
    for note in notes {
        results.push(humanize_note(note, config, swing)?);
    }

    let mut working: Vec<MidiNoteEvent> = results.iter().map(|item| item.processed).collect();
    let _trimmed = trim_same_pitch_overlaps(
        &mut working,
        config.anti_overlap_gap_ticks,
        config.min_gate_ticks,
    )?;

    for (idx, updated) in working.into_iter().enumerate() {
        let entry = &mut results[idx];
        if updated.duration_ticks < entry.processed.duration_ticks {
            entry.trimmed_for_overlap = true;
            entry.gate_offset_ticks = i64::try_from(
                updated.duration_ticks as i128 - entry.original.duration_ticks as i128,
            )
            .map_err(|_| HumanizeSwingError::TickOverflow)?;
        }
        entry.processed = updated;
    }

    Ok(results)
}

#[cfg(test)]
mod tests;
