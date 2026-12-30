use std::f64::consts::PI;

use crate::RenderSeed;

use super::config::{
    FOLEY_DSP_LAYER_COUNT, FoleyImpactDspConfig, FoleyImpactTelemetry, LayerToneConfig,
    linear_to_db, sanitize_f32, sanitize_f64,
};
use super::error::FoleyDspError;
use super::phase_align::MicroPhaseDelayLine;
use super::sub_impact_synth::SubImpactSynthesizer;
use super::tp_limiter::{TruePeakBrickwallLimiter, TruePeakDetector4x};
use super::transient_shaper::{BiquadF64, MultibandTransientShaper};

const PITCH_RING_LEN: usize = 2048;
const PITCH_RING_MASK: usize = PITCH_RING_LEN - 1;
const PITCH_WINDOW_SAMPLES: f64 = 512.0;

#[derive(Debug, Clone)]
struct LayerPitchShifter {
    ring_l: Vec<f64>,
    ring_r: Vec<f64>,
    write_pos: usize,
    phasor: f64,
}

impl LayerPitchShifter {
    fn new() -> Self {
        Self {
            ring_l: vec![0.0; PITCH_RING_LEN],
            ring_r: vec![0.0; PITCH_RING_LEN],
            write_pos: 0,
            phasor: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.write_pos = 0;
        self.phasor = 0.0;
    }

    #[inline]
    fn read_linear(ring: &[f64], write_pos: usize, delay: f64) -> f64 {
        let d_int = delay.floor() as usize;
        let frac = delay - (d_int as f64);
        let a = ring[write_pos.wrapping_sub(d_int) & PITCH_RING_MASK];
        let b = ring[write_pos.wrapping_sub(d_int + 1) & PITCH_RING_MASK];
        a + (b - a) * frac
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64, semitones: f64) -> (f64, f64) {
        if semitones.abs() < 1e-6 {
            return (in_l, in_r);
        }
        self.ring_l[self.write_pos] = in_l;
        self.ring_r[self.write_pos] = in_r;

        let ratio = 2.0_f64.powf(semitones / 12.0);
        let step = (1.0 - ratio) / PITCH_WINDOW_SAMPLES;
        self.phasor = (self.phasor + step).rem_euclid(1.0);

        let p1 = self.phasor;
        let p2 = (self.phasor + 0.5).rem_euclid(1.0);
        let d1 = 1.0 + p1 * PITCH_WINDOW_SAMPLES;
        let d2 = 1.0 + p2 * PITCH_WINDOW_SAMPLES;
        let w1 = (PI * p1).sin();
        let w2 = (PI * p2).sin();
        let w_sum = (w1 + w2).max(1e-9);

        let out_l = (Self::read_linear(&self.ring_l, self.write_pos, d1) * w1
            + Self::read_linear(&self.ring_l, self.write_pos, d2) * w2)
            / w_sum;
        let out_r = (Self::read_linear(&self.ring_r, self.write_pos, d1) * w1
            + Self::read_linear(&self.ring_r, self.write_pos, d2) * w2)
            / w_sum;

        self.write_pos = (self.write_pos + 1) & PITCH_RING_MASK;
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }
}

#[derive(Debug, Clone)]
struct LayerToneProcessor {
    config: LayerToneConfig,
    hpf_l: BiquadF64,
    hpf_r: BiquadF64,
    lpf_l: BiquadF64,
    lpf_r: BiquadF64,
    pitch: LayerPitchShifter,
}

impl LayerToneProcessor {
    fn new(config: LayerToneConfig, sample_rate_hz: f64) -> Self {
        let hpf = BiquadF64::butterworth_highpass(config.hpf_cutoff_hz, sample_rate_hz);
        let lpf = BiquadF64::butterworth_lowpass(config.lpf_cutoff_hz, sample_rate_hz);
        Self {
            config,
            hpf_l: hpf,
            hpf_r: hpf,
            lpf_l: lpf,
            lpf_r: lpf,
            pitch: LayerPitchShifter::new(),
        }
    }

