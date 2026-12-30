use crate::broadcast_voice_dsp::auto_leveler::MultiSpeakerAutoLeveler;
use crate::broadcast_voice_dsp::config::{
    BroadcastVoiceConfig, BroadcastVoiceTelemetry, MAX_DUGAN_CHANNELS, validate_sample_rate,
};
use crate::broadcast_voice_dsp::de_esser::DynamicNarrowbandDeEsser;
use crate::broadcast_voice_dsp::dugan_automix::AdaptiveVoiceGate;
use crate::broadcast_voice_dsp::error::BroadcastVoiceDspError;
use crate::broadcast_voice_dsp::plosive_hpf::PlosiveHighPassFilter;
use crate::broadcast_voice_dsp::spectral_denoise::{SPECTRAL_FFT_SIZE, SpectralNoiseReducer};
use crate::smoother::flush_denormal;

#[derive(Debug, Clone)]
pub struct BroadcastVoiceChain {
    config: BroadcastVoiceConfig,
    plosive_hpf: PlosiveHighPassFilter,
    spectral_denoise: SpectralNoiseReducer,
    de_esser: DynamicNarrowbandDeEsser,
    voice_gate: AdaptiveVoiceGate,
    auto_leveler: MultiSpeakerAutoLeveler,
    bypass_delay: [f64; SPECTRAL_FFT_SIZE],
    bypass_pos: usize,
}

impl BroadcastVoiceChain {
    pub fn new(
        sample_rate_hz: f64,
        config: BroadcastVoiceConfig,
    ) -> Result<Self, BroadcastVoiceDspError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        Ok(Self {
            plosive_hpf: PlosiveHighPassFilter::new(
                sample_rate_hz,
                config.hpf_cutoff_hz,
                config.plosive_sensitivity,
            ),
            spectral_denoise: SpectralNoiseReducer::new(
                config.denoise_strength,
                config.denoise_floor_beta,
            ),
            de_esser: DynamicNarrowbandDeEsser::new(
                sample_rate_hz,
                config.de_esser_freq_hz,
                config.de_esser_threshold_db,
                config.de_esser_max_cut_db,
            ),
            voice_gate: AdaptiveVoiceGate::new(
                sample_rate_hz,
                config.gate_threshold_margin_db,
                config.gate_range_db,
            ),
            auto_leveler: MultiSpeakerAutoLeveler::new(
                sample_rate_hz,
                config.leveler_target_lufs,
                config.leveler_max_boost_db,
            ),
            bypass_delay: [0.0; SPECTRAL_FFT_SIZE],
            bypass_pos: 0,
            config,
        })
    }

    pub fn set_config(
        &mut self,
        config: BroadcastVoiceConfig,
    ) -> Result<(), BroadcastVoiceDspError> {
        config.validate()?;
        self.config = config;
        self.plosive_hpf
            .set_params(config.hpf_cutoff_hz, config.plosive_sensitivity);
        self.spectral_denoise
            .set_params(config.denoise_strength, config.denoise_floor_beta);
        self.de_esser.set_params(
            config.de_esser_freq_hz,
            config.de_esser_threshold_db,
            config.de_esser_max_cut_db,
        );
        self.voice_gate
            .set_params(config.gate_threshold_margin_db, config.gate_range_db);
        self.auto_leveler
            .set_params(config.leveler_target_lufs, config.leveler_max_boost_db);
        Ok(())
    }

    pub const fn latency_samples(&self) -> usize {
        self.spectral_denoise.latency_samples()
    }

    pub fn process_mono_block(
        &mut self,
        samples: &mut [f32],
    ) -> Result<BroadcastVoiceTelemetry, BroadcastVoiceDspError> {
        let mut min_plosive_gr_db = 0.0_f64;
        let mut min_de_esser_gr_db = 0.0_f64;
        let mut min_gate_gr_db = 0.0_f64;
        let mut last_leveler_gain_db = 0.0_f64;

        if self.config.bypass {
            for sample in samples.iter_mut() {
                let raw = *sample;
                let clean = if raw.is_finite() { f64::from(raw) } else { 0.0 };
                let delayed = self.bypass_delay[self.bypass_pos];
                self.bypass_delay[self.bypass_pos] = clean;
                self.bypass_pos = (self.bypass_pos + 1) & (SPECTRAL_FFT_SIZE - 1);
                let out = flush_denormal(delayed);
                *sample = if out.is_finite() { out as f32 } else { 0.0 };
            }
            return Ok(BroadcastVoiceTelemetry {
                plosive_gr_db: 0.0,
                denoise_floor_dbfs: self.spectral_denoise.noise_floor_dbfs(),
                de_esser_gr_db: 0.0,
                gate_gr_db: 0.0,
                leveler_gain_db: 0.0,
                dugan_gains_db: [0.0; MAX_DUGAN_CHANNELS],
            });
        }

        for sample in samples.iter_mut() {
            let raw = *sample;
            let clean = if raw.is_finite() { f64::from(raw) } else { 0.0 };

            self.bypass_delay[self.bypass_pos] = clean;
            self.bypass_pos = (self.bypass_pos + 1) & (SPECTRAL_FFT_SIZE - 1);

            let (hp_out, plosive_gr) = self.plosive_hpf.process_sample(clean);
            if plosive_gr < min_plosive_gr_db {
                min_plosive_gr_db = plosive_gr;
            }

            let denoised = self.spectral_denoise.process_sample(hp_out);
            let noise_floor_dbfs = self.spectral_denoise.noise_floor_dbfs();

            let (de_essed, de_esser_gr) = self.de_esser.process_sample(denoised);
            if de_esser_gr < min_de_esser_gr_db {
                min_de_esser_gr_db = de_esser_gr;
            }

            let (gated, gate_gr) = self.voice_gate.process_sample(de_essed, noise_floor_dbfs);
            if gate_gr < min_gate_gr_db {
                min_gate_gr_db = gate_gr;
            }

            let (leveled, leveler_gain) = self.auto_leveler.process_sample(gated);
            last_leveler_gain_db = leveler_gain;

            let out = flush_denormal(leveled);
            *sample = if out.is_finite() { out as f32 } else { 0.0 };
        }

        Ok(BroadcastVoiceTelemetry {
            plosive_gr_db: min_plosive_gr_db,
            denoise_floor_dbfs: self.spectral_denoise.noise_floor_dbfs(),
            de_esser_gr_db: min_de_esser_gr_db,
            gate_gr_db: min_gate_gr_db,
            leveler_gain_db: last_leveler_gain_db,
            dugan_gains_db: [0.0; MAX_DUGAN_CHANNELS],
        })
    }

    pub fn render_offline_mono(
        sample_rate_hz: f64,
        config: BroadcastVoiceConfig,
        input: &[f32],
    ) -> Result<(Vec<f32>, BroadcastVoiceTelemetry), BroadcastVoiceDspError> {
        let mut chain = Self::new(sample_rate_hz, config)?;
        let mut output = input.to_vec();
        let telemetry = chain.process_mono_block(&mut output)?;
        Ok((output, telemetry))
    }
}
