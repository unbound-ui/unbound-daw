use unbound_daw_core::model::Project;
use unbound_daw_core::tempo_map::{TempoCurve, TempoMap, TempoMapError};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, PPQ, RoundingMode, SampleFrame, SampleRate, Tick,
    TimeSignature, Timebase, TimebaseError,
};

const LINEAR_BPM_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
struct TempoSegment {
    start_beat: f64,
    end_beat: Option<f64>,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurve,
    start_seconds: f64,
    end_seconds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoIntegrator {
    tempo_map: TempoMap,
    sample_rate: SampleRate,
    constant_timebase: Option<Timebase>,
    segments: Vec<TempoSegment>,
}

impl TempoIntegrator {
    pub fn compile(tempo_map: TempoMap, sample_rate: SampleRate) -> Result<Self, TempoMapError> {
        tempo_map.validate()?;
        let constant_timebase = if tempo_map.is_constant() {
            let first_tempo = tempo_map
                .tempo_points
                .first()
                .ok_or(TempoMapError::MissingInitialTempoPoint)?;
            let first_ts = tempo_map
                .time_signature_points
                .first()
                .map(|point| point.time_signature)
                .unwrap_or_else(fallback_time_signature);
            Some(Timebase::new(first_tempo.bpm_milli, first_ts))
        } else {
            None
        };

        let mut segments = Vec::with_capacity(tempo_map.tempo_points.len());
        let mut elapsed_seconds = 0.0_f64;

        for (idx, point) in tempo_map.tempo_points.iter().enumerate() {
            let start_beat = (point.tick.get() as f64) / (PPQ as f64);
            let start_bpm = bpm_milli_to_f64(point.bpm_milli);
            match tempo_map.tempo_points.get(idx + 1) {
                Some(next) => {
                    let end_beat = (next.tick.get() as f64) / (PPQ as f64);
                    let end_bpm = bpm_milli_to_f64(next.bpm_milli);
                    let seg_secs = segment_duration_seconds(
                        start_beat,
                        end_beat,
                        start_bpm,
                        end_bpm,
                        point.curve,
                        end_beat,
                    );
                    let end_seconds = elapsed_seconds + seg_secs;
                    segments.push(TempoSegment {
                        start_beat,
                        end_beat: Some(end_beat),
                        start_bpm,
                        end_bpm,
                        curve: point.curve,
                        start_seconds: elapsed_seconds,
                        end_seconds: Some(end_seconds),
                    });
                    elapsed_seconds = end_seconds;
                }
                None => {
                    segments.push(TempoSegment {
                        start_beat,
                        end_beat: None,
                        start_bpm,
                        end_bpm: start_bpm,
                        curve: TempoCurve::Step,
                        start_seconds: elapsed_seconds,
                        end_seconds: None,
                    });
                }
            }
        }

        Ok(Self {
            tempo_map,
            sample_rate,
            constant_timebase,
            segments,
        })
    }

    pub fn from_project(project: &Project, sample_rate: SampleRate) -> Result<Self, TempoMapError> {
        Self::compile(project.effective_tempo_map(), sample_rate)
    }

    pub fn is_constant(&self) -> bool {
        self.constant_timebase.is_some()
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub fn beat_to_seconds(&self, beat: f64) -> f64 {
        if !beat.is_finite() || beat <= 0.0 || self.segments.is_empty() {
            return 0.0;
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_beat <= beat)
            .saturating_sub(1);
        let seg = self.segments[idx];
        let delta = match seg.end_beat {
            Some(end_beat) => segment_duration_seconds(
                seg.start_beat,
                end_beat,
                seg.start_bpm,
                seg.end_bpm,
                seg.curve,
                beat,
            ),
            None => 60.0 * (beat - seg.start_beat) / seg.start_bpm,
        };
        seg.start_seconds + delta
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> f64 {
        if !seconds.is_finite() || seconds <= 0.0 || self.segments.is_empty() {
            return 0.0;
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds)
            .saturating_sub(1);
        let seg = self.segments[idx];
        let dt = (seconds - seg.start_seconds).max(0.0);
        match seg.end_beat {
            Some(end_beat) => segment_seconds_to_beat(
                seg.start_beat,
                end_beat,
                seg.start_bpm,
                seg.end_bpm,
                seg.curve,
                dt,
            ),
            None => seg.start_beat + seg.start_bpm * dt / 60.0,
        }
    }

    pub fn beat_to_sample(&self, beat: f64) -> f64 {
        self.beat_to_seconds(beat) * f64::from(self.sample_rate.get())
    }

    pub fn sample_to_beat(&self, sample: f64) -> f64 {
        if !sample.is_finite() || sample <= 0.0 {
            return 0.0;
        }
        self.seconds_to_beat(sample / f64::from(self.sample_rate.get()))
    }

    pub fn tick_to_sample(
        &self,
        tick: Tick,
        rounding: RoundingMode,
    ) -> Result<SampleFrame, TempoMapError> {
        if let Some(timebase) = self.constant_timebase {
            return timebase
                .tick_to_sample(tick, self.sample_rate, rounding)
                .map_err(TempoMapError::from);
        }
        let beat = (tick.get() as f64) / (PPQ as f64);
        let exact_frame = self.beat_to_sample(beat);
        round_f64_to_u64(exact_frame, rounding)
            .map(SampleFrame::new)
            .map_err(TempoMapError::from)
    }

    pub fn sample_to_tick(
        &self,
        frame: SampleFrame,
        rounding: RoundingMode,
    ) -> Result<Tick, TempoMapError> {
        if let Some(timebase) = self.constant_timebase {
            return timebase
                .sample_to_tick(frame, self.sample_rate, rounding)
                .map_err(TempoMapError::from);
        }
        let beat = self.sample_to_beat(frame.get() as f64);
        round_f64_to_u64(beat * (PPQ as f64), rounding)
            .map(Tick::new)
            .map_err(TempoMapError::from)
    }

    pub fn bpm_at_tick(&self, tick: Tick) -> f64 {
        self.tempo_map.bpm_at(tick)
    }

    pub fn bpm_at_beat(&self, beat: f64) -> f64 {
        if !beat.is_finite() || beat <= 0.0 {
            return self
                .segments
                .first()
                .map(|seg| seg.start_bpm)
                .unwrap_or(120.0);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.start_beat <= beat)
            .saturating_sub(1);
        let seg = self.segments[idx];
        if seg.curve == TempoCurve::Linear
            && let Some(end_beat) = seg.end_beat
            && end_beat > seg.start_beat
        {
            let ratio = ((beat - seg.start_beat) / (end_beat - seg.start_beat)).clamp(0.0, 1.0);
            return seg.start_bpm + (seg.end_bpm - seg.start_bpm) * ratio;
        }
        seg.start_bpm
    }

    pub fn bpm_at_sample(&self, frame: SampleFrame) -> f64 {
        if let Some(timebase) = self.constant_timebase {
            return bpm_milli_to_f64(timebase.bpm_milli());
        }
        let beat = self.sample_to_beat(frame.get() as f64);
        self.bpm_at_beat(beat)
    }

    pub fn time_signature_at(&self, tick: Tick) -> TimeSignature {
        self.tempo_map.time_signature_at(tick)
    }

    pub fn tick_to_bar_beat_tick(&self, tick: Tick) -> BarBeatTick {
        self.tempo_map.tick_to_bar_beat_tick(tick)
    }

    pub fn bar_beat_tick_to_tick(&self, pos: BarBeatTick) -> Result<Tick, TempoMapError> {
        self.tempo_map.bar_beat_tick_to_tick(pos)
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