    fn set_config(&mut self, config: LayerToneConfig, sample_rate_hz: f64) {
        let hpf = BiquadF64::butterworth_highpass(config.hpf_cutoff_hz, sample_rate_hz);
        let lpf = BiquadF64::butterworth_lowpass(config.lpf_cutoff_hz, sample_rate_hz);
        self.hpf_l.update_coefficients(hpf);
        self.hpf_r.update_coefficients(hpf);
        self.lpf_l.update_coefficients(lpf);
        self.lpf_r.update_coefficients(lpf);
        self.config = config;
    }

    fn reset(&mut self) {
        self.hpf_l.reset();
        self.hpf_r.reset();
        self.lpf_l.reset();
        self.lpf_r.reset();
        self.pitch.reset();
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let (mut l, mut r) = self.pitch.process(in_l, in_r, self.config.pitch_semitones);
        if self.config.hpf_enabled {
            l = self.hpf_l.process(l);
            r = self.hpf_r.process(r);
        }
        if self.config.lpf_enabled {
            l = self.lpf_l.process(l);
            r = self.lpf_r.process(r);
        }
        (l, r)
    }
}

#[derive(Debug, Clone)]
pub struct FoleyImpactEngine {
    config: FoleyImpactDspConfig,
    delay_l: [MicroPhaseDelayLine; FOLEY_DSP_LAYER_COUNT],
    delay_r: [MicroPhaseDelayLine; FOLEY_DSP_LAYER_COUNT],
    layer_tones: [LayerToneProcessor; FOLEY_DSP_LAYER_COUNT],
    transient_shaper: MultibandTransientShaper,
    sub_synth: SubImpactSynthesizer,
    limiter: TruePeakBrickwallLimiter,
    output_tp_meter: TruePeakDetector4x,
}

impl FoleyImpactEngine {
    pub fn new(config: FoleyImpactDspConfig, seed: RenderSeed) -> Result<Self, FoleyDspError> {
        config.validate()?;
        let fs = config.sample_rate_hz;
        let default_tone = LayerToneConfig::default();
        Ok(Self {
            config,
            delay_l: [
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
            ],
            delay_r: [
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
                MicroPhaseDelayLine::new(),
            ],
            layer_tones: [
                LayerToneProcessor::new(default_tone, fs),
                LayerToneProcessor::new(default_tone, fs),
                LayerToneProcessor::new(default_tone, fs),
                LayerToneProcessor::new(default_tone, fs),
            ],
            transient_shaper: MultibandTransientShaper::new(config.transient, fs)?,
            sub_synth: SubImpactSynthesizer::new(config.sub_synth, fs, seed)?,
            limiter: TruePeakBrickwallLimiter::new(config.limiter, fs)?,
            output_tp_meter: TruePeakDetector4x::new(),
        })
    }

    pub const fn config(&self) -> FoleyImpactDspConfig {
        self.config
    }

    pub fn reset(&mut self, seed: RenderSeed) {
        for layer in 0..FOLEY_DSP_LAYER_COUNT {
            self.delay_l[layer].reset();
            self.delay_r[layer].reset();
            self.layer_tones[layer].reset();
        }
        self.transient_shaper.reset();
        self.sub_synth.reset(seed);
        self.limiter.reset();
        self.output_tp_meter.reset();
    }

