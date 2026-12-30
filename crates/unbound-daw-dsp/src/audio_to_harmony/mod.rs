pub mod analyzer;
pub mod beat_sync;
pub mod benchmark;
pub mod chromagram;
pub mod cqt;
pub mod hmm_viterbi;

#[cfg(test)]
mod tests;

use core::cmp::Ordering;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use analyzer::{
    BeatChordPrediction, BeatGridInput, HarmonyAnalysisResult, HarmonyAnalyzer,
    HarmonyRecognitionConfig,
};
pub use beat_sync::{
    BeatChromaFrame, BeatSubdivision, BeatSyncChromagram, aggregate_beat_sync_chromagram,
    build_auto_beat_boundaries, build_tempo_map_beat_boundaries,
};
pub use benchmark::{
    BENCHMARK_MIN_ACCURACY, HarmonyBenchmarkReport, ProgressionSpec, SynthSequenceParams,
    SynthTimbre, default_progressions, run_whitebox_harmony_benchmark, synthesize_chord_sequence,
};
pub use chromagram::{
    CHROMA_BINS, ChromaFrame, Chromagram, ChromagramConfig, TuningMode, estimate_tuning_cents,
    extract_chromagram,
};
pub use cqt::{
    CQT_DEFAULT_BINS_PER_SEMITONE, CQT_MAX_MIDI, CQT_MIN_MIDI, CQT_SEMITONE_COUNT, CqtConfig,
    CqtFrame, CqtKernelPlan, CqtSpectrogram, SUPPORTED_SAMPLE_RATES,
};
pub use hmm_viterbi::{
    EstimatedKey, HMM_STATE_COUNT, HMM_TRIAD_STATE_COUNT, HarmonyChordSegment, HmmConfig,
    ViterbiDecodeOutput, chord_template, decode_viterbi_chords, estimate_global_key,
    state_to_chord_label,
};

#[derive(Debug, Error, Clone, PartialEq)]
pub enum HarmonyAnalysisError {
    #[error("unsupported sample rate {0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("invalid hop size {0}")]
    InvalidHopSize(usize),
    #[error("invalid bins per semitone {0}")]
    InvalidBinsPerSemitone(usize),
    #[error("invalid reference frequency {0}")]
    InvalidReferenceFrequency(f64),
    #[error("invalid parameter '{name}': {reason}")]
    InvalidParameter {
        name: &'static str,
        reason: &'static str,
    },
    #[error("empty audio buffer")]
    EmptyAudio,
    #[error("interleaved stereo buffer must have even length, got {0}")]
    OddStereoLength(usize),
    #[error("invalid beat boundaries")]
    InvalidBeatBoundaries,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecognizedChordQuality {
    Major,
    Minor,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
}

impl RecognizedChordQuality {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
        }
    }

    pub const fn is_seventh(self) -> bool {
        matches!(
            self,
            Self::Major7 | Self::Minor7 | Self::Dominant7 | Self::HalfDiminished7
        )
    }

    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::Dominant7 => "7",
            Self::HalfDiminished7 => "m7b5",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChordLabel {
    NoChord,
    Chord {
        root: u8,
        quality: RecognizedChordQuality,
    },
}

impl ChordLabel {
    pub const fn chord(root: u8, quality: RecognizedChordQuality) -> Self {
        Self::Chord {
            root: root % 12,
            quality,
        }
    }

    pub fn symbol(self) -> String {
        const NAMES: [&str; 12] = [
            "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
        ];
        match self {
            Self::NoChord => String::from("N"),
            Self::Chord { root, quality } => {
                let idx = usize::from(root % 12);
                format!("{}{}", NAMES[idx], quality.suffix())
            }
        }
    }
}

pub fn sanitize_f64(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

pub fn compare_f64_deterministic(a: f64, b: f64) -> Ordering {
    let sa = sanitize_f64(a, f64::NEG_INFINITY);
    let sb = sanitize_f64(b, f64::NEG_INFINITY);
    sa.total_cmp(&sb)
}
