use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::config::{
    AudioToMidiConfig, DetectedTransient, RawNoteEvent, amplitude_to_velocity, frames_to_ticks,
};

const CQT_MIN_MIDI: u8 = 36;
const CQT_BIN_COUNT: usize = 60;
const BASE_HOP_SIZE: usize = 2048;
const HARMONIC_SUPPRESSION: [(usize, f64); 4] = [(12, 0.55), (19, 0.35), (24, 0.25), (28, 0.15)];

struct CqtBinKernel {
    cos: Vec<f64>,
    sin: Vec<f64>,
    inv_norm: f64,
}

struct CqtPlan {
    bins: Vec<CqtBinKernel>,
    max_window_len: usize,
}

impl CqtPlan {
    fn new(sample_rate_hz: u32) -> Self {
        let sr = f64::from(sample_rate_hz);
        let q = 1.0 / (2.0_f64.powf(1.0 / 12.0) - 1.0);
        let max_allowed = ((sr * 0.35).round() as usize).clamp(2048, 16384);
        let mut bins = Vec::with_capacity(CQT_BIN_COUNT);
        let mut max_window_len = 0usize;

        for idx in 0..CQT_BIN_COUNT {
            let midi = CQT_MIN_MIDI as f64 + idx as f64;
            let freq_hz = 440.0 * 2.0_f64.powf((midi - 69.0) / 12.0);
            let win_len = ((q * sr / freq_hz).round() as usize).clamp(64, max_allowed);
            if win_len > max_window_len {
                max_window_len = win_len;
            }
            let mut cos_tab = Vec::with_capacity(win_len);
            let mut sin_tab = Vec::with_capacity(win_len);
            let mut win_sum = 0.0;
            let omega = 2.0 * PI * freq_hz / sr;
            let win_step = 2.0 * PI / (win_len as f64);

            for n in 0..win_len {
                let hann = 0.5 * (1.0 - (win_step * (n as f64)).cos());
                win_sum += hann;
                let phase = omega * (n as f64);
                cos_tab.push(hann * phase.cos());
                sin_tab.push(hann * phase.sin());
            }
            let inv_norm = if win_sum > 1e-12 { 2.0 / win_sum } else { 0.0 };
            bins.push(CqtBinKernel {
                cos: cos_tab,
                sin: sin_tab,
                inv_norm,
            });
        }

        Self {
            bins,
            max_window_len,
        }
    }

    fn compute_frame_magnitudes(&self, samples: &[f64], center: usize) -> [f64; CQT_BIN_COUNT] {
        let mut mags = [0.0_f64; CQT_BIN_COUNT];
        for (idx, kernel) in self.bins.iter().enumerate() {
            let len = kernel.cos.len();
            let half = len / 2;
            let start_signed = center as isize - half as isize;
            let mut re = 0.0;
            let mut im = 0.0;
            let n_start = if start_signed < 0 {
                (-start_signed) as usize
            } else {
                0
            };
            let n_end = if start_signed + (len as isize) > (samples.len() as isize) {
                (samples.len() as isize - start_signed).max(0) as usize
            } else {
                len
            };
            for n in n_start..n_end {
                let sample_idx = (start_signed + n as isize) as usize;
                let s = samples[sample_idx];
                re += s * kernel.cos[n];
                im -= s * kernel.sin[n];
            }
            mags[idx] = re.hypot(im) * kernel.inv_norm;
        }
        mags
    }
}

fn is_local_peak(spectrum: &[f64; CQT_BIN_COUNT], idx: usize) -> bool {
    let v = spectrum[idx];
    let left_ok = idx == 0 || v >= spectrum[idx - 1];
    let right_ok = idx + 1 >= CQT_BIN_COUNT || v >= spectrum[idx + 1];
    left_ok && right_ok
}

fn pick_frame_pitches(
    mags: &[f64; CQT_BIN_COUNT],
    sensitivity: f64,
    max_polyphony: u8,
) -> Vec<(u8, f64)> {
    let mut max_mag = 0.0_f64;
    for &m in mags {
        if m > max_mag {
            max_mag = m;
        }
    }

    let sens = sensitivity.clamp(0.0, 1.0);
    let abs_floor = 0.012 + (1.0 - sens) * 0.045;
    if max_mag < abs_floor {
        return Vec::new();
    }

    let rel_thresh = (0.34 - 0.24 * sens).clamp(0.08, 0.40);
    let frame_thresh = (max_mag * rel_thresh).max(abs_floor);

    let mut residual = *mags;
    let mut selected: Vec<(u8, f64)> = Vec::with_capacity(usize::from(max_polyphony));

    for _ in 0..usize::from(max_polyphony) {
        let mut best_idx: Option<usize> = None;
        let mut best_val = 0.0_f64;

        for (idx, &v) in residual.iter().enumerate() {
            if v < frame_thresh || !is_local_peak(mags, idx) {
                continue;
            }
            let better = match best_idx {
                None => true,
                Some(prev_idx) => match v.total_cmp(&best_val) {
                    std::cmp::Ordering::Greater => true,
                    std::cmp::Ordering::Equal => idx < prev_idx,
                    std::cmp::Ordering::Less => false,
                },
            };
            if better {
                best_idx = Some(idx);
                best_val = v;
            }
        }

        let Some(chosen) = best_idx else {
            break;
        };

        selected.push((CQT_MIN_MIDI + chosen as u8, best_val));
        residual[chosen] = 0.0;

        for &(offset, alpha) in &HARMONIC_SUPPRESSION {
            let harm_idx = chosen + offset;
            if harm_idx < CQT_BIN_COUNT {
                residual[harm_idx] = (residual[harm_idx] - alpha * best_val).max(0.0);
            }
        }
    }

    selected.sort_by_key(|&(pitch, _)| pitch);
    selected
}