    pub fn set_config(&mut self, config: FoleyImpactDspConfig) -> Result<(), FoleyDspError> {
        config.validate()?;
        if (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1e-6 {
            return Err(FoleyDspError::InvalidSampleRate {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        self.transient_shaper.set_config(config.transient)?;
        self.sub_synth.set_config(config.sub_synth)?;
        self.limiter.set_config(config.limiter)?;
        self.config = config;
        Ok(())
    }

    pub fn set_layer_tone(
        &mut self,
        layer_index: usize,
        tone: LayerToneConfig,
    ) -> Result<(), FoleyDspError> {
        if layer_index >= FOLEY_DSP_LAYER_COUNT {
            return Err(FoleyDspError::InvalidLayerIndex { layer_index });
        }
        tone.validate(self.config.sample_rate_hz)?;
        self.layer_tones[layer_index].set_config(tone, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn layer_tone(&self, layer_index: usize) -> Option<LayerToneConfig> {
        self.layer_tones.get(layer_index).map(|t| t.config)
    }

    pub fn trigger_sub_impact(&mut self, velocity: f64) {
        self.sub_synth.trigger(velocity);
    }

    pub fn process_block(
        &mut self,
        layer_inputs_l: [&[f32]; FOLEY_DSP_LAYER_COUNT],
        layer_inputs_r: [&[f32]; FOLEY_DSP_LAYER_COUNT],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<FoleyImpactTelemetry, FoleyDspError> {
        let frames = out_l.len();
        if out_r.len() != frames {
            return Err(FoleyDspError::BufferLengthMismatch {
                expected: frames,
                actual: out_r.len(),
                role: "out_r",
            });
        }
        for layer in 0..FOLEY_DSP_LAYER_COUNT {
            if layer_inputs_l[layer].len() != frames {
                return Err(FoleyDspError::BufferLengthMismatch {
                    expected: frames,
                    actual: layer_inputs_l[layer].len(),
                    role: "layer_inputs_l",
                });
            }
            if layer_inputs_r[layer].len() != frames {
                return Err(FoleyDspError::BufferLengthMismatch {
                    expected: frames,
                    actual: layer_inputs_r[layer].len(),
                    role: "layer_inputs_r",
                });
            }
        }

        let mut layer_peaks = [0.0_f64; FOLEY_DSP_LAYER_COUNT];
        let mut max_sample_peak = 0.0_f64;
        let mut max_true_peak = 0.0_f64;
        let mut max_gr_db = 0.0_f64;

        for i in 0..frames {
            let mut mix_l = 0.0_f64;
            let mut mix_r = 0.0_f64;

            for layer in 0..FOLEY_DSP_LAYER_COUNT {
                let l_cfg = self.config.layers[layer];
                let raw_l = sanitize_f64(layer_inputs_l[layer][i] as f64);
                let raw_r = sanitize_f64(layer_inputs_r[layer][i] as f64);
                let (toned_l, toned_r) = self.layer_tones[layer].process(raw_l, raw_r);
                let del_l = self.delay_l[layer].process(toned_l, l_cfg.delay_samples_frac);
                let del_r = self.delay_r[layer].process(toned_r, l_cfg.delay_samples_frac);

                let polarity = if l_cfg.polarity_invert { -1.0 } else { 1.0 };
                let pan = l_cfg.pan.clamp(-1.0, 1.0);
                let pan_l = (1.0 - pan.max(0.0)).sqrt();
                let pan_r = (1.0 + pan.min(0.0)).sqrt();
                let gain = l_cfg.gain_linear * polarity;

                let sl = sanitize_f64(del_l * gain * pan_l);
                let sr = sanitize_f64(del_r * gain * pan_r);
                layer_peaks[layer] = layer_peaks[layer].max(sl.abs()).max(sr.abs());
                mix_l += sl;
                mix_r += sr;
            }

            let sub = self.sub_synth.next_sample();
            mix_l += sub;
            mix_r += sub;

            let (shaped_l, shaped_r) = self.transient_shaper.process_sample(mix_l, mix_r);
            let (lim_l, lim_r, gr_db) = self.limiter.process_sample(shaped_l, shaped_r);

            let final_l = sanitize_f32(lim_l as f32);
            let final_r = sanitize_f32(lim_r as f32);
            out_l[i] = final_l;
            out_r[i] = final_r;

            let fl64 = final_l as f64;
            let fr64 = final_r as f64;
            max_sample_peak = max_sample_peak.max(fl64.abs()).max(fr64.abs());
            let tp = self.output_tp_meter.process_sample(fl64, fr64);
            max_true_peak = max_true_peak.max(tp);
            max_gr_db = max_gr_db.max(gr_db);
        }

        let mut layer_peak_linear = [0.0_f32; FOLEY_DSP_LAYER_COUNT];
        for layer in 0..FOLEY_DSP_LAYER_COUNT {
            layer_peak_linear[layer] = sanitize_f32(layer_peaks[layer] as f32);
        }

        Ok(FoleyImpactTelemetry {
            layer_peak_linear,
            output_sample_peak_dbfs: sanitize_f32(linear_to_db(max_sample_peak) as f32),
            output_true_peak_dbtp: sanitize_f32(linear_to_db(max_true_peak) as f32),
            limiter_gain_reduction_db: sanitize_f32(max_gr_db as f32),
            sub_synth_active: self.sub_synth.is_active(),
        })
    }

    pub fn render_offline(
        &mut self,
        layer_inputs_l: [&[f32]; FOLEY_DSP_LAYER_COUNT],
        layer_inputs_r: [&[f32]; FOLEY_DSP_LAYER_COUNT],
        trigger_sub_at_frame: Option<usize>,
    ) -> Result<(Vec<f32>, Vec<f32>, FoleyImpactTelemetry), FoleyDspError> {
        let total_frames = layer_inputs_l[0].len();
        for layer in 0..FOLEY_DSP_LAYER_COUNT {
            if layer_inputs_l[layer].len() != total_frames {
                return Err(FoleyDspError::BufferLengthMismatch {
                    expected: total_frames,
                    actual: layer_inputs_l[layer].len(),
                    role: "layer_inputs_l",
                });
            }
            if layer_inputs_r[layer].len() != total_frames {
                return Err(FoleyDspError::BufferLengthMismatch {
                    expected: total_frames,
                    actual: layer_inputs_r[layer].len(),
                    role: "layer_inputs_r",
                });
            }
        }
        if let Some(tf) = trigger_sub_at_frame
            && tf >= total_frames
        {
            return Err(FoleyDspError::InvalidTriggerFrame {
                trigger_frame: tf,
                total_frames,
            });
        }

        let mut out_l = vec![0.0_f32; total_frames];
        let mut out_r = vec![0.0_f32; total_frames];

        match trigger_sub_at_frame {
            None => {
                let telemetry =
                    self.process_block(layer_inputs_l, layer_inputs_r, &mut out_l, &mut out_r)?;
                Ok((out_l, out_r, telemetry))
            }
            Some(0) => {
                self.trigger_sub_impact(1.0);
                let telemetry =
                    self.process_block(layer_inputs_l, layer_inputs_r, &mut out_l, &mut out_r)?;
                Ok((out_l, out_r, telemetry))
            }
            Some(tf) => {
                let pre_l = [
                    &layer_inputs_l[0][..tf],
                    &layer_inputs_l[1][..tf],
                    &layer_inputs_l[2][..tf],
                    &layer_inputs_l[3][..tf],
                ];
                let pre_r = [
                    &layer_inputs_r[0][..tf],
                    &layer_inputs_r[1][..tf],
                    &layer_inputs_r[2][..tf],
                    &layer_inputs_r[3][..tf],
                ];
                let t1 = self.process_block(pre_l, pre_r, &mut out_l[..tf], &mut out_r[..tf])?;

                self.trigger_sub_impact(1.0);

                let post_l = [
                    &layer_inputs_l[0][tf..],
                    &layer_inputs_l[1][tf..],
                    &layer_inputs_l[2][tf..],
                    &layer_inputs_l[3][tf..],
                ];
                let post_r = [
                    &layer_inputs_r[0][tf..],
                    &layer_inputs_r[1][tf..],
                    &layer_inputs_r[2][tf..],
                    &layer_inputs_r[3][tf..],
                ];
                let t2 = self.process_block(post_l, post_r, &mut out_l[tf..], &mut out_r[tf..])?;

                let mut merged_peaks = [0.0_f32; FOLEY_DSP_LAYER_COUNT];
                for layer in 0..FOLEY_DSP_LAYER_COUNT {
                    merged_peaks[layer] =
                        t1.layer_peak_linear[layer].max(t2.layer_peak_linear[layer]);
                }
                let telemetry = FoleyImpactTelemetry {
                    layer_peak_linear: merged_peaks,
                    output_sample_peak_dbfs: t1
                        .output_sample_peak_dbfs
                        .max(t2.output_sample_peak_dbfs),
                    output_true_peak_dbtp: t1.output_true_peak_dbtp.max(t2.output_true_peak_dbtp),
                    limiter_gain_reduction_db: t1
                        .limiter_gain_reduction_db
                        .max(t2.limiter_gain_reduction_db),
                    sub_synth_active: t2.sub_synth_active,
                };
                Ok((out_l, out_r, telemetry))
            }
        }
    }
}
