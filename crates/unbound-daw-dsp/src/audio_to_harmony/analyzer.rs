use serde::{Deserialize, Serialize};
use unbound_daw_core::tempo_map::TempoMap;

use super::beat_sync::{
    BeatSubdivision, aggregate_beat_sync_chromagram, build_auto_beat_boundaries,
    build_tempo_map_beat_boundaries,
};
use super::chromagram::{ChromagramConfig, TuningMode, extract_chromagram};
use super::cqt::{CqtConfig, CqtKernelPlan, CqtSpectrogram};
use super::hmm_viterbi::{EstimatedKey, HarmonyChordSegment, HmmConfig, decode_viterbi_chords};
use super::{ChordLabel, HarmonyAnalysisError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyRecognitionConfig {
    pub cqt: CqtConfig,
    pub chromagram: ChromagramConfig,
    pub hmm: HmmConfig,
    pub beat_subdivision: BeatSubdivision,
}

impl HarmonyRecognitionConfig {
    pub fn for_sample_rate(sample_rate_hz: u32) -> Result<Self, HarmonyAnalysisError> {
        let cfg = Self {
            cqt: CqtConfig::for_sample_rate(sample_rate_hz)?,
            chromagram: ChromagramConfig::default(),
            hmm: HmmConfig::default(),
            beat_subdivision: BeatSubdivision::Beat,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_include_sevenths(mut self, include_sevenths: bool) -> Self {
        self.hmm.include_sevenths = include_sevenths;
        self
    }

    pub fn with_tuning_mode(mut self, tuning_mode: TuningMode) -> Self {
        self.chromagram.tuning_mode = tuning_mode;
        self
    }

    pub fn with_beat_subdivision(mut self, beat_subdivision: BeatSubdivision) -> Self {
        self.beat_subdivision = beat_subdivision;
        self
    }

    pub fn validate(&self) -> Result<(), HarmonyAnalysisError> {
        self.cqt.validate()?;
        self.chromagram.validate()?;
        self.hmm.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum BeatGridInput<'a> {
    AutoEstimate,
    TempoMap(&'a TempoMap),
    ExplicitSamples { boundaries: &'a [usize], bpm: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatChordPrediction {
    pub beat_index: usize,
    pub start_sample: usize,
    pub end_sample: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub chord: ChordLabel,
    pub confidence: f64,
    pub is_silent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HarmonyAnalysisResult {
    pub sample_rate_hz: u32,
    pub estimated_tuning_cents: f64,
    pub estimated_bpm: f64,
    pub estimated_key: EstimatedKey,
    pub beat_chords: Vec<BeatChordPrediction>,
    pub segments: Vec<HarmonyChordSegment>,
}

#[derive(Debug, Clone)]
pub struct HarmonyAnalyzer {
    config: HarmonyRecognitionConfig,
    cqt_plan: CqtKernelPlan,
}

impl HarmonyAnalyzer {
    pub fn new(config: HarmonyRecognitionConfig) -> Result<Self, HarmonyAnalysisError> {
        config.validate()?;
        let cqt_plan = CqtKernelPlan::new(config.cqt.clone())?;
        Ok(Self { config, cqt_plan })
    }

    pub fn config(&self) -> &HarmonyRecognitionConfig {
        &self.config
    }

    pub fn analyze_mono(
        &self,
        samples: &[f32],
        beat_grid: BeatGridInput<'_>,
    ) -> Result<HarmonyAnalysisResult, HarmonyAnalysisError> {
        let spectrogram = self.cqt_plan.analyze_mono(samples)?;
        self.analyze_from_spectrogram(&spectrogram, samples.len(), beat_grid)
    }

    pub fn analyze_interleaved_stereo(
        &self,
        samples: &[f32],
        beat_grid: BeatGridInput<'_>,
    ) -> Result<HarmonyAnalysisResult, HarmonyAnalysisError> {
        let spectrogram = self.cqt_plan.analyze_interleaved_stereo(samples)?;
        self.analyze_from_spectrogram(&spectrogram, samples.len() / 2, beat_grid)
    }

    fn analyze_from_spectrogram(
        &self,
        spectrogram: &CqtSpectrogram,
        total_samples: usize,
        beat_grid: BeatGridInput<'_>,
    ) -> Result<HarmonyAnalysisResult, HarmonyAnalysisError> {
        let chromagram = extract_chromagram(spectrogram, &self.config.chromagram)?;
        let (boundaries, estimated_bpm) = match beat_grid {
            BeatGridInput::AutoEstimate => build_auto_beat_boundaries(
                spectrogram,
                total_samples,
                self.config.beat_subdivision,
            )?,
            BeatGridInput::TempoMap(tempo_map) => build_tempo_map_beat_boundaries(
                tempo_map,
                self.config.cqt.sample_rate_hz,
                total_samples,
                self.config.beat_subdivision,
            )?,
            BeatGridInput::ExplicitSamples { boundaries, bpm } => (boundaries.to_vec(), bpm),
        };

        let beat_sync = aggregate_beat_sync_chromagram(&chromagram, &boundaries, estimated_bpm)?;
        let decoded = decode_viterbi_chords(&beat_sync, &self.config.hmm)?;

        let mut beat_chords = Vec::with_capacity(beat_sync.beats.len());
        for (idx, beat) in beat_sync.beats.iter().enumerate() {
            let chord = decoded
                .beat_labels
                .get(idx)
                .copied()
                .unwrap_or(ChordLabel::NoChord);
            let confidence = decoded.beat_confidences.get(idx).copied().unwrap_or(0.0);
            beat_chords.push(BeatChordPrediction {
                beat_index: beat.beat_index,
                start_sample: beat.start_sample,
                end_sample: beat.end_sample,
                start_sec: beat.start_sec,
                end_sec: beat.end_sec,
                chord,
                confidence,
                is_silent: beat.is_silent,
            });
        }

        Ok(HarmonyAnalysisResult {
            sample_rate_hz: self.config.cqt.sample_rate_hz,
            estimated_tuning_cents: chromagram.estimated_tuning_cents,
            estimated_bpm: beat_sync.estimated_bpm,
            estimated_key: decoded.estimated_key,
            beat_chords,
            segments: decoded.segments,
        })
    }
}
