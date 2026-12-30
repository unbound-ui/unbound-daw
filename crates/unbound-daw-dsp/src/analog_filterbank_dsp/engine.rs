use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, SQRT_2};

use super::modulators::{
    EnvelopeConfig, EnvelopeFollower, StepSeqConfig, StepSequencer, StereoLfo,
};
use super::zdf_circuits::{
    AdaaTanhShaper, FilterEvalSpec, ZdfAnalogFilterCore, evaluate_node_complex_response,
};
use super::{
    AnalogFilterMeterSnapshot, DSP_FILTER_NODE_COUNT, DSP_RESPONSE_BINS, DspFilterNodeParams,
    DspFilterRouting, DspFilterbankParams, clamp_cutoff_hz, clamp_sample_rate, db_to_linear,
    sanitize_f32, sanitize_f64,
};

#[derive(Debug, Clone, Copy)]
struct BlockNodeCache {
    gains: [f64; DSP_FILTER_NODE_COUNT],
    pan: [(f64, f64); DSP_FILTER_NODE_COUNT],
    res: [f64; DSP_FILTER_NODE_COUNT],
    enabled_count: usize,
    parallel_norm: f64,
}

#[derive(Debug, Clone, Copy)]
struct FrameModState {
    env: f64,
    lfo_l: f64,
    lfo_r: f64,
    active_step: u8,
    step_val: f64,
    eff_cutoff_l: [f64; DSP_FILTER_NODE_COUNT],
    eff_cutoff_r: [f64; DSP_FILTER_NODE_COUNT],
}

#[derive(Debug, Clone, Copy)]
struct PeakTracker {
    in_l: f64,
    in_r: f64,
    out_l: f64,
    out_r: f64,
}

#[derive(Debug, Clone)]
pub struct AnalogFilterbankDsp {
    sample_rate: f64,
    params: DspFilterbankParams,
    node_shapers_l: [AdaaTanhShaper; DSP_FILTER_NODE_COUNT],
    node_shapers_r: [AdaaTanhShaper; DSP_FILTER_NODE_COUNT],
    cores_l: [ZdfAnalogFilterCore; DSP_FILTER_NODE_COUNT],
    cores_r: [ZdfAnalogFilterCore; DSP_FILTER_NODE_COUNT],
    envelope: EnvelopeFollower,
    lfo: StereoLfo,
    step_seq: StepSequencer,
    feedback_l: f64,
    feedback_r: f64,
    meter: AnalogFilterMeterSnapshot,
}

impl AnalogFilterbankDsp {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sample_rate = clamp_sample_rate(sample_rate_hz);
        Self {
            sample_rate,
            params: DspFilterbankParams::default(),
            node_shapers_l: [AdaaTanhShaper::new(); DSP_FILTER_NODE_COUNT],
            node_shapers_r: [AdaaTanhShaper::new(); DSP_FILTER_NODE_COUNT],
            cores_l: [ZdfAnalogFilterCore::new(); DSP_FILTER_NODE_COUNT],
            cores_r: [ZdfAnalogFilterCore::new(); DSP_FILTER_NODE_COUNT],
            envelope: EnvelopeFollower::new(sample_rate),
            lfo: StereoLfo::new(sample_rate),
            step_seq: StepSequencer::new(sample_rate),
            feedback_l: 0.0,
            feedback_r: 0.0,
            meter: AnalogFilterMeterSnapshot::default(),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        let sample_rate = clamp_sample_rate(sample_rate_hz);
        self.sample_rate = sample_rate;
        self.envelope.set_sample_rate(sample_rate);
        self.lfo.set_sample_rate(sample_rate);
        self.step_seq.set_sample_rate(sample_rate);
    }

    pub fn set_params(&mut self, params: &DspFilterbankParams) {
        self.params = params.clone();
    }

