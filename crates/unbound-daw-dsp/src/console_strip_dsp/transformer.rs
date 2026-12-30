use std::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{ConsoleTopologyKind, TransformerConfig};

pub const TRANSFORMER_OVERSAMPLE_LATENCY_SAMPLES: usize = 2;

const HALFBAND_COEFFS_A: [f64; 4] = [
    0.036_681_502_163_648_02,
    0.274_631_759_379_454_1,
    0.561_098_697_879_194_8,
    0.769_741_833_863_227,
];

const HALFBAND_COEFFS_B: [f64; 4] = [
    0.136_547_624_631_957_7,
    0.423_138_617_436_566_7,
    0.677_505_832_655_712_6,
    0.888_986_009_567_916_2,
];

#[derive(Debug, Clone, Copy)]
struct AllpassSection {
    coeff: f64,
    x1: f64,
    y1: f64,
}

impl AllpassSection {
    const fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let output = flush_denormal(self.coeff * (input - self.y1) + self.x1);
        self.x1 = flush_denormal(input);
        self.y1 = output;
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfBandOversampler2x {
    up_a: [AllpassSection; 4],
    up_b: [AllpassSection; 4],
    down_a: [AllpassSection; 4],
    down_b: [AllpassSection; 4],
    down_b_delay: f64,
}

impl HalfBandOversampler2x {
    const fn new() -> Self {
        Self {
            up_a: [
                AllpassSection::new(HALFBAND_COEFFS_A[0]),
                AllpassSection::new(HALFBAND_COEFFS_A[1]),
                AllpassSection::new(HALFBAND_COEFFS_A[2]),
                AllpassSection::new(HALFBAND_COEFFS_A[3]),
            ],
            up_b: [
                AllpassSection::new(HALFBAND_COEFFS_B[0]),
                AllpassSection::new(HALFBAND_COEFFS_B[1]),
                AllpassSection::new(HALFBAND_COEFFS_B[2]),
                AllpassSection::new(HALFBAND_COEFFS_B[3]),
            ],
            down_a: [
                AllpassSection::new(HALFBAND_COEFFS_A[0]),
                AllpassSection::new(HALFBAND_COEFFS_A[1]),
                AllpassSection::new(HALFBAND_COEFFS_A[2]),
                AllpassSection::new(HALFBAND_COEFFS_A[3]),
            ],
            down_b: [
                AllpassSection::new(HALFBAND_COEFFS_B[0]),
                AllpassSection::new(HALFBAND_COEFFS_B[1]),
                AllpassSection::new(HALFBAND_COEFFS_B[2]),
                AllpassSection::new(HALFBAND_COEFFS_B[3]),
            ],
            down_b_delay: 0.0,
        }
    }

    fn reset(&mut self) {
        for section in &mut self.up_a {
            section.reset();
        }
        for section in &mut self.up_b {
            section.reset();
        }
        for section in &mut self.down_a {
            section.reset();
        }
        for section in &mut self.down_b {
            section.reset();
        }
        self.down_b_delay = 0.0;
    }

    #[inline]
    fn upsample(&mut self, input: f64) -> [f64; 2] {
        let mut s0 = input;
        for section in &mut self.up_a {
            s0 = section.process(s0);
        }
        let mut s1 = input;
        for section in &mut self.up_b {
            s1 = section.process(s1);
        }
        [s0, s1]
    }