struct ActiveHarmonyNote {
    start_frame: usize,
    last_seen_frame: usize,
    missed_frames: usize,
    amp_sum: f64,
    amp_count: usize,
    peak_amp: f64,
}

pub(crate) fn extract_harmony(
    samples: &[f64],
    sample_rate_hz: u32,
    config: &AudioToMidiConfig,
) -> (Vec<RawNoteEvent>, Vec<DetectedTransient>) {
    let scale = if sample_rate_hz > 48_000 { 2 } else { 1 };
    let hop = BASE_HOP_SIZE * scale;
    let plan = CqtPlan::new(sample_rate_hz);
    let _ = plan.max_window_len;

    if samples.len() < hop {
        return (Vec::new(), Vec::new());
    }

    let num_frames = (samples.len() + hop / 2) / hop;
    let mut active: BTreeMap<u8, ActiveHarmonyNote> = BTreeMap::new();
    let mut notes = Vec::new();
    let mut transient_frames: BTreeMap<usize, f64> = BTreeMap::new();

    let ctx = HarmonyEmitCtx {
        hop,
        total_samples: samples.len(),
        sample_rate_hz,
        bpm_milli: config.target_bpm_milli,
    };

    for frame_idx in 0..num_frames {
        let center = (frame_idx * hop + hop / 2).min(samples.len().saturating_sub(1));
        let mags = plan.compute_frame_magnitudes(samples, center);
        let picked = pick_frame_pitches(&mags, config.sensitivity, config.max_polyphony);

        let mut seen_this_frame: BTreeMap<u8, f64> = BTreeMap::new();
        for (pitch, amp) in picked {
            seen_this_frame.insert(pitch, amp);
        }

        let mut to_close = Vec::new();
        for (&pitch, state) in &mut active {
            if let Some(&amp) = seen_this_frame.get(&pitch) {
                state.last_seen_frame = frame_idx;
                state.missed_frames = 0;
                state.amp_sum += amp;
                state.amp_count += 1;
                if amp > state.peak_amp {
                    state.peak_amp = amp;
                }
            } else {
                state.missed_frames += 1;
                if state.missed_frames > 1 {
                    to_close.push(pitch);
                }
            }
        }

        for pitch in to_close {
            if let Some(state) = active.remove(&pitch) {
                emit_harmony_note(pitch, &state, &ctx, &mut notes, &mut transient_frames);
            }
        }

        for (pitch, amp) in seen_this_frame {
            active.entry(pitch).or_insert(ActiveHarmonyNote {
                start_frame: frame_idx,
                last_seen_frame: frame_idx,
                missed_frames: 0,
                amp_sum: amp,
                amp_count: 1,
                peak_amp: amp,
            });
        }

        let max_poly = usize::from(config.max_polyphony);
        while active.len() > max_poly {
            let evict_pitch = active
                .iter()
                .filter(|(_, state)| state.missed_frames > 0)
                .min_by(|(p_a, a), (p_b, b)| {
                    b.missed_frames
                        .cmp(&a.missed_frames)
                        .then_with(|| a.peak_amp.total_cmp(&b.peak_amp))
                        .then_with(|| p_a.cmp(p_b))
                })
                .map(|(&p, _)| p);
            let Some(pitch) = evict_pitch else {
                break;
            };
            if let Some(state) = active.remove(&pitch) {
                emit_harmony_note(pitch, &state, &ctx, &mut notes, &mut transient_frames);
            }
        }
    }

    let remaining: Vec<(u8, ActiveHarmonyNote)> = active.into_iter().collect();
    for (pitch, state) in remaining {
        emit_harmony_note(pitch, &state, &ctx, &mut notes, &mut transient_frames);
    }

    let sr = f64::from(sample_rate_hz);
    let transients = transient_frames
        .into_iter()
        .map(|(frame_sample, peak_amp)| DetectedTransient {
            frame_index: frame_sample,
            time_seconds: (frame_sample as f64) / sr,
            tick: frames_to_ticks(frame_sample, sample_rate_hz, config.target_bpm_milli),
            strength: (peak_amp / 0.5).clamp(0.0, 1.0),
            drum_kind: None,
        })
        .collect();

    (notes, transients)
}

struct HarmonyEmitCtx {
    hop: usize,
    total_samples: usize,
    sample_rate_hz: u32,
    bpm_milli: u32,
}

fn emit_harmony_note(
    pitch: u8,
    state: &ActiveHarmonyNote,
    ctx: &HarmonyEmitCtx,
    notes: &mut Vec<RawNoteEvent>,
    transient_frames: &mut BTreeMap<usize, f64>,
) {
    let start_sample = (state.start_frame * ctx.hop).min(ctx.total_samples);
    let end_sample = ((state.last_seen_frame + 1) * ctx.hop).min(ctx.total_samples);
    let start_tick = frames_to_ticks(start_sample, ctx.sample_rate_hz, ctx.bpm_milli);
    let end_tick = frames_to_ticks(end_sample, ctx.sample_rate_hz, ctx.bpm_milli);
    let duration_ticks = end_tick.saturating_sub(start_tick).max(1);
    let mean_amp = if state.amp_count > 0 {
        state.amp_sum / (state.amp_count as f64)
    } else {
        state.peak_amp
    };
    let velocity = amplitude_to_velocity(mean_amp);
    notes.push(RawNoteEvent {
        start_tick,
        duration_ticks,
        pitch,
        velocity,
    });
    transient_frames
        .entry(start_sample)
        .and_modify(|prev| {
            if state.peak_amp > *prev {
                *prev = state.peak_amp;
            }
        })
        .or_insert(state.peak_amp);
}
