use serde::{Deserialize, Serialize};

use super::{CompileError, LookaheadClampPolicy, LookaheadSpec, LookaheadUnit, TempoSegment};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LookaheadClampDiagnostic {
    pub note_index: usize,
    pub note_id: u64,
    pub slot_id: u32,
    pub requested_sample: i64,
    pub clamped_sample: u64,
    pub truncated_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteTimingResult {
    pub ks_sample: u64,
    pub ks_tick: i64,
    pub note_start_sample: u64,
    pub note_start_tick: i64,
    pub note_end_sample: u64,
    pub clamp_diagnostic: Option<LookaheadClampDiagnostic>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ResolvedTempoSegment {
    start_tick: u64,
    end_tick: Option<u64>,
    start_bpm: f64,
    end_bpm: f64,
    start_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledTempoTimeline {
    segments: Vec<ResolvedTempoSegment>,
    ppq: u32,
    sample_rate: u32,
}

impl CompiledTempoTimeline {
    pub fn new(
        tempo_segments: &[TempoSegment],
        ppq: u32,
        sample_rate: u32,
    ) -> Result<Self, CompileError> {
        if tempo_segments.is_empty() {
            return Err(CompileError::EmptyTempoMap);
        }
        if ppq == 0 {
            return Err(CompileError::InvalidPpq(ppq));
        }
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(CompileError::InvalidSampleRate(sample_rate));
        }

        let mut sorted: Vec<(usize, TempoSegment)> =
            tempo_segments.iter().copied().enumerate().collect();
        sorted.sort_by_key(|(_, seg)| seg.start_tick);

        if sorted[0].1.start_tick != 0 {
            return Err(CompileError::InvalidTempoSegment {
                index: sorted[0].0,
                reason: "first tempo segment must start at tick 0".to_string(),
            });
        }

        let mut segments = Vec::with_capacity(sorted.len());
        let mut cumulative_sec = 0.0_f64;

        for pos in 0..sorted.len() {
            let (orig_idx, seg) = sorted[pos];
            if !seg.start_bpm.is_finite() || seg.start_bpm <= 0.0 || seg.start_bpm > 1000.0 {
                return Err(CompileError::InvalidTempoSegment {
                    index: orig_idx,
                    reason: "start_bpm must be finite and in (0, 1000]".to_string(),
                });
            }
            let end_bpm = seg.end_bpm.unwrap_or(seg.start_bpm);
            if !end_bpm.is_finite() || end_bpm <= 0.0 || end_bpm > 1000.0 {
                return Err(CompileError::InvalidTempoSegment {
                    index: orig_idx,
                    reason: "end_bpm must be finite and in (0, 1000]".to_string(),
                });
            }
            if seg.time_signature_num == 0 || seg.time_signature_den == 0 {
                return Err(CompileError::InvalidTempoSegment {
                    index: orig_idx,
                    reason: "time signature numerator and denominator must be > 0".to_string(),
                });
            }
            if pos > 0 && seg.start_tick <= sorted[pos - 1].1.start_tick {
                return Err(CompileError::InvalidTempoSegment {
                    index: orig_idx,
                    reason: "duplicate or non-increasing tempo segment start_tick".to_string(),
                });
            }

            let next_start_tick = sorted.get(pos + 1).map(|(_, next)| next.start_tick);
            let effective_end_bpm = if next_start_tick.is_some() {
                end_bpm
            } else {
                seg.start_bpm
            };

            let resolved = ResolvedTempoSegment {
                start_tick: seg.start_tick,
                end_tick: next_start_tick,
                start_bpm: seg.start_bpm,
                end_bpm: effective_end_bpm,
                start_sec: cumulative_sec,
            };

            if let Some(end_tick) = next_start_tick {
                let delta_ticks = end_tick - seg.start_tick;
                cumulative_sec += segment_duration_sec(&resolved, delta_ticks, ppq);
            }

            segments.push(resolved);
        }

        Ok(Self {
            segments,
            ppq,
            sample_rate,
        })
    }

    pub fn tick_to_seconds(&self, tick: u64) -> f64 {
        let seg_idx = match self
            .segments
            .binary_search_by_key(&tick, |seg| seg.start_tick)
        {
            Ok(idx) => idx,
            Err(insert_pos) => insert_pos.saturating_sub(1),
        };
        let seg = &self.segments[seg_idx];
        let local_ticks = tick.saturating_sub(seg.start_tick);
        seg.start_sec + segment_duration_sec(seg, local_ticks, self.ppq)
    }

    pub fn tick_to_sample_f64(&self, tick: u64) -> f64 {
        self.tick_to_seconds(tick) * f64::from(self.sample_rate)
    }

    pub fn tick_to_sample(&self, tick: u64) -> u64 {
        self.tick_to_sample_f64(tick).round().max(0.0) as u64
    }

    pub fn ticks_before_to_samples(&self, reference_tick: u64, delta_ticks: u32) -> i64 {
        let delta_u64 = u64::from(delta_ticks);
        if delta_u64 == 0 {
            return 0;
        }
        let ref_sample = self.tick_to_sample_f64(reference_tick);
        if reference_tick >= delta_u64 {
            let earlier_sample = self.tick_to_sample_f64(reference_tick - delta_u64);
            (ref_sample - earlier_sample).round() as i64
        } else {
            let pre_zero_ticks = delta_u64 - reference_tick;
            let initial_bpm = self.segments[0].start_bpm;
            let pre_zero_sec = (pre_zero_ticks as f64 / f64::from(self.ppq)) * (60.0 / initial_bpm);
            let total_samples = ref_sample + pre_zero_sec * f64::from(self.sample_rate);
            total_samples.round() as i64
        }
    }

    pub fn samples_to_ms(&self, samples: i64) -> f64 {
        (samples as f64) * 1000.0 / f64::from(self.sample_rate)
    }

    pub fn resolve_unit_to_samples(&self, unit: LookaheadUnit, reference_tick: u64) -> i64 {
        match unit {
            LookaheadUnit::Milliseconds(ms) => {
                ((ms * f64::from(self.sample_rate)) / 1000.0).round() as i64
            }
            LookaheadUnit::Samples(samples) => i64::from(samples),
            LookaheadUnit::Ticks(ticks) => self.ticks_before_to_samples(reference_tick, ticks),
        }
    }

    pub fn resolve_unit_to_ticks(&self, unit: LookaheadUnit, reference_tick: u64) -> i64 {
        match unit {
            LookaheadUnit::Ticks(ticks) => i64::from(ticks),
            LookaheadUnit::Milliseconds(ms) => {
                let bpm = self.bpm_at_tick(reference_tick);
                ((ms / 1000.0) * (bpm / 60.0) * f64::from(self.ppq)).round() as i64
            }
            LookaheadUnit::Samples(samples) => {
                let bpm = self.bpm_at_tick(reference_tick);
                let sec = f64::from(samples) / f64::from(self.sample_rate);
                (sec * (bpm / 60.0) * f64::from(self.ppq)).round() as i64
            }
        }
    }

    pub fn bpm_at_tick(&self, tick: u64) -> f64 {
        let seg_idx = match self
            .segments
            .binary_search_by_key(&tick, |seg| seg.start_tick)
        {
            Ok(idx) => idx,
            Err(insert_pos) => insert_pos.saturating_sub(1),
        };
        let seg = &self.segments[seg_idx];
        match seg.end_tick {
            Some(end_tick) if end_tick > seg.start_tick => {
                let span = (end_tick - seg.start_tick) as f64;
                let local = tick
                    .saturating_sub(seg.start_tick)
                    .min(end_tick - seg.start_tick) as f64;
                seg.start_bpm + (seg.end_bpm - seg.start_bpm) * (local / span)
            }
            _ => seg.start_bpm,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute_note_timing(
        &self,
        note_index: usize,
        note_id: u64,
        slot_id: u32,
        note_start_tick: u64,
        note_end_tick: u64,
        lookahead: &LookaheadSpec,
        floor_sample: u64,
    ) -> NoteTimingResult {
        let raw_note_sample = self.tick_to_sample(note_start_tick) as i64;
        let raw_end_sample = self.tick_to_sample(note_end_tick) as i64;
        let floor_i64 = floor_sample as i64;

        let pre_delay_samples =
            self.resolve_unit_to_samples(lookahead.note_pre_delay, note_start_tick);
        let requested_note_sample = raw_note_sample - pre_delay_samples;
        let clamped_note_sample = requested_note_sample.max(floor_i64) as u64;

        let pre_delay_ticks = self.resolve_unit_to_ticks(lookahead.note_pre_delay, note_start_tick);
        let shifted_note_tick = (note_start_tick as i64) - pre_delay_ticks;
        let ks_ref_tick = shifted_note_tick.max(0) as u64;

        let ks_lead_samples = self.resolve_unit_to_samples(lookahead.keyswitch_lead, ks_ref_tick);
        let requested_ks_from_note = (clamped_note_sample as i64) - ks_lead_samples;
        let clamped_ks_sample = requested_ks_from_note
            .max(floor_i64)
            .min(clamped_note_sample as i64) as u64;

        let ks_lead_ticks = self.resolve_unit_to_ticks(lookahead.keyswitch_lead, ks_ref_tick);
        let ks_tick = shifted_note_tick - ks_lead_ticks;

        let effective_shift = raw_note_sample - (clamped_note_sample as i64);
        let shifted_end_sample =
            (raw_end_sample - effective_shift).max((clamped_note_sample as i64) + 1) as u64;

        let clamp_diagnostic = match lookahead.clamp_policy {
            LookaheadClampPolicy::ClampAndWarn => {
                if requested_note_sample < floor_i64 {
                    let truncated_samples = floor_i64 - requested_note_sample;
                    Some(LookaheadClampDiagnostic {
                        note_index,
                        note_id,
                        slot_id,
                        requested_sample: requested_note_sample,
                        clamped_sample: floor_sample,
                        truncated_ms: self.samples_to_ms(truncated_samples),
                    })
                } else if requested_ks_from_note < floor_i64 {
                    let truncated_samples = floor_i64 - requested_ks_from_note;
                    Some(LookaheadClampDiagnostic {
                        note_index,
                        note_id,
                        slot_id,
                        requested_sample: requested_ks_from_note,
                        clamped_sample: floor_sample,
                        truncated_ms: self.samples_to_ms(truncated_samples),
                    })
                } else {
                    None
                }
            }
            LookaheadClampPolicy::ClampToFloor => None,
        };

        NoteTimingResult {
            ks_sample: clamped_ks_sample,
            ks_tick,
            note_start_sample: clamped_note_sample,
            note_start_tick: shifted_note_tick,
            note_end_sample: shifted_end_sample,
            clamp_diagnostic,
        }
    }
}

fn segment_duration_sec(seg: &ResolvedTempoSegment, local_ticks: u64, ppq: u32) -> f64 {
    if local_ticks == 0 {
        return 0.0;
    }
    let dt = local_ticks as f64;
    let ppq_f = f64::from(ppq);
    let bpm_diff = seg.end_bpm - seg.start_bpm;

    if let Some(end_tick) = seg.end_tick
        && bpm_diff.abs() > 1e-9
    {
        let span = (end_tick - seg.start_tick) as f64;
        if span > 0.0 {
            let bpm_at_dt = seg.start_bpm + bpm_diff * (dt / span);
            if bpm_at_dt > 0.0 {
                return (60.0 / ppq_f) * (span / bpm_diff) * (bpm_at_dt / seg.start_bpm).ln();
            }
        }
    }

    (dt / ppq_f) * (60.0 / seg.start_bpm)
}