    #[inline]
    fn downsample(&mut self, samples: [f64; 2]) -> f64 {
        let mut s0 = samples[0];
        for section in &mut self.down_a {
            s0 = section.process(s0);
        }
        let mut s1 = samples[1];
        for section in &mut self.down_b {
            s1 = section.process(s1);
        }
        let delayed = self.down_b_delay;
        self.down_b_delay = s1;
        flush_denormal(0.5 * (s0 + delayed))
    }
}

#[derive(Debug, Clone, Copy)]
struct TopologyCoreParams {
    flux_cutoff_hz: f64,
    flux_gamma: f64,
    flux_asymmetry: f64,
    direct_gamma: f64,
    direct_asymmetry: f64,
    winding_cutoff_hz: f64,
}

impl TopologyCoreParams {
    const fn for_topology(topology: ConsoleTopologyKind) -> Self {
        match topology {
            ConsoleTopologyKind::British4000 => Self {
                flux_cutoff_hz: 150.0,
                flux_gamma: 0.45,
                flux_asymmetry: 0.008,
                direct_gamma: 0.65,
                direct_asymmetry: 0.002,
                winding_cutoff_hz: 44_000.0,
            },
            ConsoleTopologyKind::Classic1073 => Self {
                flux_cutoff_hz: 260.0,
                flux_gamma: 1.55,
                flux_asymmetry: 0.085,
                direct_gamma: 0.35,
                direct_asymmetry: 0.012,
                winding_cutoff_hz: 28_000.0,
            },
            ConsoleTopologyKind::AmericanApi => Self {
                flux_cutoff_hz: 200.0,
                flux_gamma: 1.15,
                flux_asymmetry: 0.035,
                direct_gamma: 0.68,
                direct_asymmetry: 0.015,
                winding_cutoff_hz: 36_000.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OversampledStepParams {
    drive_lin: f64,
    inv_drive_comp: f64,
    flux_alpha: f64,
    winding_alpha: f64,
    dc_coeff: f64,
    core: TopologyCoreParams,
}

#[derive(Debug, Clone, Copy)]
struct TransformerChannel {
    oversampler: HalfBandOversampler2x,
    flux_lp_state: f64,
    winding_lp_state: f64,
    dc_x1: f64,
    dc_y1: f64,
}

impl TransformerChannel {
    const fn new() -> Self {
        Self {
            oversampler: HalfBandOversampler2x::new(),
            flux_lp_state: 0.0,
            winding_lp_state: 0.0,
            dc_x1: 0.0,
            dc_y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.oversampler.reset();
        self.flux_lp_state = 0.0;
        self.winding_lp_state = 0.0;
        self.dc_x1 = 0.0;
        self.dc_y1 = 0.0;
    }

    #[inline]
    fn process_oversampled(&mut self, sample: f64, params: OversampledStepParams) -> (f64, f64) {
        let driven = (sample * params.drive_lin).clamp(-16.0, 16.0);
        self.flux_lp_state =
            flush_denormal(self.flux_lp_state + params.flux_alpha * (driven - self.flux_lp_state));
        let flux = self.flux_lp_state;
        let high = driven - flux;

        let flux_scaled = params.core.flux_gamma * flux;
        let flux_tanh = flux_scaled.tanh();
        let sat_flux =
            flux_tanh / params.core.flux_gamma + params.core.flux_asymmetry * flux_tanh * flux_tanh;

        let high_scaled = params.core.direct_gamma * high;
        let high_tanh = high_scaled.tanh();
        let sat_high = high_tanh / params.core.direct_gamma
            + params.core.direct_asymmetry * high_tanh * high_tanh;

        let combined = (sat_flux + sat_high) * params.inv_drive_comp;
        self.winding_lp_state = flush_denormal(
            self.winding_lp_state + params.winding_alpha * (combined - self.winding_lp_state),
        );
        let dc_out =
            flush_denormal(self.winding_lp_state - self.dc_x1 + params.dc_coeff * self.dc_y1);
        self.dc_x1 = self.winding_lp_state;
        self.dc_y1 = dc_out;

        let sat_metric = ((flux_scaled.abs() + 0.5 * high_scaled.abs()) * 0.35).clamp(0.0, 1.0);
        (dc_out, sat_metric)
    }
}

#[derive(Debug, Clone)]
pub struct ConsoleTransformer {
    sample_rate_hz: f64,
    topology: ConsoleTopologyKind,
    enabled: bool,
    drive_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
    channels: [TransformerChannel; 2],
    last_saturation: f64,
}

impl ConsoleTransformer {
    pub fn new(
        topology: ConsoleTopologyKind,
        config: TransformerConfig,
        sample_rate_hz: f64,
    ) -> Self {
        let drive_lin = db_to_linear(config.drive_db);
        let trim_lin = db_to_linear(config.input_trim_db);
        Self {
            sample_rate_hz,
            topology,
            enabled: config.enabled,
            drive_smoother: ParamSmoother::new(drive_lin, 8.0, sample_rate_hz),
            trim_smoother: ParamSmoother::new(trim_lin, 8.0, sample_rate_hz),
            channels: [TransformerChannel::new(), TransformerChannel::new()],
            last_saturation: 0.0,
        }
    }

    pub fn update(&mut self, topology: ConsoleTopologyKind, config: TransformerConfig) {
        self.topology = topology;
        self.enabled = config.enabled;
        self.drive_smoother
            .set_target(db_to_linear(config.drive_db));
        self.trim_smoother
            .set_target(db_to_linear(config.input_trim_db));
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
        self.last_saturation = 0.0;
    }

    pub const fn latency_samples(&self) -> usize {
        if self.enabled {
            TRANSFORMER_OVERSAMPLE_LATENCY_SAMPLES
        } else {
            0
        }
    }

    pub const fn last_saturation(&self) -> f64 {
        self.last_saturation
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let drive_lin = self.drive_smoother.next();
        let trim_lin = self.trim_smoother.next();
        let in_l = left * trim_lin;
        let in_r = right * trim_lin;

        if !self.enabled {
            self.last_saturation = 0.0;
            return (in_l, in_r);
        }

        let core = TopologyCoreParams::for_topology(self.topology);
        let os_rate = self.sample_rate_hz * 2.0;
        let flux_alpha = one_pole_alpha(core.flux_cutoff_hz, os_rate);
        let winding_alpha = one_pole_alpha(core.winding_cutoff_hz.min(os_rate * 0.45), os_rate);
        let dc_coeff = (-2.0 * PI * 10.0 / os_rate).exp();
        let inv_drive_comp = 1.0 / (1.0 + (drive_lin - 1.0).max(0.0) * 0.45);

        let step_params = OversampledStepParams {
            drive_lin,
            inv_drive_comp,
            flux_alpha,
            winding_alpha,
            dc_coeff,
            core,
        };

        let inputs = [in_l, in_r];
        let mut outputs = [0.0; 2];
        let mut sat_acc = 0.0;

        for ch_idx in 0..2 {
            let up = self.channels[ch_idx].oversampler.upsample(inputs[ch_idx]);
            let (y0, s0) = self.channels[ch_idx].process_oversampled(up[0], step_params);
            let (y1, s1) = self.channels[ch_idx].process_oversampled(up[1], step_params);
            outputs[ch_idx] = self.channels[ch_idx].oversampler.downsample([y0, y1]);
            sat_acc += 0.5 * (s0 + s1);
        }

        self.last_saturation = 0.5 * sat_acc;
        (outputs[0], outputs[1])
    }
}

#[inline]
fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped = cutoff_hz.clamp(1.0, sample_rate_hz * 0.48);
    (1.0 - (-2.0 * PI * clamped / sample_rate_hz).exp()).clamp(1e-6, 1.0)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}
