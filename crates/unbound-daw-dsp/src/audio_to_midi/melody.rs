use super::config::{
    AudioToMidiConfig, DetectedTransient, RawNoteEvent, amplitude_to_velocity, frames_to_ticks,
};

const MIN_F0_HZ: f64 = 65.0;
const MAX_F0_HZ: f64 = 1400.0;
const BASE_WINDOW_SIZE: usize = 2048;
const BASE_HOP_SIZE: usize = 256;
const YIN_THRESHOLD: f64 = 0.15;
const YIN_MAX_THRESHOLD: f64 = 0.35;
const PITCH_SPLIT_SEMITONES: f64 = 0.65;

fn hz_to_midi_f64(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn cmndf_pitch_hz(frame: &[f64], sample_rate_hz: f64) -> Option<f64> {
    let half = frame.len() / 2;
    if half < 32 {
        return None;
    }
    let tau_min = ((sample_rate_hz / MAX_F0_HZ).floor() as usize).max(2);
    let tau_max = ((sample_rate_hz / MIN_F0_HZ).ceil() as usize).min(half - 1);
    if tau_max <= tau_min + 1 {
        return None;
    }

    let mut diff = vec![0.0_f64; tau_max + 1];
    for tau in 1..=tau_max {
        let mut sum = 0.0;
        for j in 0..half {
            let delta = frame[j] - frame[j + tau];
            sum += delta * delta;
        }
        diff[tau] = sum;
    }

    let mut cmndf = vec![1.0_f64; tau_max + 1];
    let mut running_sum = 0.0;
    for tau in 1..=tau_max {
        running_sum += diff[tau];
        if running_sum > 1e-18 {
            cmndf[tau] = diff[tau] * (tau as f64) / running_sum;
        } else {
            cmndf[tau] = 1.0;
        }
    }

    let mut chosen_tau: Option<usize> = None;
    let mut tau = tau_min;
    while tau < tau_max {
        if cmndf[tau] < YIN_THRESHOLD {
            while tau + 1 < tau_max && cmndf[tau + 1] <= cmndf[tau] {
                tau += 1;
            }
            chosen_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let best_tau = match chosen_tau {
        Some(t) => t,
        None => {
            let mut min_tau = tau_min;
            let mut min_val = cmndf[tau_min];
            for (t, &v) in cmndf.iter().enumerate().take(tau_max + 1).skip(tau_min + 1) {
                if v < min_val {
                    min_val = v;
                    min_tau = t;
                }
            }
            if min_val < YIN_MAX_THRESHOLD {
                min_tau
            } else {
                return None;
            }
        }
    };

    let refined_tau = if best_tau > 1 && best_tau < tau_max {
        let y0 = cmndf[best_tau - 1];
        let y1 = cmndf[best_tau];
        let y2 = cmndf[best_tau + 1];
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-12 {
            let shift = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
            (best_tau as f64) + shift
        } else {
            best_tau as f64
        }
    } else {
        best_tau as f64
    };

    if refined_tau <= 0.0 || !refined_tau.is_finite() {
        return None;
    }
    let f0 = sample_rate_hz / refined_tau;
    if (MIN_F0_HZ..=MAX_F0_HZ).contains(&f0) {
        Some(f0)
    } else {
        None
    }
}

fn median3(a: f64, b: f64, c: f64) -> f64 {
    let mut vals = [a, b, c];
    vals.sort_by(f64::total_cmp);
    vals[1]
}

fn slice_rms(slice: &[f64]) -> f64 {
    if slice.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &x in slice {
        sum += x * x;
    }
    (sum / (slice.len() as f64)).sqrt()
}

fn median_f64(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 60.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        0.5 * (sorted[mid - 1] + sorted[mid])
    }
}

struct MelodyFrame {
    center_sample: usize,
    rms: f64,
    midi: Option<f64>,
}

struct ActiveSegment {
    start_sample: usize,
    end_sample: usize,
    pitches: Vec<f64>,
    rms_sum: f64,
    rms_count: usize,
    min_rms_after_peak: f64,
    peak_rms: f64,
    frames_in_segment: usize,
}

impl ActiveSegment {
    fn new(start_sample: usize, pitch: f64, rms: f64) -> Self {
        Self {
            start_sample,
            end_sample: start_sample,
            pitches: vec![pitch],
            rms_sum: rms,
            rms_count: 1,
            min_rms_after_peak: rms,
            peak_rms: rms,
            frames_in_segment: 1,
        }
    }

    fn current_midi(&self) -> f64 {
        let tail_start = self.pitches.len().saturating_sub(5);
        median_f64(&self.pitches[tail_start..])
    }

    fn push(&mut self, end_sample: usize, pitch: f64, rms: f64) {
        self.end_sample = end_sample;
        self.pitches.push(pitch);
        self.rms_sum += rms;
        self.rms_count += 1;
        if rms > self.peak_rms {
            self.peak_rms = rms;
            self.min_rms_after_peak = rms;
        } else if rms < self.min_rms_after_peak {
            self.min_rms_after_peak = rms;
        }
        self.frames_in_segment += 1;
    }

    fn finalize(self, sample_rate_hz: u32, bpm_milli: u32) -> (RawNoteEvent, DetectedTransient) {
        let start_tick = frames_to_ticks(self.start_sample, sample_rate_hz, bpm_milli);
        let end_tick = frames_to_ticks(self.end_sample, sample_rate_hz, bpm_milli);
        let duration_ticks = end_tick.saturating_sub(start_tick).max(1);
        let median_midi = median_f64(&self.pitches).round().clamp(0.0, 127.0) as u8;
        let mean_rms = if self.rms_count > 0 {
            self.rms_sum / (self.rms_count as f64)
        } else {
            0.0
        };
        let velocity = amplitude_to_velocity(mean_rms);
        let sr = f64::from(sample_rate_hz);
        let transient = DetectedTransient {
            frame_index: self.start_sample,
            time_seconds: (self.start_sample as f64) / sr,
            tick: start_tick,
            strength: (self.peak_rms / 0.5).clamp(0.0, 1.0),
            drum_kind: None,
        };
        let note = RawNoteEvent {
            start_tick,
            duration_ticks,
            pitch: median_midi,
            velocity,
        };
        (note, transient)
    }
}

pub(crate) fn extract_melody(
    samples: &[f64],
    sample_rate_hz: u32,
    config: &AudioToMidiConfig,
) -> (Vec<RawNoteEvent>, Vec<DetectedTransient>) {
    let sr = f64::from(sample_rate_hz);
    let scale = if sample_rate_hz > 48_000 { 2 } else { 1 };
    let win_size = BASE_WINDOW_SIZE * scale;
    let hop_size = BASE_HOP_SIZE * scale;

    if samples.len() < win_size {
        return (Vec::new(), Vec::new());
    }

    let sens = config.sensitivity.clamp(0.0, 1.0);
    let rms_gate = 0.002 + (1.0 - sens) * 0.032;

    let mut frames = Vec::new();
    let mut center = hop_size / 2;
    while center < samples.len() {
        let rms_start = center.saturating_sub(hop_size / 2);
        let rms_end = (center + hop_size / 2).min(samples.len());
        let rms = slice_rms(&samples[rms_start..rms_end]);

        let midi = if rms >= rms_gate {
            let pitch_start = if center + win_size <= samples.len() {
                center
            } else {
                samples.len().saturating_sub(win_size)
            };
            let pitch_end = (pitch_start + win_size).min(samples.len());
            cmndf_pitch_hz(&samples[pitch_start..pitch_end], sr).map(hz_to_midi_f64)
        } else {
            None
        };

        frames.push(MelodyFrame {
            center_sample: center,
            rms,
            midi,
        });
        center += hop_size;
    }

    let mut filtered_midi: Vec<Option<f64>> = vec![None; frames.len()];
    for i in 0..frames.len() {
        let curr = match frames[i].midi {
            Some(v) => v,
            None => continue,
        };
        let prev = if i > 0 { frames[i - 1].midi } else { None };
        let next = if i + 1 < frames.len() {
            frames[i + 1].midi
        } else {
            None
        };
        filtered_midi[i] = Some(match (prev, next) {
            (Some(a), Some(c)) => median3(a, curr, c),
            (Some(a), None) => {
                if (curr - a).abs() > 11.0 {
                    a
                } else {
                    curr
                }
            }
            (None, Some(c)) => {
                if (curr - c).abs() > 11.0 {
                    c
                } else {
                    curr
                }
            }
            (None, None) => curr,
        });
    }

    let min_rearticulate_frames = ((sr * 0.045) / (hop_size as f64)).round() as usize;
    let mut notes = Vec::new();
    let mut transients = Vec::new();
    let mut active: Option<ActiveSegment> = None;

    for (idx, frame) in frames.iter().enumerate() {
        let pitch_opt = filtered_midi[idx];
        let prev_rms = if idx > 0 { frames[idx - 1].rms } else { 0.0 };

        match (active.take(), pitch_opt) {
            (None, Some(pitch)) => {
                let seg_start = frame.center_sample.saturating_sub(hop_size / 2);
                let mut seg = ActiveSegment::new(seg_start, pitch, frame.rms);
                seg.end_sample = (frame.center_sample + hop_size / 2).min(samples.len());
                active = Some(seg);
            }
            (Some(mut seg), Some(pitch)) => {
                let ref_midi = seg.current_midi();
                let pitch_changed = (pitch - ref_midi).abs() >= PITCH_SPLIT_SEMITONES;
                let energy_reattack = seg.frames_in_segment >= min_rearticulate_frames
                    && frame.rms > seg.min_rms_after_peak * 2.2
                    && frame.rms > prev_rms * 1.45;

                if pitch_changed || energy_reattack {
                    let split_sample = frame.center_sample.saturating_sub(hop_size / 2);
                    seg.end_sample = split_sample.max(seg.start_sample + 1);
                    let (note, tr) = seg.finalize(sample_rate_hz, config.target_bpm_milli);
                    notes.push(note);
                    transients.push(tr);

                    let mut next_seg = ActiveSegment::new(split_sample, pitch, frame.rms);
                    next_seg.end_sample = (frame.center_sample + hop_size / 2).min(samples.len());
                    active = Some(next_seg);
                } else {
                    let next_end = (frame.center_sample + hop_size / 2).min(samples.len());
                    seg.push(next_end, pitch, frame.rms);
                    active = Some(seg);
                }
            }
            (Some(seg), None) => {
                let (note, tr) = seg.finalize(sample_rate_hz, config.target_bpm_milli);
                notes.push(note);
                transients.push(tr);
            }
            (None, None) => {}
        }
    }

    if let Some(seg) = active {
        let (note, tr) = seg.finalize(sample_rate_hz, config.target_bpm_milli);
        notes.push(note);
        transients.push(tr);
    }

    (notes, transients)
}
