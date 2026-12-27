use std::num::{NonZeroU8, NonZeroU32, NonZeroU64};

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

pub const PPQ: u64 = 960;
pub const MIN_BPM_MILLI: u32 = 20_000;
pub const MAX_BPM_MILLI: u32 = 400_000;

const MILLIS_PER_MINUTE: u128 = 60_000;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TimebaseError {
    #[error("tick duration must be greater than zero")]
    ZeroTickDuration,
    #[error("sample rate must be greater than zero")]
    ZeroSampleRate,
    #[error("bpm_milli {0} is out of allowed range 20000..=400000")]
    InvalidBpmMilli(u32),
    #[error("time signature numerator must be greater than zero")]
    ZeroTimeSignatureNumerator,
    #[error("invalid tick range: start {} must be strictly less than end {}", start.0, end.0)]
    InvalidTickRange { start: Tick, end: Tick },
    #[error("invalid sample range: start {} must be <= end {}", start.0, end.0)]
    InvalidSampleRange {
        start: SampleFrame,
        end: SampleFrame,
    },
    #[error("invalid bar/beat/tick position: {bar}:{beat}:{tick}")]
    InvalidBarBeatTick { bar: u64, beat: u8, tick: u16 },
    #[error("timebase arithmetic overflow")]
    Overflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tick(u64);

impl Tick {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, duration: TickDuration) -> Option<Self> {
        self.0.checked_add(duration.get()).map(Self)
    }

    pub fn checked_add_delta(self, delta: TickDelta) -> Option<Self> {
        if delta.0 >= 0 {
            self.0.checked_add(delta.0.unsigned_abs()).map(Self)
        } else {
            self.0.checked_sub(delta.0.unsigned_abs()).map(Self)
        }
    }

    pub fn checked_sub(self, other: Self) -> Option<u64> {
        self.0.checked_sub(other.0)
    }

    pub fn duration_until(self, end: Self) -> Result<TickDuration, TimebaseError> {
        let diff = end
            .0
            .checked_sub(self.0)
            .ok_or(TimebaseError::InvalidTickRange { start: self, end })?;
        NonZeroU64::new(diff)
            .map(TickDuration)
            .ok_or(TimebaseError::InvalidTickRange { start: self, end })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TickDelta(i64);

impl TickDelta {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TickDuration(NonZeroU64);

impl TickDuration {
    pub fn new(value: u64) -> Result<Self, TimebaseError> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(TimebaseError::ZeroTickDuration)
    }

    pub const fn from_non_zero(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TickRange {
    start: Tick,
    end: Tick,
}

impl TickRange {
    pub fn new(start: Tick, end: Tick) -> Result<Self, TimebaseError> {
        if start.0 < end.0 {
            Ok(Self { start, end })
        } else {
            Err(TimebaseError::InvalidTickRange { start, end })
        }
    }

    pub fn from_start_and_duration(
        start: Tick,
        duration: TickDuration,
    ) -> Result<Self, TimebaseError> {
        let end = start.checked_add(duration).ok_or(TimebaseError::Overflow)?;
        Ok(Self { start, end })
    }

    pub const fn start(self) -> Tick {
        self.start
    }

    pub const fn end(self) -> Tick {
        self.end
    }

    pub fn duration(self) -> Result<TickDuration, TimebaseError> {
        self.start.duration_until(self.end)
    }

    pub const fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end.0 && other.start.0 < self.end.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SampleFrame(u64);

impl SampleFrame {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SampleRange {
    start: SampleFrame,
    end: SampleFrame,
}

impl SampleRange {
    pub fn new(start: SampleFrame, end: SampleFrame) -> Result<Self, TimebaseError> {
        if start.0 <= end.0 {
            Ok(Self { start, end })
        } else {
            Err(TimebaseError::InvalidSampleRange { start, end })
        }
    }

    pub const fn start(self) -> SampleFrame {
        self.start
    }

    pub const fn end(self) -> SampleFrame {
        self.end
    }

    pub const fn len(self) -> u64 {
        self.end.0 - self.start.0
    }

    pub const fn is_empty(self) -> bool {
        self.start.0 == self.end.0
    }

    pub const fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end.0 && other.start.0 < self.end.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SampleRate(NonZeroU32);

impl SampleRate {
    pub fn new(hz: u32) -> Result<Self, TimebaseError> {
        NonZeroU32::new(hz)
            .map(Self)
            .ok_or(TimebaseError::ZeroSampleRate)
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct BpmMilli(NonZeroU32);

impl BpmMilli {
    pub fn new(value: u32) -> Result<Self, TimebaseError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&value) {
            return Err(TimebaseError::InvalidBpmMilli(value));
        }
        NonZeroU32::new(value)
            .map(Self)
            .ok_or(TimebaseError::InvalidBpmMilli(value))
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

impl<'de> Deserialize<'de> for BpmMilli {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = u32::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatUnit {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl BeatUnit {
    pub const fn denominator(self) -> u8 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
        }
    }

    pub const fn from_denominator(denominator: u8) -> Option<Self> {
        match denominator {
            1 => Some(Self::Whole),
            2 => Some(Self::Half),
            4 => Some(Self::Quarter),
            8 => Some(Self::Eighth),
            16 => Some(Self::Sixteenth),
            32 => Some(Self::ThirtySecond),
            _ => None,
        }
    }

    pub const fn ticks_per_beat(self) -> u64 {
        (PPQ * 4) / (self.denominator() as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeSignature {
    numerator: NonZeroU8,
    beat_unit: BeatUnit,
}

impl TimeSignature {
    pub fn new(numerator: u8, beat_unit: BeatUnit) -> Result<Self, TimebaseError> {
        let numerator =
            NonZeroU8::new(numerator).ok_or(TimebaseError::ZeroTimeSignatureNumerator)?;
        Ok(Self {
            numerator,
            beat_unit,
        })
    }

    pub const fn numerator(self) -> u8 {
        self.numerator.get()
    }

    pub const fn beat_unit(self) -> BeatUnit {
        self.beat_unit
    }

    pub const fn ticks_per_beat(self) -> u64 {
        self.beat_unit.ticks_per_beat()
    }

    pub const fn ticks_per_bar(self) -> u64 {
        (self.numerator.get() as u64) * self.beat_unit.ticks_per_beat()
    }

    pub fn tick_to_bar_beat_tick(self, tick: Tick) -> BarBeatTick {
        let ticks_per_bar = self.ticks_per_bar();
        let ticks_per_beat = self.ticks_per_beat();
        let bar = (tick.0 / ticks_per_bar) + 1;
        let rem_bar = tick.0 % ticks_per_bar;
        let beat = ((rem_bar / ticks_per_beat) + 1) as u8;
        let rem_tick = (rem_bar % ticks_per_beat) as u16;
        BarBeatTick {
            bar,
            beat,
            tick: rem_tick,
        }
    }

    pub fn bar_beat_tick_to_tick(self, pos: BarBeatTick) -> Result<Tick, TimebaseError> {
        if pos.bar == 0
            || pos.beat == 0
            || pos.beat > self.numerator.get()
            || u64::from(pos.tick) >= self.ticks_per_beat()
        {
            return Err(TimebaseError::InvalidBarBeatTick {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            });
        }
        let bar_ticks = (pos.bar - 1)
            .checked_mul(self.ticks_per_bar())
            .ok_or(TimebaseError::Overflow)?;
        let beat_ticks = u64::from(pos.beat - 1)
            .checked_mul(self.ticks_per_beat())
            .ok_or(TimebaseError::Overflow)?;
        let total = bar_ticks
            .checked_add(beat_ticks)
            .and_then(|v| v.checked_add(u64::from(pos.tick)))
            .ok_or(TimebaseError::Overflow)?;
        Ok(Tick(total))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u8,
    pub tick: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundingMode {
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Timebase {
    bpm_milli: BpmMilli,
    time_signature: TimeSignature,
}

impl Timebase {
    pub const fn new(bpm_milli: BpmMilli, time_signature: TimeSignature) -> Self {
        Self {
            bpm_milli,
            time_signature,
        }
    }

    pub const fn bpm_milli(self) -> BpmMilli {
        self.bpm_milli
    }

    pub const fn time_signature(self) -> TimeSignature {
        self.time_signature
    }

    pub fn tick_to_sample(
        self,
        tick: Tick,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TimebaseError> {
        let numerator = u128::from(tick.0)
            .checked_mul(MILLIS_PER_MINUTE)
            .and_then(|v| v.checked_mul(u128::from(sample_rate.get())))
            .ok_or(TimebaseError::Overflow)?;
        let denominator = u128::from(PPQ)
            .checked_mul(u128::from(self.bpm_milli.get()))
            .ok_or(TimebaseError::Overflow)?;
        div_rounded_u64(numerator, denominator, rounding).map(SampleFrame)
    }

    pub fn sample_to_tick(
        self,
        frame: SampleFrame,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<Tick, TimebaseError> {
        let numerator = u128::from(frame.0)
            .checked_mul(u128::from(PPQ))
            .and_then(|v| v.checked_mul(u128::from(self.bpm_milli.get())))
            .ok_or(TimebaseError::Overflow)?;
        let denominator = MILLIS_PER_MINUTE
            .checked_mul(u128::from(sample_rate.get()))
            .ok_or(TimebaseError::Overflow)?;
        div_rounded_u64(numerator, denominator, rounding).map(Tick)
    }

    pub fn tick_range_to_sample_range(
        self,
        range: TickRange,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<SampleRange, TimebaseError> {
        let start = self.tick_to_sample(range.start, sample_rate, rounding)?;
        let end = self.tick_to_sample(range.end, sample_rate, rounding)?;
        SampleRange::new(start, end)
    }
}

fn div_rounded_u64(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Result<u64, TimebaseError> {
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let rounded = match rounding {
        RoundingMode::Floor => quotient,
        RoundingMode::Ceil => {
            if remainder == 0 {
                quotient
            } else {
                quotient.checked_add(1).ok_or(TimebaseError::Overflow)?
            }
        }
        RoundingMode::Nearest => {
            if remainder >= denominator - remainder {
                quotient.checked_add(1).ok_or(TimebaseError::Overflow)?
            } else {
                quotient
            }
        }
    };
    u64::try_from(rounded).map_err(|_| TimebaseError::Overflow)
}