    pub fn reset(&mut self) {
        for idx in 0..DSP_FILTER_NODE_COUNT {
            self.node_shapers_l[idx].reset();
            self.node_shapers_r[idx].reset();
            self.cores_l[idx].reset();
            self.cores_r[idx].reset();
        }
        self.envelope.reset();
        self.lfo.reset();
        self.step_seq.reset();
        self.feedback_l = 0.0;
        self.feedback_r = 0.0;
        self.meter = AnalogFilterMeterSnapshot::default();
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frame_count = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let input_gain =
            db_to_linear(sanitize_f64(f64::from(self.params.input_gain_db)).clamp(-36.0, 36.0));
        let output_trim =
            db_to_linear(sanitize_f64(f64::from(self.params.output_trim_db)).clamp(-36.0, 36.0));
        let mix = sanitize_f64(f64::from(self.params.dry_wet_mix)).clamp(0.0, 1.0);
        let fb = sanitize_f64(f64::from(self.params.feedback_amount)).clamp(-0.85, 0.85);

        let cache = self.build_node_cache();
        let mut peaks = PeakTracker {
            in_l: 0.0,
            in_r: 0.0,
            out_l: 0.0,
            out_r: 0.0,
        };

        let mut last_mod = FrameModState {
            env: 0.0,
            lfo_l: 0.0,
            lfo_r: 0.0,
            active_step: 0,
            step_val: 0.0,
            eff_cutoff_l: [1_200.0; DSP_FILTER_NODE_COUNT],
            eff_cutoff_r: [1_200.0; DSP_FILTER_NODE_COUNT],
        };
        for i in 0..DSP_FILTER_NODE_COUNT {
            let c = clamp_cutoff_hz(
                sanitize_f64(f64::from(self.params.nodes[i].cutoff_hz)),
                self.sample_rate,
            );
            last_mod.eff_cutoff_l[i] = c;
            last_mod.eff_cutoff_r[i] = c;
        }

        let env_cfg = EnvelopeConfig {
            enabled: self.params.env_enabled,
            attack_ms: f64::from(self.params.env_attack_ms),
            release_ms: f64::from(self.params.env_release_ms),
            sensitivity: f64::from(self.params.env_sensitivity),
            hp_hz: f64::from(self.params.env_hp_hz),
        };
        let step_cfg = StepSeqConfig {
            enabled: self.params.step_enabled,
            active_count: self.params.step_active_count,
            rate_hz: f64::from(self.params.step_rate_hz),
            glide_ms: f64::from(self.params.step_glide_ms),
            swing: f64::from(self.params.step_swing),
        };

        for frame_idx in 0..frame_count {
            let raw_l = sanitize_f64(f64::from(in_l[frame_idx]));
            let raw_r = sanitize_f64(f64::from(in_r[frame_idx]));
            peaks.in_l = peaks.in_l.max(raw_l.abs());
            peaks.in_r = peaks.in_r.max(raw_r.abs());

            let drive_in_l = sanitize_f64(raw_l * input_gain);
            let drive_in_r = sanitize_f64(raw_r * input_gain);

            let env_val = self.envelope.tick(drive_in_l, drive_in_r, env_cfg);
            let (lfo_l, lfo_r) = self.lfo.tick(
                self.params.lfo_enabled,
                self.params.lfo_waveform,
                f64::from(self.params.lfo_rate_hz),
                f64::from(self.params.lfo_stereo_phase_deg),
            );
            let (active_step, step_val) = self.step_seq.tick(step_cfg, &self.params.steps);

            let mut eff_cutoff_l = [0.0_f64; DSP_FILTER_NODE_COUNT];
            let mut eff_cutoff_r = [0.0_f64; DSP_FILTER_NODE_COUNT];
            for idx in 0..DSP_FILTER_NODE_COUNT {
                let node = &self.params.nodes[idx];
                let base_cutoff = sanitize_f64(f64::from(node.cutoff_hz));
                let env_depth = sanitize_f64(f64::from(node.env_mod_depth));
                let lfo_depth = sanitize_f64(f64::from(node.lfo_mod_depth));
                let step_depth = sanitize_f64(f64::from(node.step_mod_depth));
                let oct_l = env_val * env_depth * 3.5
                    + lfo_l * lfo_depth * 2.5
                    + step_val * step_depth * 2.5;
                let oct_r = env_val * env_depth * 3.5
                    + lfo_r * lfo_depth * 2.5
                    + step_val * step_depth * 2.5;
                eff_cutoff_l[idx] = clamp_cutoff_hz(
                    base_cutoff * 2.0_f64.powf(oct_l.clamp(-6.0, 6.0)),
                    self.sample_rate,
                );
                eff_cutoff_r[idx] = clamp_cutoff_hz(
                    base_cutoff * 2.0_f64.powf(oct_r.clamp(-6.0, 6.0)),
                    self.sample_rate,
                );
            }

            let frame_mod = FrameModState {
                env: env_val,
                lfo_l,
                lfo_r,
                active_step,
                step_val,
                eff_cutoff_l,
                eff_cutoff_r,
            };

            let x_l = sanitize_f64(drive_in_l + (self.feedback_l * fb).tanh() * 0.75);
            let x_r = sanitize_f64(drive_in_r + (self.feedback_r * fb).tanh() * 0.75);

            let (wet_l, wet_r) = match self.params.routing {
                DspFilterRouting::Serial => self.process_serial(x_l, x_r, &cache, &frame_mod),
                DspFilterRouting::Parallel => self.process_parallel(x_l, x_r, &cache, &frame_mod),
                DspFilterRouting::DualStereoSplit => {
                    self.process_dual_split(x_l, x_r, &cache, &frame_mod)
                }
                DspFilterRouting::MidSideMatrix => {
                    let mid_in = (x_l + x_r) * FRAC_1_SQRT_2;
                    let side_in = (x_l - x_r) * FRAC_1_SQRT_2;
                    let (mid_out, side_out) =
                        self.process_dual_split(mid_in, side_in, &cache, &frame_mod);
                    (
                        (mid_out + side_out) * FRAC_1_SQRT_2,
                        (mid_out - side_out) * FRAC_1_SQRT_2,
                    )
                }
            };

            let wet_l = sanitize_f64(wet_l);
            let wet_r = sanitize_f64(wet_r);
            self.feedback_l = sanitize_f64(wet_l.tanh());
            self.feedback_r = sanitize_f64(wet_r.tanh());

            let final_l = sanitize_f64((raw_l * (1.0 - mix) + wet_l * mix) * output_trim);
            let final_r = sanitize_f64((raw_r * (1.0 - mix) + wet_r * mix) * output_trim);
            let out_sample_l = sanitize_f32(final_l as f32);
            let out_sample_r = sanitize_f32(final_r as f32);

            out_l[frame_idx] = out_sample_l;
            out_r[frame_idx] = out_sample_r;

            peaks.out_l = peaks.out_l.max(f64::from(out_sample_l).abs());
            peaks.out_r = peaks.out_r.max(f64::from(out_sample_r).abs());
            last_mod = frame_mod;
        }

        self.update_meter(&cache, &last_mod, peaks);
    }

