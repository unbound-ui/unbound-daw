use std::num::NonZeroU32;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, PPQ, RoundingMode, SampleFrame, SampleRate, Tick,
    TimeSignature, Timebase, TimebaseError,
};

pub const MIN_AUDIO_STRETCH_RATIO: f64 = 0.5;
pub const MAX_AUDIO_STRETCH_RATIO: f64 = 2.0;
pub const DEFAULT_AUDIO_STRETCH_RATIO_MILLI: u32 = 1_000;
pub const MIN_AUDIO_STRETCH_RATIO_MILLI: u32 = 500;
pub const MAX_AUDIO_STRETCH_RATIO_MILLI: u32 = 2_000;
pub const TEMPO_WRITE_MIN_BPM_MILLI: u32 = 20_000;
pub const TEMPO_WRITE_MAX_BPM_MILLI: u32 = 300_000;

const LINEAR_BPM_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TempoMapError {
    #[error("tempo map must contain a tempo point at tick 0")]
    MissingInitialTempoPoint,
    #[error("tempo map contains duplicate tempo point at tick {}", .0.get())]
    DuplicateTempoPointTick(Tick),
    #[error("tempo map tempo points are not strictly sorted at tick {}", .0.get())]
    UnsortedTempoPoints(Tick),
    #[error("tempo map must contain a time signature point at tick 0")]
    MissingInitialTimeSignaturePoint,
    #[error("tempo map contains duplicate time signature point at tick {}", .0.get())]
    DuplicateTimeSignatureTick(Tick),
    #[error("tempo map time signature points are not strictly sorted at tick {}", .0.get())]
    UnsortedTimeSignaturePoints(Tick),
    #[error("time signature change at tick {} must align to a bar boundary", .0.get())]
    UnalignedTimeSignatureChange(Tick),
    #[error("audio stretch ratio milli {0} is out of allowed range 500..=2000")]
    InvalidStretchRatioMilli(u32),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TempoCurve {
    #[default]
    Step,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TempoPoint {
    pub tick: Tick,
    pub bpm_milli: BpmMilli,
    #[serde(default)]
    pub curve: TempoCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeSignaturePoint {
    pub tick: Tick,
    pub time_signature: TimeSignature,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AudioStretchMode {
    #[default]
    Off,
    Wsola,
    TransientPhaseVocoder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct StretchRatioMilli(NonZeroU32);

impl StretchRatioMilli {
    pub const UNITY: Self = match NonZeroU32::new(DEFAULT_AUDIO_STRETCH_RATIO_MILLI) {
        Some(v) => Self(v),
        None => unreachable!(),
    };

    pub fn new(value: u32) -> Result<Self, TempoMapError> {
        if !(MIN_AUDIO_STRETCH_RATIO_MILLI..=MAX_AUDIO_STRETCH_RATIO_MILLI).contains(&value) {
            return Err(TempoMapError::InvalidStretchRatioMilli(value));
        }
        NonZeroU32::new(value)
            .map(Self)
            .ok_or(TempoMapError::InvalidStretchRatioMilli(value))
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }

    pub fn as_ratio_f64(self) -> f64 {
        f64::from(self.0.get()) / 1_000.0
    }
}

impl Default for StretchRatioMilli {
    fn default() -> Self {
        Self::UNITY
    }
}

impl<'de> Deserialize<'de> for StretchRatioMilli {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = u32::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TempoMap {
    pub tempo_points: Vec<TempoPoint>,
    pub time_signature_points: Vec<TimeSignaturePoint>,
}

impl TempoMap {
    pub fn constant(timebase: Timebase) -> Self {
        Self {
            tempo_points: vec![TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: timebase.bpm_milli(),
                curve: TempoCurve::Step,
            }],
            time_signature_points: vec![TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: timebase.time_signature(),
            }],
        }
    }

    pub fn new(
        tempo_points: Vec<TempoPoint>,
        time_signature_points: Vec<TimeSignaturePoint>,
    ) -> Result<Self, TempoMapError> {
        let map = Self {
            tempo_points,
            time_signature_points,
        };
        map.validate()?;
        Ok(map)
    }

    pub fn validate(&self) -> Result<(), TempoMapError> {
        let Some(first_tempo) = self.tempo_points.first() else {
            return Err(TempoMapError::MissingInitialTempoPoint);
        };
        if first_tempo.tick != Tick::ZERO {
            return Err(TempoMapError::MissingInitialTempoPoint);
        }
        for pair in self.tempo_points.windows(2) {
            if pair[1].tick == pair[0].tick {
                return Err(TempoMapError::DuplicateTempoPointTick(pair[1].tick));
            }
            if pair[1].tick < pair[0].tick {
                return Err(TempoMapError::UnsortedTempoPoints(pair[1].tick));
            }
        }

        let Some(first_ts) = self.time_signature_points.first() else {
            return Err(TempoMapError::MissingInitialTimeSignaturePoint);
        };
        if first_ts.tick != Tick::ZERO {
            return Err(TempoMapError::MissingInitialTimeSignaturePoint);
        }
        for pair in self.time_signature_points.windows(2) {
            if pair[1].tick == pair[0].tick {
                return Err(TempoMapError::DuplicateTimeSignatureTick(pair[1].tick));
            }
            if pair[1].tick < pair[0].tick {
                return Err(TempoMapError::UnsortedTimeSignaturePoints(pair[1].tick));
            }
            let delta = pair[1].tick.get() - pair[0].tick.get();
            let bar_ticks = pair[0].time_signature.ticks_per_bar();
            if delta % bar_ticks != 0 {
                return Err(TempoMapError::UnalignedTimeSignatureChange(pair[1].tick));
            }
        }

        Ok(())
    }

    pub fn is_constant(&self) -> bool {
        match self.tempo_points.first() {
            Some(first) => self
                .tempo_points
                .iter()
                .all(|point| point.bpm_milli == first.bpm_milli),
            None => false,
        }
    }

    pub fn bpm_at(&self, tick: Tick) -> f64 {
        if self.tempo_points.is_empty() {
            return 120.0;
        }
        let idx = self
            .tempo_points
            .partition_point(|point| point.tick <= tick)
            .saturating_sub(1);
        let current = self.tempo_points[idx];
        let v0 = bpm_milli_to_f64(current.bpm_milli);
        if current.curve == TempoCurve::Linear
            && let Some(next) = self.tempo_points.get(idx + 1)
            && next.tick > current.tick
        {
            let v1 = bpm_milli_to_f64(next.bpm_milli);
            let span = (next.tick.get() - current.tick.get()) as f64;
            let offset = (tick.get() - current.tick.get()) as f64;
            return v0 + (v1 - v0) * (offset / span);
        }
        v0
    }

    pub fn time_signature_at(&self, tick: Tick) -> TimeSignature {
        if self.time_signature_points.is_empty() {
            return fallback_time_signature();
        }
        let idx = self
            .time_signature_points
            .partition_point(|point| point.tick <= tick)
            .saturating_sub(1);
        self.time_signature_points[idx].time_signature
    }

    pub fn tick_to_bar_beat_tick(&self, tick: Tick) -> BarBeatTick {
        if self.time_signature_points.is_empty() {
            return fallback_time_signature().tick_to_bar_beat_tick(tick);
        }
        let mut current_bar = 1_u64;
        for (idx, point) in self.time_signature_points.iter().enumerate() {
            let seg_start = point.tick.get();
            let seg_end = self
                .time_signature_points
                .get(idx + 1)
                .map(|next| next.tick.get());
            let ts = point.time_signature;
            let bar_ticks = ts.ticks_per_bar();
            let beat_ticks = ts.ticks_per_beat();
            if seg_end.is_none_or(|end| tick.get() < end) {
                let offset = tick.get().saturating_sub(seg_start);
                let bar = current_bar + (offset / bar_ticks);
                let rem_bar = offset % bar_ticks;
                let beat = ((rem_bar / beat_ticks) + 1) as u8;
                let rem_tick = (rem_bar % beat_ticks) as u16;
                return BarBeatTick {
                    bar,
                    beat,
                    tick: rem_tick,
                };
            }
            if let Some(end) = seg_end {
                current_bar += end.saturating_sub(seg_start) / bar_ticks;
            }
        }
        fallback_time_signature().tick_to_bar_beat_tick(tick)
    }

    pub fn bar_beat_tick_to_tick(&self, pos: BarBeatTick) -> Result<Tick, TempoMapError> {
        if pos.bar == 0 || pos.beat == 0 {
            return Err(TimebaseError::InvalidBarBeatTick {
                bar: pos.bar,
                beat: pos.beat,
                tick: pos.tick,
            }
            .into());
        }
        if self.time_signature_points.is_empty() {
            return Err(TempoMapError::MissingInitialTimeSignaturePoint);
        }

        let mut seg_start_bar = 1_u64;
        for (idx, point) in self.time_signature_points.iter().enumerate() {
            let ts = point.time_signature;
            let bar_ticks = ts.ticks_per_bar();
            let beat_ticks = ts.ticks_per_beat();
            let next_start_bar = self.time_signature_points.get(idx + 1).map(|next| {
                let seg_bars = next.tick.get().saturating_sub(point.tick.get()) / bar_ticks;
                seg_start_bar.saturating_add(seg_bars)
            });

            if next_start_bar.is_none_or(|next_bar| pos.bar < next_bar) {
                if pos.beat > ts.numerator() || u64::from(pos.tick) >= beat_ticks {
                    return Err(TimebaseError::InvalidBarBeatTick {
                        bar: pos.bar,
                        beat: pos.beat,
                        tick: pos.tick,
                    }
                    .into());
                }
                let bar_offset = (pos.bar - seg_start_bar)
                    .checked_mul(bar_ticks)
                    .ok_or(TimebaseError::Overflow)?;
                let beat_offset = u64::from(pos.beat - 1)
                    .checked_mul(beat_ticks)
                    .ok_or(TimebaseError::Overflow)?;
                let total = point
                    .tick
                    .get()
                    .checked_add(bar_offset)
                    .and_then(|v| v.checked_add(beat_offset))
                    .and_then(|v| v.checked_add(u64::from(pos.tick)))
                    .ok_or(TimebaseError::Overflow)?;
                return Ok(Tick::new(total));
            }

            if let Some(next_bar) = next_start_bar {
                seg_start_bar = next_bar;
            }
        }

        Err(TimebaseError::Overflow.into())
    }

    pub fn tick_to_seconds(&self, tick: Tick) -> f64 {
        if self.tempo_points.is_empty() || tick == Tick::ZERO {
            return 0.0;
        }
        let target_beats = (tick.get() as f64) / (PPQ as f64);
        let mut elapsed = 0.0_f64;

        for (idx, point) in self.tempo_points.iter().enumerate() {
            let b0 = (point.tick.get() as f64) / (PPQ as f64);
            let v0 = bpm_milli_to_f64(point.bpm_milli);
            match self.tempo_points.get(idx + 1) {
                Some(next) if next.tick < tick => {
                    let b1 = (next.tick.get() as f64) / (PPQ as f64);
                    let v1 = bpm_milli_to_f64(next.bpm_milli);
                    elapsed += segment_duration_seconds(b0, b1, v0, v1, point.curve, b1);
                }
                Some(next) => {
                    let b1 = (next.tick.get() as f64) / (PPQ as f64);
                    let v1 = bpm_milli_to_f64(next.bpm_milli);
                    elapsed += segment_duration_seconds(b0, b1, v0, v1, point.curve, target_beats);
                    break;
                }
                None => {
                    elapsed += 60.0 * (target_beats - b0) / v0;
                    break;
                }
            }
        }

        elapsed
    }

    pub fn seconds_to_tick(
        &self,
        seconds: f64,
        rounding: RoundingMode,
    ) -> Result<Tick, TempoMapError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TimebaseError::Overflow.into());
        }
        if self.tempo_points.is_empty() {
            return Err(TempoMapError::MissingInitialTempoPoint);
        }
        if seconds == 0.0 {
            return Ok(Tick::ZERO);
        }

        let mut elapsed = 0.0_f64;
        for (idx, point) in self.tempo_points.iter().enumerate() {
            let b0 = (point.tick.get() as f64) / (PPQ as f64);
            let v0 = bpm_milli_to_f64(point.bpm_milli);
            match self.tempo_points.get(idx + 1) {
                Some(next) => {
                    let b1 = (next.tick.get() as f64) / (PPQ as f64);
                    let v1 = bpm_milli_to_f64(next.bpm_milli);
                    let seg_secs = segment_duration_seconds(b0, b1, v0, v1, point.curve, b1);
                    if seconds < elapsed + seg_secs {
                        let beat =
                            segment_seconds_to_beat(b0, b1, v0, v1, point.curve, seconds - elapsed);
                        return round_f64_to_u64(beat * (PPQ as f64), rounding)
                            .map(Tick::new)
                            .map_err(TempoMapError::from);
                    }
                    elapsed += seg_secs;
                }
                None => {
                    let beat = b0 + v0 * (seconds - elapsed) / 60.0;
                    return round_f64_to_u64(beat * (PPQ as f64), rounding)
                        .map(Tick::new)
                        .map_err(TempoMapError::from);
                }
            }
        }

        Err(TimebaseError::Overflow.into())
    }

    pub fn tick_to_sample(
        &self,
        tick: Tick,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TempoMapError> {
        if self.is_constant() {
            let first = self
                .tempo_points
                .first()
                .ok_or(TempoMapError::MissingInitialTempoPoint)?;
            let ts = self
                .time_signature_points
                .first()
                .map(|p| p.time_signature)
                .unwrap_or_else(fallback_time_signature);
            return Timebase::new(first.bpm_milli, ts)
                .tick_to_sample(tick, sample_rate, rounding)
                .map_err(TempoMapError::from);
        }
        let secs = self.tick_to_seconds(tick);
        let exact_frame = secs * f64::from(sample_rate.get());
        round_f64_to_u64(exact_frame, rounding)
            .map(SampleFrame::new)
            .map_err(TempoMapError::from)
    }

    pub fn sample_to_tick(
        &self,
        frame: SampleFrame,
        sample_rate: SampleRate,
        rounding: RoundingMode,
    ) -> Result<Tick, TempoMapError> {
        if self.is_constant() {
            let first = self
                .tempo_points
                .first()
                .ok_or(TempoMapError::MissingInitialTempoPoint)?;
            let ts = self
                .time_signature_points
                .first()
                .map(|p| p.time_signature)
                .unwrap_or_else(fallback_time_signature);
            return Timebase::new(first.bpm_milli, ts)
                .sample_to_tick(frame, sample_rate, rounding)
                .map_err(TempoMapError::from);
        }
        let secs = (frame.get() as f64) / f64::from(sample_rate.get());
        self.seconds_to_tick(secs, rounding)
    }
}

fn bpm_milli_to_f64(bpm: BpmMilli) -> f64 {
    f64::from(bpm.get()) / 1_000.0
}

fn fallback_time_signature() -> TimeSignature {
    match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(ts) => ts,
        Err(_) => unreachable!(),
    }
}

fn segment_duration_seconds(
    b0: f64,
    b1: f64,
    v0: f64,
    v1: f64,
    curve: TempoCurve,
    target_beat: f64,
) -> f64 {
    let db = target_beat - b0;
    if db <= 0.0 {
        return 0.0;
    }
    match curve {
        TempoCurve::Step => 60.0 * db / v0,
        TempoCurve::Linear => {
            let dv = v1 - v0;
            let span = b1 - b0;
            if dv.abs() < LINEAR_BPM_EPSILON || span <= 0.0 {
                60.0 * db / v0
            } else {
                let v_at_target = v0 + dv * (db / span);
                (60.0 * span / dv) * ((v_at_target - v0) / v0).ln_1p()
            }
        }
    }
}

fn segment_seconds_to_beat(b0: f64, b1: f64, v0: f64, v1: f64, curve: TempoCurve, dt: f64) -> f64 {
    if dt <= 0.0 {
        return b0;
    }
    match curve {
        TempoCurve::Step => b0 + v0 * dt / 60.0,
        TempoCurve::Linear => {
            let dv = v1 - v0;
            let span = b1 - b0;
            if dv.abs() < LINEAR_BPM_EPSILON || span <= 0.0 {
                b0 + v0 * dt / 60.0
            } else {
                let exponent = (dv * dt) / (60.0 * span);
                b0 + (v0 * span / dv) * exponent.exp_m1()
            }
        }
    }
}

fn round_f64_to_u64(value: f64, rounding: RoundingMode) -> Result<u64, TimebaseError> {
    if !value.is_finite() || value < 0.0 {
        return Err(TimebaseError::Overflow);
    }
    let rounded = match rounding {
        RoundingMode::Floor => value.floor(),
        RoundingMode::Nearest => value.round(),
        RoundingMode::Ceil => value.ceil(),
    };
    if !rounded.is_finite() || rounded < 0.0 || rounded > (u64::MAX as f64) {
        return Err(TimebaseError::Overflow);
    }
    Ok(rounded as u64)
}
