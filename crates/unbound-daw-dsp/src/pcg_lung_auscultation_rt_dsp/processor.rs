use super::config::{
    CardiopulmDspConfig, CardiopulmDspError, CardiopulmRtTelemetry, flush_state, sanitize_sample,
};
use super::filterbank::AuscultationFilterbank;
use super::lung_detector::LungSoundDetector;
use super::pcg_envelope::PcgEnvelopeTracker;

pub struct PcgLungAuscultationRtProcessor {
    config: CardiopulmDspConfig,
    cardiac_lp_state: [f32; 2],
    cardiac_hp_state: [f32; 2],
    murmur_bp_state: [f32; 2],
    lung_bp_state: [f32; 2],
    shannon_envelope: f32,
    lung_rms_ema: f32,
    samples_since_last_beat: u64,
    estimated_bpm: f32,
    processed_samples: u64,
    filterbank: AuscultationFilterbank,
    pcg_tracker: PcgEnvelopeTracker,
    lung_detector: LungSoundDetector,
}

impl PcgLungAuscultationRtProcessor {
    pub fn new(config: CardiopulmDspConfig) -> Result<Self, CardiopulmDspError> {
        config.validate()?;
        Ok(Self {
            config,
            cardiac_lp_state: [0.0; 2],
            cardiac_hp_state: [0.0; 2],
            murmur_bp_state: [0.0; 2],
            lung_bp_state: [0.0; 2],
            shannon_envelope: 0.0,
            lung_rms_ema: 0.0,
            samples_since_last_beat: 0,
            estimated_bpm: 0.0,
            processed_samples: 0,
            filterbank: AuscultationFilterbank::new(config),
            pcg_tracker: PcgEnvelopeTracker::new(config),
            lung_detector: LungSoundDetector::new(config),
        })
    }

    pub fn reset(&mut self) {
        self.cardiac_lp_state = [0.0; 2];
        self.cardiac_hp_state = [0.0; 2];
        self.murmur_bp_state = [0.0; 2];
        self.lung_bp_state = [0.0; 2];
        self.shannon_envelope = 0.0;
        self.lung_rms_ema = 0.0;
        self.samples_since_last_beat = 0;
        self.estimated_bpm = 0.0;
        self.processed_samples = 0;
        self.filterbank.reset();
        self.pcg_tracker.reset();
        self.lung_detector.reset();
    }

    pub fn process_block(
        &mut self,
        auscultation_in: &[f32],
    ) -> Result<CardiopulmRtTelemetry, CardiopulmDspError> {
        if auscultation_in.is_empty() {
            return Err(CardiopulmDspError::EmptyInputBuffer);
        }

        let mut sanitized_count = 0_u32;
        let mut cardiac_sq_sum = 0.0_f32;
        let mut murmur_sq_sum = 0.0_f32;
        let mut lung_sq_sum = 0.0_f32;
        let mut peak_detected = false;
        let mut crackle_count = 0_u32;

        for &raw in auscultation_in {
            let (clean, was_sanitized) = sanitize_sample(raw);
            if was_sanitized {
                sanitized_count = sanitized_count.saturating_add(1);
            }
            let bands = self.filterbank.process_sample(clean);
            cardiac_sq_sum += bands.cardiac * bands.cardiac;
            murmur_sq_sum += bands.murmur * bands.murmur;
            lung_sq_sum += bands.lung * bands.lung;

            if self.pcg_tracker.process_sample(bands.cardiac) {
                peak_detected = true;
            }
            if self.lung_detector.push_sample(bands.lung) {
                crackle_count = crackle_count.saturating_add(1);
            }
        }

        let n = auscultation_in.len() as f32;
        let cardiac_rms = flush_state((cardiac_sq_sum / n).max(0.0).sqrt());
        let murmur_rms = flush_state((murmur_sq_sum / n).max(0.0).sqrt());
        let lung_rms = flush_state((lung_sq_sum / n).max(0.0).sqrt());
        let murmur_energy_ratio = if cardiac_rms + murmur_rms > 1.0e-9 {
            flush_state((murmur_rms / (cardiac_rms + murmur_rms)).clamp(0.0, 1.0))
        } else {
            0.0
        };

        let (spectrum_bins_dbfs, wheeze_prominence_db, wheeze_active) =
            self.lung_detector.analyze_spectrum();

        self.cardiac_lp_state = self.filterbank.cardiac_lp_pair();
        self.cardiac_hp_state = self.filterbank.cardiac_hp_pair();
        self.murmur_bp_state = self.filterbank.murmur_pair();
        self.lung_bp_state = self.filterbank.lung_pair();
        self.shannon_envelope = self.pcg_tracker.shannon_envelope();
        self.lung_rms_ema = self.lung_detector.lung_rms_ema();
        self.samples_since_last_beat = self.pcg_tracker.samples_since_last_beat();
        self.estimated_bpm = self.pcg_tracker.estimated_bpm();
        self.processed_samples = self
            .processed_samples
            .saturating_add(auscultation_in.len() as u64);

        let valid_ratio = (1.0 - sanitized_count as f32 / n).clamp(0.0, 1.0);
        let energy_indicator = ((cardiac_rms + lung_rms) * 20.0).clamp(0.0, 1.0);
        let signal_quality_index =
            flush_state((valid_ratio * (0.3 + 0.7 * energy_indicator)).clamp(0.0, 1.0));

        let _ = self.config.sample_rate_hz;
        Ok(CardiopulmRtTelemetry {
            cardiac_envelope_rms: cardiac_rms,
            murmur_energy_ratio,
            estimated_heart_rate_bpm: self.estimated_bpm,
            s1_s2_peak_detected: peak_detected,
            wheeze_prominence_db,
            wheeze_active,
            crackle_impulse_count: crackle_count,
            signal_quality_index,
            spectrum_bins_dbfs,
            sanitized_sample_count: sanitized_count,
            processed_samples: self.processed_samples,
        })
    }
}