    pub fn meter_snapshot(&self) -> AnalogFilterMeterSnapshot {
        self.meter
    }

    fn build_node_cache(&self) -> BlockNodeCache {
        let mut gains = [1.0_f64; DSP_FILTER_NODE_COUNT];
        let mut pan = [(FRAC_1_SQRT_2, FRAC_1_SQRT_2); DSP_FILTER_NODE_COUNT];
        let mut res = [0.0_f64; DSP_FILTER_NODE_COUNT];
        let mut enabled_count = 0_usize;

        for idx in 0..DSP_FILTER_NODE_COUNT {
            let node = &self.params.nodes[idx];
            gains[idx] = db_to_linear(sanitize_f64(f64::from(node.gain_db)).clamp(-36.0, 24.0));
            pan[idx] = equal_power_pan(node.pan);
            res[idx] = sanitize_f64(f64::from(node.resonance)).clamp(0.0, 0.99);
            if node.enabled {
                enabled_count += 1;
            }
        }

        let parallel_norm = if enabled_count > 0 {
            1.0 / (enabled_count as f64).sqrt()
        } else {
            1.0
        };

        BlockNodeCache {
            gains,
            pan,
            res,
            enabled_count,
            parallel_norm,
        }
    }

    fn process_serial(
        &mut self,
        mut sig_l: f64,
        mut sig_r: f64,
        cache: &BlockNodeCache,
        frame_mod: &FrameModState,
    ) -> (f64, f64) {
        for idx in 0..DSP_FILTER_NODE_COUNT {
            let node = self.params.nodes[idx];
            if !node.enabled {
                continue;
            }
            let (yl, yr) = self.process_node_stereo(
                idx,
                &node,
                sig_l,
                sig_r,
                frame_mod.eff_cutoff_l[idx],
                frame_mod.eff_cutoff_r[idx],
                cache.res[idx],
            );
            let gain = cache.gains[idx];
            let (pan_l, pan_r) = cache.pan[idx];
            sig_l = yl * gain * pan_l * SQRT_2;
            sig_r = yr * gain * pan_r * SQRT_2;
        }
        (sig_l, sig_r)
    }

