use core::f64::consts::PI;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{DeterministicRng, RenderSeed};

use super::analyzer::{BeatGridInput, HarmonyAnalyzer, HarmonyRecognitionConfig};
use super::{ChordLabel, HarmonyAnalysisError, RecognizedChordQuality};

pub const BENCHMARK_MIN_ACCURACY: f64 = 0.92;
const BENCHMARK_SAMPLE_RATE_HZ: u32 = 44_100;
const BENCHMARK_BPM: f64 = 120.0;
const NOISE_MINUS_30_DB_GAIN: f64 = 0.031_622_776_601_683_79;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthTimbre {
    PianoAdditive,
    SoftPad,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgressionSpec {
    pub name: String,
    pub chords: Vec<ChordLabel>,
    pub include_sevenths: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyBenchmarkReport {
    pub triad_inversion_accuracy: f64,
    pub progression_accuracy: f64,
    pub overall_accuracy: f64,
    pub total_evaluated_units: usize,
    pub correct_units: usize,
    pub case_results: BTreeMap<String, f64>,
}

pub fn default_progressions() -> Vec<ProgressionSpec> {
    vec![
        ProgressionSpec {
            name: String::from("I-V-vi-IV"),
            chords: vec![
                ChordLabel::chord(0, RecognizedChordQuality::Major),
                ChordLabel::chord(7, RecognizedChordQuality::Major),
                ChordLabel::chord(9, RecognizedChordQuality::Minor),
                ChordLabel::chord(5, RecognizedChordQuality::Major),
            ],
            include_sevenths: false,
        },
        ProgressionSpec {
            name: String::from("ii-V-I-vi"),
            chords: vec![
                ChordLabel::chord(2, RecognizedChordQuality::Minor),
                ChordLabel::chord(7, RecognizedChordQuality::Major),
                ChordLabel::chord(0, RecognizedChordQuality::Major),
                ChordLabel::chord(9, RecognizedChordQuality::Minor),
            ],
            include_sevenths: false,
        },
        ProgressionSpec {
            name: String::from("i-bVII-bVI-V"),
            chords: vec![
                ChordLabel::chord(9, RecognizedChordQuality::Minor),
                ChordLabel::chord(7, RecognizedChordQuality::Major),
                ChordLabel::chord(5, RecognizedChordQuality::Major),
                ChordLabel::chord(4, RecognizedChordQuality::Major),
            ],
            include_sevenths: false,
        },
        ProgressionSpec {
            name: String::from("I-vi-IV-V"),
            chords: vec![
                ChordLabel::chord(0, RecognizedChordQuality::Major),
                ChordLabel::chord(9, RecognizedChordQuality::Minor),
                ChordLabel::chord(5, RecognizedChordQuality::Major),
                ChordLabel::chord(7, RecognizedChordQuality::Major),
            ],
            include_sevenths: false,
        },
        ProgressionSpec {
            name: String::from("I-IV-V-I"),
            chords: vec![
                ChordLabel::chord(7, RecognizedChordQuality::Major),
                ChordLabel::chord(0, RecognizedChordQuality::Major),
                ChordLabel::chord(2, RecognizedChordQuality::Major),
                ChordLabel::chord(7, RecognizedChordQuality::Major),
            ],
            include_sevenths: false,
        },
        ProgressionSpec {
            name: String::from("ii7-V7-Imaj7-VI7"),
            chords: vec![
                ChordLabel::chord(2, RecognizedChordQuality::Minor7),
                ChordLabel::chord(7, RecognizedChordQuality::Dominant7),
                ChordLabel::chord(0, RecognizedChordQuality::Major7),
                ChordLabel::chord(9, RecognizedChordQuality::Dominant7),
            ],
            include_sevenths: true,
        },
    ]
}

pub fn chord_voicing_midi(label: ChordLabel, base_octave_midi: u8, inversion: u8) -> Vec<u8> {
    let ChordLabel::Chord { root, quality } = label else {
        return Vec::new();
    };
    let intervals = quality.intervals();
    let mut notes: Vec<u8> = intervals
        .iter()
        .map(|&iv| {
            base_octave_midi
                .saturating_add(root % 12)
                .saturating_add(iv)
        })
        .collect();

    let inv_steps = usize::from(inversion) % notes.len().max(1);
    for note in notes.iter_mut().take(inv_steps) {
        *note = note.saturating_add(12);
    }
    notes.sort_unstable();
    notes
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SynthSequenceParams {
    pub beats_per_chord: usize,
    pub bpm: f64,
    pub sample_rate_hz: u32,
    pub timbre: SynthTimbre,
    pub detune_cents: f64,
    pub noise_gain: f64,
    pub seed: u64,
}

pub fn synthesize_chord_sequence(
    chords_with_inversions: &[(ChordLabel, u8)],
    params: SynthSequenceParams,
) -> (Vec<f32>, Vec<usize>) {
    let beat_samples = ((60.0 / params.bpm) * f64::from(params.sample_rate_hz))
        .round()
        .max(1.0) as usize;
    let chord_samples = beat_samples * params.beats_per_chord.max(1);
    let total_beats = chords_with_inversions.len() * params.beats_per_chord.max(1);
    let total_samples = chord_samples * chords_with_inversions.len();

    let mut buffer = vec![0.0_f32; total_samples];
    let mut boundaries = Vec::with_capacity(total_beats + 1);
    for b in 0..=total_beats {
        boundaries.push(b * beat_samples);
    }

    let mut rng = DeterministicRng::from_seed(RenderSeed::new(params.seed));
    let sr_f64 = f64::from(params.sample_rate_hz);
    let detune_ratio = 2.0_f64.powf(params.detune_cents / 1200.0);

    for (chord_idx, &(label, inversion)) in chords_with_inversions.iter().enumerate() {
        let notes = chord_voicing_midi(label, 48, inversion);
        let start = chord_idx * chord_samples;
        let end = start + chord_samples;
        let note_count = notes.len().max(1) as f64;

        for (local_i, sample_slot) in buffer[start..end].iter_mut().enumerate() {
            let t = (local_i as f64) / sr_f64;
            let dur = (chord_samples as f64) / sr_f64;
            let env = evaluate_adsr_envelope(t, dur, params.timbre);
            let mut acc = 0.0_f64;

            for &midi in &notes {
                let f0 = 440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0) * detune_ratio;
                acc += evaluate_timbre_sample(f0, t, params.timbre);
            }

            let signal = (acc / note_count) * env * 0.55;
            let noise = if params.noise_gain > 0.0 {
                rng.next_f64_bipolar() * params.noise_gain
            } else {
                0.0
            };
            *sample_slot = (signal + noise).clamp(-1.0, 1.0) as f32;
        }
    }

    (buffer, boundaries)
}

pub fn run_whitebox_harmony_benchmark() -> Result<HarmonyBenchmarkReport, HarmonyAnalysisError> {
    let triad_cfg = HarmonyRecognitionConfig::for_sample_rate(BENCHMARK_SAMPLE_RATE_HZ)?
        .with_include_sevenths(false);
    let seventh_cfg = HarmonyRecognitionConfig::for_sample_rate(BENCHMARK_SAMPLE_RATE_HZ)?
        .with_include_sevenths(true);

    let triad_analyzer = HarmonyAnalyzer::new(triad_cfg)?;
    let seventh_analyzer = HarmonyAnalyzer::new(seventh_cfg)?;

    let mut case_results = BTreeMap::new();
    let mut triad_correct = 0usize;
    let mut triad_total = 0usize;

    let mut all_triads = Vec::with_capacity(24);
    for root in 0..12u8 {
        all_triads.push(ChordLabel::chord(root, RecognizedChordQuality::Major));
    }
    for root in 0..12u8 {
        all_triads.push(ChordLabel::chord(root, RecognizedChordQuality::Minor));
    }

    for inversion in 0..3u8 {
        let mut inv_correct = 0usize;
        let mut inv_total = 0usize;

        for (idx, &chord) in all_triads.iter().enumerate() {
            let seq = [(chord, inversion)];
            let (pcm, boundaries) = synthesize_chord_sequence(
                &seq,
                SynthSequenceParams {
                    beats_per_chord: 2,
                    bpm: BENCHMARK_BPM,
                    sample_rate_hz: BENCHMARK_SAMPLE_RATE_HZ,
                    timbre: SynthTimbre::PianoAdditive,
                    detune_cents: 0.0,
                    noise_gain: NOISE_MINUS_30_DB_GAIN,
                    seed: 0x484_0001_u64.wrapping_add((u64::from(inversion) << 8) | (idx as u64)),
                },
            );
            let res = triad_analyzer.analyze_mono(
                &pcm,
                BeatGridInput::ExplicitSamples {
                    boundaries: &boundaries,
                    bpm: BENCHMARK_BPM,
                },
            )?;
            for pred in &res.beat_chords {
                inv_total += 1;
                if pred.chord == chord {
                    inv_correct += 1;
                }
            }
        }

        triad_correct += inv_correct;
        triad_total += inv_total;
        let acc = if inv_total > 0 {
            (inv_correct as f64) / (inv_total as f64)
        } else {
            0.0
        };
        case_results.insert(format!("triads_24_inv_{inversion}"), acc);
    }

    let mut prog_correct = 0usize;
    let mut prog_total = 0usize;

    for (p_idx, spec) in default_progressions().iter().enumerate() {
        let seq: Vec<(ChordLabel, u8)> = spec
            .chords
            .iter()
            .enumerate()
            .map(|(i, &c)| (c, (i as u8) % 2))
            .collect();
        let (pcm, boundaries) = synthesize_chord_sequence(
            &seq,
            SynthSequenceParams {
                beats_per_chord: 4,
                bpm: BENCHMARK_BPM,
                sample_rate_hz: BENCHMARK_SAMPLE_RATE_HZ,
                timbre: SynthTimbre::PianoAdditive,
                detune_cents: 0.0,
                noise_gain: NOISE_MINUS_30_DB_GAIN,
                seed: 0x484_1000_u64.wrapping_add(p_idx as u64),
            },
        );
        let analyzer = if spec.include_sevenths {
            &seventh_analyzer
        } else {
            &triad_analyzer
        };
        let res = analyzer.analyze_mono(
            &pcm,
            BeatGridInput::ExplicitSamples {
                boundaries: &boundaries,
                bpm: BENCHMARK_BPM,
            },
        )?;

        let mut case_ok = 0usize;
        let mut case_tot = 0usize;
        for (beat_idx, pred) in res.beat_chords.iter().enumerate() {
            let expected_idx = (beat_idx / 4).min(spec.chords.len() - 1);
            case_tot += 1;
            if pred.chord == spec.chords[expected_idx] {
                case_ok += 1;
            }
        }

        prog_correct += case_ok;
        prog_total += case_tot;
        let acc = if case_tot > 0 {
            (case_ok as f64) / (case_tot as f64)
        } else {
            0.0
        };
        case_results.insert(format!("progression_{}", spec.name), acc);
    }

    let total_evaluated_units = triad_total + prog_total;
    let correct_units = triad_correct + prog_correct;
    let triad_inversion_accuracy = if triad_total > 0 {
        (triad_correct as f64) / (triad_total as f64)
    } else {
        0.0
    };
    let progression_accuracy = if prog_total > 0 {
        (prog_correct as f64) / (prog_total as f64)
    } else {
        0.0
    };
    let overall_accuracy = if total_evaluated_units > 0 {
        (correct_units as f64) / (total_evaluated_units as f64)
    } else {
        0.0
    };

    Ok(HarmonyBenchmarkReport {
        triad_inversion_accuracy,
        progression_accuracy,
        overall_accuracy,
        total_evaluated_units,
        correct_units,
        case_results,
    })
}

fn evaluate_adsr_envelope(t: f64, duration: f64, timbre: SynthTimbre) -> f64 {
    let (attack, decay, sustain, release) = match timbre {
        SynthTimbre::PianoAdditive => (0.012, 0.18, 0.65, 0.05),
        SynthTimbre::SoftPad => (0.08, 0.15, 0.85, 0.08),
    };
    let release_start = (duration - release).max(attack);
    let base = if t < attack {
        t / attack
    } else if t < attack + decay {
        let p = (t - attack) / decay;
        1.0 - p * (1.0 - sustain)
    } else {
        sustain
    };

    if t > release_start && release > 0.0 {
        let p = ((t - release_start) / release).clamp(0.0, 1.0);
        base * (1.0 - p)
    } else {
        base
    }
}

fn evaluate_timbre_sample(f0: f64, t: f64, timbre: SynthTimbre) -> f64 {
    let (harmonics, decay_base) = match timbre {
        SynthTimbre::PianoAdditive => (6usize, 0.58_f64),
        SynthTimbre::SoftPad => (4usize, 0.42_f64),
    };
    let mut sum = 0.0_f64;
    let mut weight_sum = 0.0_f64;
    for h in 1..=harmonics {
        let w = decay_base.powi((h - 1) as i32);
        sum += w * (2.0 * PI * f0 * (h as f64) * t).sin();
        weight_sum += w;
    }
    if weight_sum > 0.0 {
        sum / weight_sum
    } else {
        0.0
    }
}
