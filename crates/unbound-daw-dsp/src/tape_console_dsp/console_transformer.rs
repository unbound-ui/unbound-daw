use crate::smoother::flush_denormal;
use crate::tape_console_dsp::head_bump_wow::BiquadFilter;
use crate::tape_console_dsp::hysteresis_ja::{db_to_linear, sanitize_f32, sanitize_f64};
use crate::tape_console_dsp::oversampler_adaa::AdaaSaturator;
use std::f64::consts::PI;

pub const MAX_CROSSTALK_CHANNELS: usize = 16;
pub const MAX_CROSSTALK_ROW_SUM: f64 = 0.145;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConsoleTopology {
    BritishVca,
    AmericanDiscrete,
    TubeBus,
}

impl ConsoleTopology {
    pub const ALL: [Self; 3] = [Self::BritishVca, Self::AmericanDiscrete, Self::TubeBus];

    pub const fn profile(self) -> ConsoleTopologyProfile {
        match self {
            Self::BritishVca => ConsoleTopologyProfile {
                drive_scale: 0.92,
                asymmetry: 0.03,
                lf_flux_coupling: 0.12,
                input_hp_hz: 24.0,
                output_lp_hz: 22_000.0,
                mid_bump_hz: 2_800.0,
                mid_bump_db: 0.45,
                default_crosstalk_db: -54.0,
            },
            Self::AmericanDiscrete => ConsoleTopologyProfile {
                drive_scale: 1.18,
                asymmetry: 0.24,
                lf_flux_coupling: 0.34,
                input_hp_hz: 16.0,
                output_lp_hz: 19_500.0,
                mid_bump_hz: 140.0,
                mid_bump_db: 1.1,
                default_crosstalk_db: -46.0,
            },
            Self::TubeBus => ConsoleTopologyProfile {
                drive_scale: 1.38,
                asymmetry: 0.46,
                lf_flux_coupling: 0.48,
                input_hp_hz: 14.0,
                output_lp_hz: 17_200.0,
                mid_bump_hz: 220.0,
                mid_bump_db: 1.45,
                default_crosstalk_db: -40.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleTopologyProfile {
    pub drive_scale: f64,
    pub asymmetry: f64,
    pub lf_flux_coupling: f64,
    pub input_hp_hz: f64,
    pub output_lp_hz: f64,
    pub mid_bump_hz: f64,
    pub mid_bump_db: f64,
    pub default_crosstalk_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPass {
    alpha: f64,
    x_prev: f64,
    y_prev: f64,
}

impl OnePoleHighPass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut hp = Self {
            alpha: 0.99,
            x_prev: 0.0,
            y_prev: 0.0,
        };
        hp.update(sample_rate_hz, cutoff_hz);
        hp
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let sr = sample_rate_hz.max(8_000.0);
        let fc = cutoff_hz.clamp(5.0, sr * 0.45);
        let rc = 1.0 / (2.0 * PI * fc);
        let dt = 1.0 / sr;
        self.alpha = (rc / (rc + dt)).clamp(0.01, 0.9999);
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.alpha * (self.y_prev + x - self.x_prev);
        self.x_prev = x;
        self.y_prev = flush_denormal(y);
        self.y_prev
    }

    fn flush_state(&mut self) {
        self.x_prev = flush_denormal(self.x_prev);
        self.y_prev = flush_denormal(self.y_prev);
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ConsoleTransformerStage {
    sample_rate_hz: f64,
    topology: ConsoleTopology,
    profile: ConsoleTopologyProfile,
    input_hp: OnePoleHighPass,
    dc_blocker: OnePoleHighPass,
    mid_voicing: BiquadFilter,
    output_lp: BiquadFilter,
    adaa: AdaaSaturator,
    lf_flux_state: f64,
    lf_flux_alpha: f64,
}

impl ConsoleTransformerStage {
    pub fn new(sample_rate_hz: f64, topology: ConsoleTopology) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let profile = topology.profile();
        let mut stage = Self {
            sample_rate_hz: sr,
            topology,
            profile,
            input_hp: OnePoleHighPass::new(sr, profile.input_hp_hz),
            dc_blocker: OnePoleHighPass::new(sr, 12.0),
            mid_voicing: BiquadFilter::identity(),
            output_lp: BiquadFilter::identity(),
            adaa: AdaaSaturator::new(profile.asymmetry, true),
            lf_flux_state: 0.0,
            lf_flux_alpha: (1.0 - (-2.0 * PI * 95.0 / sr).exp()).clamp(1e-5, 0.5),
        };
        stage.configure_filters();
        stage
    }

    pub fn set_topology(&mut self, topology: ConsoleTopology) {
        if self.topology != topology {
            self.topology = topology;
            self.profile = topology.profile();
            self.adaa.set_asymmetry(self.profile.asymmetry);
            self.configure_filters();
        }
    }

    pub const fn topology(&self) -> ConsoleTopology {
        self.topology
    }

    fn configure_filters(&mut self) {
        self.input_hp
            .update(self.sample_rate_hz, self.profile.input_hp_hz);
        self.mid_voicing.set_peaking(
            self.sample_rate_hz,
            self.profile.mid_bump_hz,
            0.9,
            self.profile.mid_bump_db,
        );
        self.output_lp
            .set_low_pass(self.sample_rate_hz, self.profile.output_lp_hz, 0.707);
    }

    #[inline]
    pub fn process_core_4x(&mut self, input: f64, drive_linear: f64) -> f64 {
        let x = sanitize_f64(input);
        let drive = sanitize_f64(drive_linear).clamp(0.1, 12.0) * self.profile.drive_scale;
        self.lf_flux_state =
            flush_denormal(self.lf_flux_state + self.lf_flux_alpha * (x - self.lf_flux_state));
        let flux_bias = self.lf_flux_state * self.profile.lf_flux_coupling * 0.15;
        let driven = (x * drive + flux_bias).clamp(-20.0, 20.0);
        let sat = self.adaa.process_sample(driven);
        flush_denormal(sat / drive.max(0.25))
    }

    #[inline]
    pub fn process_post_1x(&mut self, input: f64) -> f64 {
        let hp = self.input_hp.process_sample(input);
        let voiced = self.mid_voicing.process_sample(hp);
        let lp = self.output_lp.process_sample(voiced);
        self.dc_blocker.process_sample(lp)
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        let m1 = self
            .mid_voicing
            .magnitude_linear(freq_hz, self.sample_rate_hz);
        let m2 = self
            .output_lp
            .magnitude_linear(freq_hz, self.sample_rate_hz);
        let combined = (m1 * m2).max(1e-6);
        20.0 * combined.log10()
    }

    pub fn flush_state(&mut self) {
        self.input_hp.flush_state();
        self.dc_blocker.flush_state();
        self.mid_voicing.flush_state();
        self.output_lp.flush_state();
        self.adaa.flush_state();
        self.lf_flux_state = flush_denormal(self.lf_flux_state);
    }

    pub fn reset(&mut self) {
        self.input_hp.reset();
        self.dc_blocker.reset();
        self.mid_voicing.reset();
        self.output_lp.reset();
        self.adaa.reset();
        self.lf_flux_state = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct CrosstalkMatrixProcessor {
    channel_count: usize,
    weights: [[f64; MAX_CROSSTALK_CHANNELS]; MAX_CROSSTALK_CHANNELS],
    tilt_filters: [OnePoleHighPass; MAX_CROSSTALK_CHANNELS],
}

impl CrosstalkMatrixProcessor {
    pub fn new(sample_rate_hz: f64, channel_count: usize, topology: ConsoleTopology) -> Self {
        let count = channel_count.clamp(2, MAX_CROSSTALK_CHANNELS);
        let tilt = OnePoleHighPass::new(sample_rate_hz, 3_200.0);
        let mut proc = Self {
            channel_count: count,
            weights: [[0.0; MAX_CROSSTALK_CHANNELS]; MAX_CROSSTALK_CHANNELS],
            tilt_filters: [tilt; MAX_CROSSTALK_CHANNELS],
        };
        proc.configure_adjacent_topology(count, topology.profile().default_crosstalk_db);
        proc
    }

    pub fn configure_adjacent_topology(&mut self, channel_count: usize, adjacent_db: f64) {
        self.channel_count = channel_count.clamp(2, MAX_CROSSTALK_CHANNELS);
        for row in &mut self.weights {
            row.fill(0.0);
        }
        let adj_lin = db_to_linear(sanitize_f64(adjacent_db).clamp(-72.0, -24.0));
        let next_adj_lin = adj_lin * db_to_linear(-20.0);

        for i in 0..self.channel_count {
            for j in 0..self.channel_count {
                let dist = i.abs_diff(j);
                if dist == 1 {
                    self.weights[i][j] = adj_lin;
                } else if dist == 2 {
                    self.weights[i][j] = next_adj_lin;
                }
            }
        }
        self.enforce_symmetry_and_energy_bound();
    }

    pub fn set_custom_weights(
        &mut self,
        channel_count: usize,
        matrix: &[[f64; MAX_CROSSTALK_CHANNELS]; MAX_CROSSTALK_CHANNELS],
    ) {
        self.channel_count = channel_count.clamp(2, MAX_CROSSTALK_CHANNELS);
        for i in 0..MAX_CROSSTALK_CHANNELS {
            for j in 0..MAX_CROSSTALK_CHANNELS {
                if i < self.channel_count && j < self.channel_count && i != j {
                    self.weights[i][j] = sanitize_f64(matrix[i][j]).abs();
                } else {
                    self.weights[i][j] = 0.0;
                }
            }
        }
        self.enforce_symmetry_and_energy_bound();
    }

    fn enforce_symmetry_and_energy_bound(&mut self) {
        for i in 0..self.channel_count {
            self.weights[i][i] = 0.0;
            for j in (i + 1)..self.channel_count {
                let sym = 0.5 * (self.weights[i][j] + self.weights[j][i]);
                self.weights[i][j] = sym;
                self.weights[j][i] = sym;
            }
        }
        let mut max_row_sum = 0.0_f64;
        for row in self.weights.iter().take(self.channel_count) {
            let sum: f64 = row.iter().take(self.channel_count).sum();
            max_row_sum = max_row_sum.max(sum);
        }
        if max_row_sum > MAX_CROSSTALK_ROW_SUM {
            let scale = MAX_CROSSTALK_ROW_SUM / max_row_sum;
            for row in self.weights.iter_mut().take(self.channel_count) {
                for w in row.iter_mut().take(self.channel_count) {
                    *w *= scale;
                }
            }
        }
    }

    pub fn weight(&self, dst: usize, src: usize) -> f64 {
        if dst < self.channel_count && src < self.channel_count {
            self.weights[dst][src]
        } else {
            0.0
        }
    }

    pub fn row_sum(&self, row: usize) -> f64 {
        if row >= self.channel_count {
            return 0.0;
        }
        self.weights[row].iter().take(self.channel_count).sum()
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, left: f64, right: f64, amount: f64) -> (f64, f64) {
        let l = sanitize_f64(left);
        let r = sanitize_f64(right);
        let amt = sanitize_f64(amount).clamp(0.0, 1.0);
        let tilted_l = self.tilt_filters[0].process_sample(l);
        let tilted_r = self.tilt_filters[1].process_sample(r);
        let w = self.weights[0][1] * amt;
        let out_l = flush_denormal(l + tilted_r * w);
        let out_r = flush_denormal(r + tilted_l * w);
        (out_l, out_r)
    }

    pub fn process_multichannel_block(&mut self, channels: &mut [&mut [f32]], amount: f64) {
        let ch_count = channels.len().min(self.channel_count);
        if ch_count < 2 {
            return;
        }
        let mut frames = channels[0].len();
        for ch in channels.iter().take(ch_count) {
            frames = frames.min(ch.len());
        }
        let amt = sanitize_f64(amount).clamp(0.0, 1.0);

        for frame in 0..frames {
            let mut dry = [0.0_f64; MAX_CROSSTALK_CHANNELS];
            let mut tilted = [0.0_f64; MAX_CROSSTALK_CHANNELS];
            for ch in 0..ch_count {
                let s = sanitize_f32(channels[ch][frame]);
                dry[ch] = s;
                tilted[ch] = self.tilt_filters[ch].process_sample(s);
            }
            for dst in 0..ch_count {
                let mut bleed = 0.0;
                for src in 0..ch_count {
                    let w = self.weights[dst][src];
                    if w > 0.0 {
                        bleed += tilted[src] * w;
                    }
                }
                channels[dst][frame] = flush_denormal(dry[dst] + bleed * amt) as f32;
            }
        }
    }

    pub fn flush_state(&mut self) {
        for f in &mut self.tilt_filters {
            f.flush_state();
        }
    }

    pub fn reset(&mut self) {
        for f in &mut self.tilt_filters {
            f.reset();
        }
    }
}
