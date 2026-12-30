use crate::ab_mix_compare_dsp::config::{
    AbCompareDspError, AbMixCompareConfig, AbMixCompareTelemetry, MixAuditionMode,
};
use crate::ab_mix_compare_dsp::crossfade_switcher::EqualPowerAbcSwitcher;
use crate::ab_mix_compare_dsp::loudness_matcher::ShortTermLoudnessMatcher;
use crate::ab_mix_compare_dsp::phase_aligner::SamplePhaseAligner;
use crate::smoother::flush_denormal;

const SILENCE_RMS_DBFS: f32 = -140.0;

pub struct AbMixCompareEngine {
    config: AbMixCompareConfig,
    loudness: ShortTermLoudnessMatcher,
    phase: SamplePhaseAligner,
    switcher: EqualPowerAbcSwitcher,
}

impl AbMixCompareEngine {
    pub fn new(config: AbMixCompareConfig) -> Result<Self, AbCompareDspError> {
        config.validate()?;
        let loudness = ShortTermLoudnessMatcher::new(config.sample_rate_hz)?;
        let phase = SamplePhaseAligner::new();
        let switcher = EqualPowerAbcSwitcher::new(config.sample_rate_hz, config.crossfade_ms);
        Ok(Self {
            config,
            loudness,
            phase,
            switcher,
        })
    }

    pub fn reset(&mut self) {
        self.loudness.reset();
        self.phase.reset();
        self.switcher.reset();
    }

    pub fn set_config(&mut self, config: AbMixCompareConfig) -> Result<(), AbCompareDspError> {
        config.validate()?;
        let sr_changed = (self.config.sample_rate_hz - config.sample_rate_hz).abs() > 1e-6;
        self.config = config;
        if sr_changed {
            self.loudness = ShortTermLoudnessMatcher::new(config.sample_rate_hz)?;
        }
        self.switcher
            .update_crossfade_duration(config.sample_rate_hz, config.crossfade_ms);
        Ok(())
    }

    pub fn select_mode(&mut self, mode: MixAuditionMode) {
        self.switcher.select_mode(mode);
    }

    pub fn process_block(
        &mut self,
        in_a: (&[f32], &[f32]),
        in_b: (&[f32], &[f32]),
        in_c: (&[f32], &[f32]),
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<AbMixCompareTelemetry, AbCompareDspError> {
        let frames = out_l.len();
        if out_r.len() != frames
            || in_a.0.len() != frames
            || in_a.1.len() != frames
            || in_b.0.len() != frames
            || in_b.1.len() != frames
            || in_c.0.len() != frames
            || in_c.1.len() != frames
        {
            return Err(AbCompareDspError::BufferLengthMismatch);
        }

        let mut delta_sq_sum = 0.0_f64;
        let mut ab_dot = 0.0_f64;
        let mut a_sq = 0.0_f64;
        let mut b_sq = 0.0_f64;

        for i in 0..frames {
            let raw = [
                (sanitize_f32(in_a.0[i]), sanitize_f32(in_a.1[i])),
                (sanitize_f32(in_b.0[i]), sanitize_f32(in_b.1[i])),
                (sanitize_f32(in_c.0[i]), sanitize_f32(in_c.1[i])),
            ];

            let mut aligned = [(0.0_f64, 0.0_f64); 3];
            for slot in 0..3 {
                let (al, ar) = self.phase.process_slot(
                    slot,
                    raw[slot].0,
                    raw[slot].1,
                    self.config.slot_delay_samples[slot],
                    self.config.slot_polarity_invert[slot],
                );
                let fl = f64::from(al);
                let fr = f64::from(ar);
                self.loudness.push_stereo_frame(slot, fl, fr);
                aligned[slot] = (fl, fr);
            }

            self.loudness.update_trim_targets(
                self.config.loudness_match_enabled,
                self.config.freeze_loudness_trim,
                self.config.reference_slot,
                self.config.manual_trim_db,
            );

            let mut trimmed = [(0.0_f64, 0.0_f64); 3];
            for slot in 0..3 {
                let g = self.loudness.next_slot_gain_linear(slot);
                trimmed[slot] = (aligned[slot].0 * g, aligned[slot].1 * g);
            }

            let dl = trimmed[0].0 - trimmed[1].0;
            let dr = trimmed[0].1 - trimmed[1].1;
            delta_sq_sum += 0.5 * (dl * dl + dr * dr);

            let mono_a = 0.5 * (trimmed[0].0 + trimmed[0].1);
            let mono_b = 0.5 * (trimmed[1].0 + trimmed[1].1);
            ab_dot += mono_a * mono_b;
            a_sq += mono_a * mono_a;
            b_sq += mono_b * mono_b;

            let (yl, yr) = self.switcher.mix_sample(trimmed);
            out_l[i] = sanitize_f32(yl as f32);
            out_r[i] = sanitize_f32(yr as f32);
        }

        let delta_rms_dbfs = if frames > 0 {
            let rms = (delta_sq_sum / (frames as f64)).sqrt();
            if rms > 1e-7 {
                (20.0 * rms.log10()) as f32
            } else {
                SILENCE_RMS_DBFS
            }
        } else {
            SILENCE_RMS_DBFS
        };

        let denom = (a_sq * b_sq).sqrt();
        let ab_correlation = if denom > 1e-12 {
            (ab_dot / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        Ok(AbMixCompareTelemetry {
            active_mode: self.switcher.active_mode(),
            short_term_lufs: self.loudness.short_term_lufs(),
            applied_trim_db: self.loudness.applied_trim_db(),
            crossfade_active: self.switcher.is_fading(),
            delta_rms_dbfs,
            ab_correlation,
        })
    }

    pub fn render_offline(
        &mut self,
        in_a: (&[f32], &[f32]),
        in_b: (&[f32], &[f32]),
        in_c: (&[f32], &[f32]),
    ) -> Result<(Vec<f32>, Vec<f32>, AbMixCompareTelemetry), AbCompareDspError> {
        let frames = in_a.0.len();
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        let telemetry = self.process_block(in_a, in_b, in_c, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r, telemetry))
    }
}

fn sanitize_f32(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    flush_denormal(f64::from(sample)) as f32
}