    fn process_parallel(
        &mut self,
        x_l: f64,
        x_r: f64,
        cache: &BlockNodeCache,
        frame_mod: &FrameModState,
    ) -> (f64, f64) {
        if cache.enabled_count == 0 {
            return (x_l, x_r);
        }

        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        for idx in 0..DSP_FILTER_NODE_COUNT {
            let node = self.params.nodes[idx];
            if !node.enabled {
                continue;
            }
            let (yl, yr) = self.process_node_stereo(
                idx,
                &node,
                x_l,
                x_r,
                frame_mod.eff_cutoff_l[idx],
                frame_mod.eff_cutoff_r[idx],
                cache.res[idx],
            );
            let gain = cache.gains[idx] * cache.parallel_norm;
            let (pan_l, pan_r) = cache.pan[idx];
            sum_l += yl * gain * pan_l * SQRT_2;
            sum_r += yr * gain * pan_r * SQRT_2;
        }
        (sum_l, sum_r)
    }

    fn process_dual_split(
        &mut self,
        mut sig_a: f64,
        mut sig_b: f64,
        cache: &BlockNodeCache,
        frame_mod: &FrameModState,
    ) -> (f64, f64) {
        for idx in 0..2 {
            let node = self.params.nodes[idx];
            if !node.enabled {
                continue;
            }
            let driven = self.node_shapers_l[idx].process(sig_a, f64::from(node.drive_db));
            let spec = FilterEvalSpec {
                circuit: node.circuit,
                response: node.response,
                cutoff_hz: frame_mod.eff_cutoff_l[idx],
                resonance: cache.res[idx],
                sem_morph: f64::from(node.sem_morph),
                vowel_morph: f64::from(node.vowel_morph),
                sample_rate: self.sample_rate,
            };
            sig_a = self.cores_l[idx].process(driven, spec) * cache.gains[idx];
        }

        for idx in 2..DSP_FILTER_NODE_COUNT {
            let node = self.params.nodes[idx];
            if !node.enabled {
                continue;
            }
            let driven = self.node_shapers_r[idx].process(sig_b, f64::from(node.drive_db));
            let spec = FilterEvalSpec {
                circuit: node.circuit,
                response: node.response,
                cutoff_hz: frame_mod.eff_cutoff_r[idx],
                resonance: cache.res[idx],
                sem_morph: f64::from(node.sem_morph),
                vowel_morph: f64::from(node.vowel_morph),
                sample_rate: self.sample_rate,
            };
            sig_b = self.cores_r[idx].process(driven, spec) * cache.gains[idx];
        }

        (sig_a, sig_b)
    }

    #[expect(clippy::too_many_arguments)]
    fn process_node_stereo(
        &mut self,
        idx: usize,
        node: &DspFilterNodeParams,
        in_l: f64,
        in_r: f64,
        cutoff_l: f64,
        cutoff_r: f64,
        resonance: f64,
    ) -> (f64, f64) {
        let drive_db = f64::from(node.drive_db);
        let driven_l = self.node_shapers_l[idx].process(in_l, drive_db);
        let driven_r = self.node_shapers_r[idx].process(in_r, drive_db);
        let spec_l = FilterEvalSpec {
            circuit: node.circuit,
            response: node.response,
            cutoff_hz: cutoff_l,
            resonance,
            sem_morph: f64::from(node.sem_morph),
            vowel_morph: f64::from(node.vowel_morph),
            sample_rate: self.sample_rate,
        };
        let spec_r = FilterEvalSpec {
            cutoff_hz: cutoff_r,
            ..spec_l
        };
        let yl = self.cores_l[idx].process(driven_l, spec_l);
        let yr = self.cores_r[idx].process(driven_r, spec_r);
        (yl, yr)
    }

