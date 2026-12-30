use crate::smoother::{ParamSmoother, flush_denormal};

use super::adaa_shaper::AdaaBandShaper;
use super::crossover::{LINEAR_PHASE_LATENCY_SAMPLES, MultibandLr4Crossover};
use super::envelope_autogain::{AutoRmsCompensator, BandEnvelopeFollower, TelemetryAccumulator};
use super::params::{DspCrossoverMode, DspSaturatorParams, SaturatorMeterSnapshot, db_to_linear};
use super::{DSP_BAND_COUNT, LINEAR_PHASE_FIR_TAPS};

const F32_SUBNORMAL_FLOOR: f32 = 1e-30;

#[inline]
fn sanitize_input_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        flush_denormal(f64::from(sample))
    } else {
        0.0
    }
}

#[inline]
fn finalize_output_sample(sample: f64) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    let out = flush_denormal(sample) as f32;
    if !out.is_finite() || out.abs() < F32_SUBNORMAL_FLOOR {
        0.0
    } else {
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct DryDelayLine {
    buf_l: [f64; LINEAR_PHASE_FIR_TAPS],
    buf_r: [f64; LINEAR_PHASE_FIR_TAPS],
    write_idx: usize,
}

impl DryDelayLine {
    fn new() -> Self {
        Self {
            buf_l: [0.0; LINEAR_PHASE_FIR_TAPS],
            buf_r: [0.0; LINEAR_PHASE_FIR_TAPS],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf_l = [0.0; LINEAR_PHASE_FIR_TAPS];
        self.buf_r = [0.0; LINEAR_PHASE_FIR_TAPS];
        self.write_idx = 0;
    }

    #[inline]
    fn push_and_read(&mut self, left: f64, right: f64, delay_samples: usize) -> (f64, f64) {
        self.buf_l[self.write_idx] = left;
        self.buf_r[self.write_idx] = right;
        let delay = delay_samples.min(LINEAR_PHASE_FIR_TAPS - 1);
        let read_idx = (self.write_idx + LINEAR_PHASE_FIR_TAPS - delay) % LINEAR_PHASE_FIR_TAPS;
        let out = (self.buf_l[read_idx], self.buf_r[read_idx]);
        self.write_idx += 1;
        if self.write_idx >= LINEAR_PHASE_FIR_TAPS {
            self.write_idx = 0;
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct BandProcessor {
    shaper_mid: AdaaBandShaper,
    shaper_side: AdaaBandShaper,
    envelope: BandEnvelopeFollower,
    auto_rms: AutoRmsCompensator,
    mix_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
}

impl BandProcessor {
    fn new(sample_rate: f64) -> Self {
        Self {
            shaper_mid: AdaaBandShaper::new(sample_rate),
            shaper_side: AdaaBandShaper::new(sample_rate),
            envelope: BandEnvelopeFollower::new(sample_rate),
            auto_rms: AutoRmsCompensator::new(sample_rate),
            mix_smoother: ParamSmoother::new(1.0, 5.0, sample_rate),
            trim_smoother: ParamSmoother::new(1.0, 5.0, sample_rate),
        }
    }

    fn reset(&mut self) {
        self.shaper_mid.reset();
        self.shaper_side.reset();
        self.envelope.reset();
        self.auto_rms.reset();
        self.mix_smoother.reset(self.mix_smoother.target());
        self.trim_smoother.reset(self.trim_smoother.target());
    }
}

pub struct MultibandAdaaSaturatorDsp {
    sample_rate: f64,
    params: DspSaturatorParams,
    crossover: MultibandLr4Crossover,
    dry_delay: DryDelayLine,
    bands: [BandProcessor; DSP_BAND_COUNT],
    global_auto_rms: AutoRmsCompensator,
    input_trim_smoother: ParamSmoother,
    output_trim_smoother: ParamSmoother,
    global_mix_smoother: ParamSmoother,
    telemetry: TelemetryAccumulator,
}

impl MultibandAdaaSaturatorDsp {
    pub fn new(sample_rate: f32) -> Self {
        let sr = if sample_rate.is_finite() && sample_rate >= 8000.0 {
            f64::from(sample_rate)
        } else {
            48_000.0
        };
        let params = DspSaturatorParams::default().sanitized(sr);
        let crossover = MultibandLr4Crossover::new(sr, params.split_hz, params.crossover_mode);
        let bands = [
            BandProcessor::new(sr),
            BandProcessor::new(sr),
            BandProcessor::new(sr),
            BandProcessor::new(sr),
        ];
        Self {
            sample_rate: sr,
            params,
            crossover,
            dry_delay: DryDelayLine::new(),
            bands,
            global_auto_rms: AutoRmsCompensator::new(sr),
            input_trim_smoother: ParamSmoother::new(1.0, 5.0, sr),
            output_trim_smoother: ParamSmoother::new(1.0, 5.0, sr),
            global_mix_smoother: ParamSmoother::new(1.0, 5.0, sr),
            telemetry: TelemetryAccumulator::new(sr),
        }
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.dry_delay.reset();
        let mut i = 0;
        while i < DSP_BAND_COUNT {
            self.bands[i].reset();
            i += 1;
        }
        self.global_auto_rms.reset();
        self.input_trim_smoother
            .reset(db_to_linear(f64::from(self.params.input_trim_db)));
        self.output_trim_smoother
            .reset(db_to_linear(f64::from(self.params.output_trim_db)));
        self.global_mix_smoother
            .reset(f64::from(self.params.global_mix));
        self.telemetry.reset();
    }

    pub fn latency_samples(&self) -> usize {
        self.crossover.latency_samples()
    }

    pub fn update_params(&mut self, params: &DspSaturatorParams) {
        let sanitized = params.sanitized(self.sample_rate);
        self.params = sanitized;
        self.crossover
            .update(sanitized.split_hz, sanitized.crossover_mode);
        self.input_trim_smoother
            .set_target(db_to_linear(f64::from(sanitized.input_trim_db)));
        self.output_trim_smoother
            .set_target(db_to_linear(f64::from(sanitized.output_trim_db)));
        self.global_mix_smoother
            .set_target(f64::from(sanitized.global_mix));
        let mut i = 0;
        while i < DSP_BAND_COUNT {
            let b = sanitized.bands[i];
            self.bands[i]
                .envelope
                .set_times(b.env_attack_ms, b.env_release_ms);
            self.bands[i].mix_smoother.set_target(f64::from(b.band_mix));
            self.bands[i]
                .trim_smoother
                .set_target(db_to_linear(f64::from(b.output_trim_db)));
            i += 1;
        }
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        let any_solo = self.params.bands[0].solo
            || self.params.bands[1].solo
            || self.params.bands[2].solo
            || self.params.bands[3].solo;
        let selected_band = usize::from(self.params.selected_band).min(DSP_BAND_COUNT - 1);
        let dry_delay_samples = match self.params.crossover_mode {
            DspCrossoverMode::MinimumPhaseLr4 => 0,
            DspCrossoverMode::LinearPhaseFirLr4 => LINEAR_PHASE_LATENCY_SAMPLES,
        };

        let mut frame = 0_usize;
        while frame < frames {
            let in_trim = self.input_trim_smoother.next();
            let out_trim = self.output_trim_smoother.next();
            let global_mix = self.global_mix_smoother.next();

            let raw_l = sanitize_input_sample(left[frame]) * in_trim;
            let raw_r = sanitize_input_sample(right[frame]) * in_trim;
            let (dry_l, dry_r) = self
                .dry_delay
                .push_and_read(raw_l, raw_r, dry_delay_samples);

            let (bands_l, bands_r) = self.crossover.process_stereo(raw_l, raw_r);

            let mut wet_sum_l = 0.0_f64;
            let mut wet_sum_r = 0.0_f64;
            let mut active_in = 0.0_f64;
            let mut active_out = 0.0_f64;
            let mut selected_drive_lin = 1.0_f64;
            let mut any_band_audible = false;

            let mut b_idx = 0_usize;
            while b_idx < DSP_BAND_COUNT {
                let bp = self.params.bands[b_idx];
                let bl = bands_l[b_idx];
                let br = bands_r[b_idx];
                let band_mix = self.bands[b_idx].mix_smoother.next();
                let band_trim = self.bands[b_idx].trim_smoother.next();

                let (env_mod_db, env_mod_norm) =
                    self.bands[b_idx]
                        .envelope
                        .process(bl, br, f64::from(bp.dynamics_depth));
                let eff_drive_db = (f64::from(bp.drive_db) + env_mod_db).clamp(0.0, 36.0);
                let drive_lin = db_to_linear(eff_drive_db);
                let bias_dc = f64::from(bp.bias_dc);
                let is_muted = bp.mute || (any_solo && !bp.solo);

                let (out_l, out_r, band_auto_db) = if is_muted {
                    let (_, auto_db) = self.bands[b_idx].auto_rms.process(bl, br, 0.0, 0.0, false);
                    (0.0, 0.0, auto_db)
                } else if bp.bypass || (eff_drive_db <= 1e-6 && bias_dc.abs() <= 1e-6) {
                    any_band_audible = true;
                    let (_, auto_db) = self.bands[b_idx].auto_rms.process(bl, br, bl, br, false);
                    (bl * band_trim, br * band_trim, auto_db)
                } else {
                    any_band_audible = true;
                    let mid = 0.5 * (bl + br);
                    let side = 0.5 * (bl - br);
                    let ms_r = f64::from(bp.ms_ratio).clamp(-1.0, 1.0);
                    let w_mid = (1.0 - ms_r).clamp(0.0, 1.0);
                    let w_side = (1.0 + ms_r).clamp(0.0, 1.0);

                    let shaped_mid = if w_mid > 0.0 {
                        self.bands[b_idx].shaper_mid.process_sample(
                            mid,
                            bp.topology,
                            bp.adaa_order,
                            drive_lin,
                            bias_dc,
                        )
                    } else {
                        mid
                    };
                    let shaped_side = if w_side > 0.0 {
                        self.bands[b_idx].shaper_side.process_sample(
                            side,
                            bp.topology,
                            bp.adaa_order,
                            drive_lin,
                            bias_dc,
                        )
                    } else {
                        side
                    };

                    let proc_mid = mid + w_mid * (shaped_mid - mid);
                    let proc_side = side + w_side * (shaped_side - side);
                    let wet_l = proc_mid + proc_side;
                    let wet_r = proc_mid - proc_side;

                    let (auto_lin, auto_db) = self.bands[b_idx].auto_rms.process(
                        bl,
                        br,
                        wet_l,
                        wet_r,
                        self.params.auto_level_compensation,
                    );
                    let comp_l = wet_l * auto_lin;
                    let comp_r = wet_r * auto_lin;

                    let mixed_l = (bl + band_mix * (comp_l - bl)) * band_trim;
                    let mixed_r = (br + band_mix * (comp_r - br)) * band_trim;
                    (mixed_l, mixed_r, auto_db)
                };

                self.telemetry
                    .record_band(b_idx, bl, br, out_l, out_r, env_mod_norm, band_auto_db);

                if b_idx == selected_band {
                    active_in = 0.5 * (bl + br);
                    active_out = 0.5 * (out_l + out_r);
                    selected_drive_lin = drive_lin;
                }

                wet_sum_l += out_l;
                wet_sum_r += out_r;
                b_idx += 1;
            }

            let global_comp_active = self.params.auto_level_compensation && any_band_audible;
            let (global_auto_lin, global_auto_db) = self.global_auto_rms.process(
                dry_l,
                dry_r,
                wet_sum_l,
                wet_sum_r,
                global_comp_active,
            );
            let comp_wet_l = wet_sum_l * global_auto_lin;
            let comp_wet_r = wet_sum_r * global_auto_lin;

            let final_l = (dry_l + global_mix * (comp_wet_l - dry_l)) * out_trim;
            let final_r = (dry_r + global_mix * (comp_wet_r - dry_r)) * out_trim;

            let out_l_f32 = finalize_output_sample(final_l);
            let out_r_f32 = finalize_output_sample(final_r);
            left[frame] = out_l_f32;
            right[frame] = out_r_f32;

            let sel = self.params.bands[selected_band];
            self.telemetry.record_frame(
                0.5 * (dry_l + dry_r),
                0.5 * (f64::from(out_l_f32) + f64::from(out_r_f32)),
                active_in,
                active_out,
                global_auto_db,
                selected_band,
                sel.topology,
                selected_drive_lin,
                f64::from(sel.bias_dc),
                sel.bypass,
            );

            frame += 1;
        }
    }

    pub fn meter_snapshot(&self) -> SaturatorMeterSnapshot {
        self.telemetry.snapshot()
    }
}