    fn update_meter(
        &mut self,
        cache: &BlockNodeCache,
        frame_mod: &FrameModState,
        peaks: PeakTracker,
    ) {
        let mut curve = [0.0_f32; DSP_RESPONSE_BINS];
        for (bin, slot) in curve.iter_mut().enumerate() {
            let ratio = (bin as f64) / ((DSP_RESPONSE_BINS - 1) as f64);
            let freq_hz = 20.0 * 1_000.0_f64.powf(ratio);
            let mag = self.evaluate_composite_magnitude(cache, frame_mod, freq_hz);
            let db = if mag > 1e-5 {
                20.0 * mag.log10()
            } else {
                -96.0
            };
            *slot = sanitize_f32(db.clamp(-96.0, 48.0) as f32);
        }

        let mut cutoffs = [0.0_f32; DSP_FILTER_NODE_COUNT];
        let mut resonances = [0.0_f32; DSP_FILTER_NODE_COUNT];
        for idx in 0..DSP_FILTER_NODE_COUNT {
            cutoffs[idx] = sanitize_f32(frame_mod.eff_cutoff_l[idx] as f32);
            resonances[idx] = sanitize_f32(cache.res[idx] as f32);
        }

        self.meter = AnalogFilterMeterSnapshot {
            response_curve_db: curve,
            node_effective_cutoff_hz: cutoffs,
            node_effective_resonance: resonances,
            envelope_level: sanitize_f32(frame_mod.env as f32),
            lfo_value_l: sanitize_f32(frame_mod.lfo_l as f32),
            lfo_value_r: sanitize_f32(frame_mod.lfo_r as f32),
            active_step: frame_mod.active_step,
            step_mod_value: sanitize_f32(frame_mod.step_val as f32),
            input_peak_l: sanitize_f32(peaks.in_l as f32),
            input_peak_r: sanitize_f32(peaks.in_r as f32),
            output_peak_l: sanitize_f32(peaks.out_l as f32),
            output_peak_r: sanitize_f32(peaks.out_r as f32),
        };
    }

    fn evaluate_composite_magnitude(
        &self,
        cache: &BlockNodeCache,
        frame_mod: &FrameModState,
        freq_hz: f64,
    ) -> f64 {
        let eval_node = |idx: usize| -> (f64, f64) {
            let node = &self.params.nodes[idx];
            let spec = FilterEvalSpec {
                circuit: node.circuit,
                response: node.response,
                cutoff_hz: frame_mod.eff_cutoff_l[idx],
                resonance: cache.res[idx],
                sem_morph: f64::from(node.sem_morph),
                vowel_morph: f64::from(node.vowel_morph),
                sample_rate: self.sample_rate,
            };
            let (re, im) = evaluate_node_complex_response(spec, freq_hz);
            (re * cache.gains[idx], im * cache.gains[idx])
        };

        match self.params.routing {
            DspFilterRouting::Serial => {
                let mut acc = (1.0_f64, 0.0_f64);
                for (idx, node) in self.params.nodes.iter().enumerate() {
                    if !node.enabled {
                        continue;
                    }
                    let h = eval_node(idx);
                    acc = (acc.0 * h.0 - acc.1 * h.1, acc.0 * h.1 + acc.1 * h.0);
                }
                (acc.0 * acc.0 + acc.1 * acc.1).sqrt()
            }
            DspFilterRouting::Parallel => {
                if cache.enabled_count == 0 {
                    return 1.0;
                }
                let mut sum = (0.0_f64, 0.0_f64);
                for (idx, node) in self.params.nodes.iter().enumerate() {
                    if !node.enabled {
                        continue;
                    }
                    let h = eval_node(idx);
                    sum.0 += h.0 * cache.parallel_norm;
                    sum.1 += h.1 * cache.parallel_norm;
                }
                (sum.0 * sum.0 + sum.1 * sum.1).sqrt()
            }
            DspFilterRouting::DualStereoSplit | DspFilterRouting::MidSideMatrix => {
                let mut acc_a = (1.0_f64, 0.0_f64);
                for (idx, node) in self.params.nodes.iter().enumerate().take(2) {
                    if !node.enabled {
                        continue;
                    }
                    let h = eval_node(idx);
                    acc_a = (acc_a.0 * h.0 - acc_a.1 * h.1, acc_a.0 * h.1 + acc_a.1 * h.0);
                }
                let mut acc_b = (1.0_f64, 0.0_f64);
                for (idx, node) in self.params.nodes.iter().enumerate().skip(2) {
                    if !node.enabled {
                        continue;
                    }
                    let h = eval_node(idx);
                    acc_b = (acc_b.0 * h.0 - acc_b.1 * h.1, acc_b.0 * h.1 + acc_b.1 * h.0);
                }
                let mag_a = (acc_a.0 * acc_a.0 + acc_a.1 * acc_a.1).sqrt();
                let mag_b = (acc_b.0 * acc_b.0 + acc_b.1 * acc_b.1).sqrt();
                0.5 * (mag_a + mag_b)
            }
        }
    }
}

fn equal_power_pan(pan: f32) -> (f64, f64) {
    let p = sanitize_f64(f64::from(pan)).clamp(-1.0, 1.0);
    let angle = (p + 1.0) * 0.5 * FRAC_PI_2;
    (angle.cos(), angle.sin())
}
