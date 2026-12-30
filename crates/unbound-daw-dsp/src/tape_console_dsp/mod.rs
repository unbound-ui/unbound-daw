pub mod console_transformer;
pub mod head_bump_wow;
pub mod hysteresis_ja;
pub mod oversampler_adaa;

#[cfg(test)]
mod tests;

pub use console_transformer::{
    ConsoleTopology, ConsoleTopologyProfile, ConsoleTransformerStage, CrosstalkMatrixProcessor,
    MAX_CROSSTALK_CHANNELS, MAX_CROSSTALK_ROW_SUM,
};
pub use head_bump_wow::{
    BiquadFilter, DeterministicWowFlutterDelay, HeadBumpFilterChain, MAX_HEAD_GAP_UM,
    MIN_HEAD_GAP_UM, TapeEqStandard, TapeNoiseGenerator, TapeSpeedIps, WOW_DELAY_RING_LEN,
    hermite4_interpolate,
};
pub use hysteresis_ja::{
    BiasShelfFilter, JilesAthertonSolver, LANGEVIN_TAYLOR_THRESHOLD, MAX_BIAS_TRIM_DB,
    MIN_BIAS_TRIM_DB, TapeFormula, TapeFormulaPhysics, db_to_linear, langevin, langevin_derivative,
    linear_to_db, sanitize_f32, sanitize_f64,
};
pub use oversampler_adaa::{
    AdaaSaturator, PolyphaseOversampler4x, soft_asym_antiderivative_1, soft_asym_shaper,
    tanh_antiderivative_1,
};

use crate::RenderSeed;
use crate::smoother::{ParamSmoother, flush_denormal};
use thiserror::Error;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_PARAM_SMOOTH_TAU_MS: f64 = 12.0;
pub const DEFAULT_CALIBRATION_REF_DBFS: f64 = -18.0;
pub const TELEMETRY_BH_POINTS: usize = 32;
pub const TELEMETRY_FREQ_POINTS: usize = 32;
pub const VU_BALLISTIC_TAU_SEC: f64 = 0.095;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum TapeConsoleDspError {
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error(
        "stereo buffer length mismatch: in_l={in_l}, in_r={in_r}, out_l={out_l}, out_r={out_r}"
    )]
    BufferLengthMismatch {
        in_l: usize,
        in_r: usize,
        out_l: usize,
        out_r: usize,
    },
    #[error("channel count {count} exceeds maximum {max}")]
    ChannelCountExceeded { count: usize, max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeConsoleDspConfig {
    pub sample_rate_hz: f64,
    pub seed: RenderSeed,
    pub formula: TapeFormula,
    pub speed: TapeSpeedIps,
    pub eq_standard: TapeEqStandard,
    pub topology: ConsoleTopology,
    pub input_drive_db: f64,
    pub output_trim_db: f64,
    pub bias_trim_db: f64,
    pub head_gap_um: f64,
    pub head_bump_amount: f64,
    pub wow_depth: f64,
    pub flutter_depth: f64,
    pub noise_amount: f64,
    pub console_drive_db: f64,
    pub crosstalk_amount: f64,
    pub dry_wet_mix: f64,
    pub calibration_ref_dbfs: f64,
    pub bypass: bool,
}

impl Default for TapeConsoleDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            seed: RenderSeed::new(0x7A9E_C050_2026_0721),
            formula: TapeFormula::Formula456,
            speed: TapeSpeedIps::Ips15,
            eq_standard: TapeEqStandard::Nab,
            topology: ConsoleTopology::BritishVca,
            input_drive_db: 0.0,
            output_trim_db: 0.0,
            bias_trim_db: 0.0,
            head_gap_um: 3.0,
            head_bump_amount: 1.0,
            wow_depth: 0.15,
            flutter_depth: 0.1,
            noise_amount: 0.15,
            console_drive_db: 0.0,
            crosstalk_amount: 0.5,
            dry_wet_mix: 1.0,
            calibration_ref_dbfs: DEFAULT_CALIBRATION_REF_DBFS,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeConsoleTelemetryFrame {
    pub vu_left_db: f32,
    pub vu_right_db: f32,
    pub bus_peak_left_dbfs: f32,
    pub bus_peak_right_dbfs: f32,
    pub bus_rms_left_dbfs: f32,
    pub bus_rms_right_dbfs: f32,
    pub bh_h_points: [f32; TELEMETRY_BH_POINTS],
    pub bh_b_points: [f32; TELEMETRY_BH_POINTS],
    pub freq_hz_points: [f32; TELEMETRY_FREQ_POINTS],
    pub freq_response_db: [f32; TELEMETRY_FREQ_POINTS],
    pub overload_left: bool,
    pub overload_right: bool,
    pub sample_cursor: u64,
}

impl Default for TapeConsoleTelemetryFrame {
    fn default() -> Self {
        Self {
            vu_left_db: -20.0,
            vu_right_db: -20.0,
            bus_peak_left_dbfs: -120.0,
            bus_peak_right_dbfs: -120.0,
            bus_rms_left_dbfs: -120.0,
            bus_rms_right_dbfs: -120.0,
            bh_h_points: [0.0; TELEMETRY_BH_POINTS],
            bh_b_points: [0.0; TELEMETRY_BH_POINTS],
            freq_hz_points: [0.0; TELEMETRY_FREQ_POINTS],
            freq_response_db: [0.0; TELEMETRY_FREQ_POINTS],
            overload_left: false,
            overload_right: false,
            sample_cursor: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct VuBallisticMeter {
    pos: f64,
    vel: f64,
    omega_n: f64,
    zeta: f64,
    dt: f64,
}

impl VuBallisticMeter {
    fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
        Self {
            pos: 0.0,
            vel: 0.0,
            omega_n: 1.0 / VU_BALLISTIC_TAU_SEC,
            zeta: 0.82,
            dt: 1.0 / sr,
        }
    }

    #[inline]
    fn process_sample(&mut self, input: f64) -> f64 {
        let rect = sanitize_f64(input).abs() * 1.110_720_734_539_591_5;
        let acc = self.omega_n * self.omega_n * (rect - self.pos)
            - 2.0 * self.zeta * self.omega_n * self.vel;
        self.vel = flush_denormal(self.vel + acc * self.dt);
        self.pos = flush_denormal((self.pos + self.vel * self.dt).max(0.0));
        self.pos
    }

    fn flush_state(&mut self) {
        self.pos = flush_denormal(self.pos);
        self.vel = flush_denormal(self.vel);
    }

    fn reset(&mut self) {
        self.pos = 0.0;
        self.vel = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct TapeConsoleStudioProcessor {
    sample_rate_hz: f64,
    config: TapeConsoleDspConfig,
    oversampler_l: PolyphaseOversampler4x,
    oversampler_r: PolyphaseOversampler4x,
    hysteresis_l: JilesAthertonSolver,
    hysteresis_r: JilesAthertonSolver,
    head_bump_l: HeadBumpFilterChain,
    head_bump_r: HeadBumpFilterChain,
    wow_l: DeterministicWowFlutterDelay,
    wow_r: DeterministicWowFlutterDelay,
    noise_l: TapeNoiseGenerator,
    noise_r: TapeNoiseGenerator,
    transformer_l: ConsoleTransformerStage,
    transformer_r: ConsoleTransformerStage,
    crosstalk: CrosstalkMatrixProcessor,
    input_drive_smoother: ParamSmoother,
    output_trim_smoother: ParamSmoother,
    console_drive_smoother: ParamSmoother,
    crosstalk_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    noise_smoother: ParamSmoother,
    bypass_smoother: ParamSmoother,
    vu_l: VuBallisticMeter,
    vu_r: VuBallisticMeter,
    telemetry: TapeConsoleTelemetryFrame,
    telemetry_curves_dirty: bool,
    sample_cursor: u64,
}

impl TapeConsoleStudioProcessor {
    pub fn new(config: TapeConsoleDspConfig) -> Result<Self, TapeConsoleDspError> {
        if !config.sample_rate_hz.is_finite()
            || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeConsoleDspError::InvalidSampleRate {
                sample_rate_hz: config.sample_rate_hz,
            });
        }
        let sr = config.sample_rate_hz;
        let sr_4x = sr * 4.0;

        let in_drive_lin = db_to_linear(sanitize_f64(config.input_drive_db).clamp(-18.0, 24.0));
        let out_trim_lin = db_to_linear(sanitize_f64(config.output_trim_db).clamp(-24.0, 24.0));
        let con_drive_lin = db_to_linear(sanitize_f64(config.console_drive_db).clamp(-12.0, 18.0));
        let xtalk = sanitize_f64(config.crosstalk_amount).clamp(0.0, 1.0);
        let mix = sanitize_f64(config.dry_wet_mix).clamp(0.0, 1.0);
        let noise_amt = sanitize_f64(config.noise_amount).clamp(0.0, 1.0);
        let bypass_val = if config.bypass { 0.0 } else { 1.0 };

        let mut proc = Self {
            sample_rate_hz: sr,
            config,
            oversampler_l: PolyphaseOversampler4x::new(),
            oversampler_r: PolyphaseOversampler4x::new(),
            hysteresis_l: JilesAthertonSolver::new(config.formula, config.bias_trim_db, sr_4x),
            hysteresis_r: JilesAthertonSolver::new(config.formula, config.bias_trim_db, sr_4x),
            head_bump_l: HeadBumpFilterChain::new(
                sr,
                config.speed,
                config.formula,
                config.eq_standard,
                config.head_gap_um,
                config.head_bump_amount,
            ),
            head_bump_r: HeadBumpFilterChain::new(
                sr,
                config.speed,
                config.formula,
                config.eq_standard,
                config.head_gap_um,
                config.head_bump_amount,
            ),
            wow_l: DeterministicWowFlutterDelay::new(
                sr,
                config.seed,
                0x1111_0001,
                config.speed,
                config.wow_depth,
                config.flutter_depth,
            ),
            wow_r: DeterministicWowFlutterDelay::new(
                sr,
                config.seed,
                0x2222_0002,
                config.speed,
                config.wow_depth,
                config.flutter_depth,
            ),
            noise_l: TapeNoiseGenerator::new(
                sr,
                config.seed,
                0x3333_0001,
                config.formula,
                config.speed,
            ),
            noise_r: TapeNoiseGenerator::new(
                sr,
                config.seed,
                0x4444_0002,
                config.formula,
                config.speed,
            ),
            transformer_l: ConsoleTransformerStage::new(sr, config.topology),
            transformer_r: ConsoleTransformerStage::new(sr, config.topology),
            crosstalk: CrosstalkMatrixProcessor::new(sr, 2, config.topology),
            input_drive_smoother: ParamSmoother::new(in_drive_lin, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            output_trim_smoother: ParamSmoother::new(out_trim_lin, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            console_drive_smoother: ParamSmoother::new(
                con_drive_lin,
                DEFAULT_PARAM_SMOOTH_TAU_MS,
                sr,
            ),
            crosstalk_smoother: ParamSmoother::new(xtalk, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            dry_wet_smoother: ParamSmoother::new(mix, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            noise_smoother: ParamSmoother::new(noise_amt, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            bypass_smoother: ParamSmoother::new(bypass_val, DEFAULT_PARAM_SMOOTH_TAU_MS, sr),
            vu_l: VuBallisticMeter::new(sr),
            vu_r: VuBallisticMeter::new(sr),
            telemetry: TapeConsoleTelemetryFrame::default(),
            telemetry_curves_dirty: true,
            sample_cursor: 0,
        };
        proc.refresh_telemetry_curves();
        Ok(proc)
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn config(&self) -> TapeConsoleDspConfig {
        self.config
    }

    pub const fn telemetry(&self) -> TapeConsoleTelemetryFrame {
        self.telemetry
    }

    pub fn set_formula(&mut self, formula: TapeFormula) {
        if self.config.formula != formula {
            self.config.formula = formula;
            self.hysteresis_l.set_formula(formula);
            self.hysteresis_r.set_formula(formula);
            self.noise_l.configure(formula, self.config.speed);
            self.noise_r.configure(formula, self.config.speed);
            self.reconfigure_head_filters();
            self.telemetry_curves_dirty = true;
        }
    }

    pub fn set_speed(&mut self, speed: TapeSpeedIps) {
        if self.config.speed != speed {
            self.config.speed = speed;
            self.wow_l
                .set_params(speed, self.config.wow_depth, self.config.flutter_depth);
            self.wow_r
                .set_params(speed, self.config.wow_depth, self.config.flutter_depth);
            self.noise_l.configure(self.config.formula, speed);
            self.noise_r.configure(self.config.formula, speed);
            self.reconfigure_head_filters();
            self.telemetry_curves_dirty = true;
        }
    }

    pub fn set_eq_standard(&mut self, eq_standard: TapeEqStandard) {
        if self.config.eq_standard != eq_standard {
            self.config.eq_standard = eq_standard;
            self.reconfigure_head_filters();
            self.telemetry_curves_dirty = true;
        }
    }

    pub fn set_topology(&mut self, topology: ConsoleTopology) {
        if self.config.topology != topology {
            self.config.topology = topology;
            self.transformer_l.set_topology(topology);
            self.transformer_r.set_topology(topology);
            self.crosstalk
                .configure_adjacent_topology(2, topology.profile().default_crosstalk_db);
            self.telemetry_curves_dirty = true;
        }
    }

    pub fn set_input_drive_db(&mut self, drive_db: f64) {
        let clamped = sanitize_f64(drive_db).clamp(-18.0, 24.0);
        self.config.input_drive_db = clamped;
        self.input_drive_smoother.set_target(db_to_linear(clamped));
        self.telemetry_curves_dirty = true;
    }

    pub fn set_output_trim_db(&mut self, trim_db: f64) {
        let clamped = sanitize_f64(trim_db).clamp(-24.0, 24.0);
        self.config.output_trim_db = clamped;
        self.output_trim_smoother.set_target(db_to_linear(clamped));
    }

    pub fn set_bias_trim_db(&mut self, bias_db: f64) {
        let clamped = sanitize_f64(bias_db).clamp(MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB);
        self.config.bias_trim_db = clamped;
        self.hysteresis_l.set_bias_trim_db(clamped);
        self.hysteresis_r.set_bias_trim_db(clamped);
        self.telemetry_curves_dirty = true;
    }

    pub fn set_head_gap_um(&mut self, head_gap_um: f64) {
        let clamped = sanitize_f64(head_gap_um).clamp(MIN_HEAD_GAP_UM, MAX_HEAD_GAP_UM);
        self.config.head_gap_um = clamped;
        self.reconfigure_head_filters();
        self.telemetry_curves_dirty = true;
    }

    pub fn set_head_bump_amount(&mut self, amount: f64) {
        let clamped = sanitize_f64(amount).clamp(0.0, 2.0);
        self.config.head_bump_amount = clamped;
        self.reconfigure_head_filters();
        self.telemetry_curves_dirty = true;
    }

    pub fn set_wow_flutter(&mut self, wow_depth: f64, flutter_depth: f64) {
        self.config.wow_depth = sanitize_f64(wow_depth).clamp(0.0, 1.0);
        self.config.flutter_depth = sanitize_f64(flutter_depth).clamp(0.0, 1.0);
        self.wow_l.set_params(
            self.config.speed,
            self.config.wow_depth,
            self.config.flutter_depth,
        );
        self.wow_r.set_params(
            self.config.speed,
            self.config.wow_depth,
            self.config.flutter_depth,
        );
    }

    pub fn set_noise_amount(&mut self, noise_amount: f64) {
        let clamped = sanitize_f64(noise_amount).clamp(0.0, 1.0);
        self.config.noise_amount = clamped;
        self.noise_smoother.set_target(clamped);
    }

    pub fn set_console_drive_db(&mut self, console_drive_db: f64) {
        let clamped = sanitize_f64(console_drive_db).clamp(-12.0, 18.0);
        self.config.console_drive_db = clamped;
        self.console_drive_smoother
            .set_target(db_to_linear(clamped));
    }

    pub fn set_crosstalk_amount(&mut self, crosstalk_amount: f64) {
        let clamped = sanitize_f64(crosstalk_amount).clamp(0.0, 1.0);
        self.config.crosstalk_amount = clamped;
        self.crosstalk_smoother.set_target(clamped);
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) {
        let clamped = sanitize_f64(mix).clamp(0.0, 1.0);
        self.config.dry_wet_mix = clamped;
        self.dry_wet_smoother.set_target(clamped);
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.bypass_smoother
            .set_target(if bypass { 0.0 } else { 1.0 });
    }

    fn reconfigure_head_filters(&mut self) {
        self.head_bump_l.configure(
            self.config.speed,
            self.config.formula,
            self.config.eq_standard,
            self.config.head_gap_um,
            self.config.head_bump_amount,
        );
        self.head_bump_r.configure(
            self.config.speed,
            self.config.formula,
            self.config.eq_standard,
            self.config.head_gap_um,
            self.config.head_bump_amount,
        );
    }

    pub fn refresh_telemetry_curves(&mut self) {
        let drive_lin = db_to_linear(self.config.input_drive_db);
        JilesAthertonSolver::sample_bh_loop(
            self.config.formula,
            self.config.bias_trim_db,
            drive_lin,
            &mut self.telemetry.bh_h_points,
            &mut self.telemetry.bh_b_points,
        );

        let f_min = 20.0_f64;
        let f_max = 20_000.0_f64;
        let ratio = f_max / f_min;
        let denom = (TELEMETRY_FREQ_POINTS - 1).max(1) as f64;
        for i in 0..TELEMETRY_FREQ_POINTS {
            let freq = f_min * ratio.powf((i as f64) / denom);
            self.telemetry.freq_hz_points[i] = freq as f32;
            let resp_db =
                self.head_bump_l.magnitude_db(freq) + self.transformer_l.magnitude_db(freq);
            self.telemetry.freq_response_db[i] = sanitize_f64(resp_db) as f32;
        }
        self.telemetry_curves_dirty = false;
    }

    pub fn reset(&mut self) {
        self.oversampler_l.reset();
        self.oversampler_r.reset();
        self.hysteresis_l.reset();
        self.hysteresis_r.reset();
        self.head_bump_l.reset();
        self.head_bump_r.reset();
        self.wow_l.reset();
        self.wow_r.reset();
        self.noise_l.reset();
        self.noise_r.reset();
        self.transformer_l.reset();
        self.transformer_r.reset();
        self.crosstalk.reset();
        self.input_drive_smoother
            .reset(db_to_linear(self.config.input_drive_db.clamp(-18.0, 24.0)));
        self.output_trim_smoother
            .reset(db_to_linear(self.config.output_trim_db.clamp(-24.0, 24.0)));
        self.console_drive_smoother.reset(db_to_linear(
            self.config.console_drive_db.clamp(-12.0, 18.0),
        ));
        self.crosstalk_smoother
            .reset(self.config.crosstalk_amount.clamp(0.0, 1.0));
        self.dry_wet_smoother
            .reset(self.config.dry_wet_mix.clamp(0.0, 1.0));
        self.noise_smoother
            .reset(self.config.noise_amount.clamp(0.0, 1.0));
        self.bypass_smoother
            .reset(if self.config.bypass { 0.0 } else { 1.0 });
        self.vu_l.reset();
        self.vu_r.reset();
        self.sample_cursor = 0;
        self.telemetry = TapeConsoleTelemetryFrame::default();
        self.refresh_telemetry_curves();
    }

    #[inline]
    fn process_stereo_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64, f64, f64) {
        let dry_l = sanitize_f64(in_l);
        let dry_r = sanitize_f64(in_r);

        let drive_in = self.input_drive_smoother.next();
        let trim_out = self.output_trim_smoother.next();
        let con_drive = self.console_drive_smoother.next();
        let xtalk_amt = self.crosstalk_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();
        let noise_amt = self.noise_smoother.next();
        let active_mix = self.bypass_smoother.next();

        let driven_l = dry_l * drive_in;
        let driven_r = dry_r * drive_in;

        let hyst_l = &mut self.hysteresis_l;
        let tx_l = &mut self.transformer_l;
        let nl_l = self.oversampler_l.process_4x(driven_l, |s| {
            let m = hyst_l.process_sample(s);
            tx_l.process_core_4x(m, con_drive)
        });

        let hyst_r = &mut self.hysteresis_r;
        let tx_r = &mut self.transformer_r;
        let nl_r = self.oversampler_r.process_4x(driven_r, |s| {
            let m = hyst_r.process_sample(s);
            tx_r.process_core_4x(m, con_drive)
        });

        let head_l = self.head_bump_l.process_sample(nl_l);
        let head_r = self.head_bump_r.process_sample(nl_r);

        let wow_l = self.wow_l.process_sample(head_l);
        let wow_r = self.wow_r.process_sample(head_r);

        let hiss_l = self.noise_l.next_sample(noise_amt);
        let hiss_r = self.noise_r.next_sample(noise_amt);

        let post_l = self.transformer_l.process_post_1x(wow_l + hiss_l);
        let post_r = self.transformer_r.process_post_1x(wow_r + hiss_r);

        let (xt_l, xt_r) = self
            .crosstalk
            .process_stereo_sample(post_l, post_r, xtalk_amt);

        let wet_l = xt_l * trim_out;
        let wet_r = xt_r * trim_out;

        let mix_factor = dry_wet * active_mix;
        let out_l = flush_denormal(dry_l * (1.0 - mix_factor) + wet_l * mix_factor);
        let out_r = flush_denormal(dry_r * (1.0 - mix_factor) + wet_r * mix_factor);

        let vu_lin_l = self.vu_l.process_sample(out_l);
        let vu_lin_r = self.vu_r.process_sample(out_r);

        (out_l, out_r, vu_lin_l, vu_lin_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), TapeConsoleDspError> {
        let frames = in_l.len();
        if in_r.len() != frames || out_l.len() != frames || out_r.len() != frames {
            return Err(TapeConsoleDspError::BufferLengthMismatch {
                in_l: in_l.len(),
                in_r: in_r.len(),
                out_l: out_l.len(),
                out_r: out_r.len(),
            });
        }

        if self.telemetry_curves_dirty {
            self.refresh_telemetry_curves();
        }

        let mut peak_l = 0.0_f64;
        let mut peak_r = 0.0_f64;
        let mut sum_sq_l = 0.0_f64;
        let mut sum_sq_r = 0.0_f64;
        let mut last_vu_l = 0.0_f64;
        let mut last_vu_r = 0.0_f64;

        for i in 0..frames {
            let (ol, or, vl, vr) =
                self.process_stereo_sample(sanitize_f32(in_l[i]), sanitize_f32(in_r[i]));
            out_l[i] = ol as f32;
            out_r[i] = or as f32;

            let al = ol.abs();
            let ar = or.abs();
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }
            sum_sq_l += ol * ol;
            sum_sq_r += or * or;
            last_vu_l = vl;
            last_vu_r = vr;
            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }

        self.flush_all_states();

        if frames > 0 {
            let inv_n = 1.0 / (frames as f64);
            let rms_l = (sum_sq_l * inv_n).sqrt();
            let rms_r = (sum_sq_r * inv_n).sqrt();
            let ref_db = sanitize_f64(self.config.calibration_ref_dbfs).clamp(-24.0, -6.0);
            let vu_db_l = (linear_to_db(last_vu_l) - ref_db).clamp(-20.0, 6.0);
            let vu_db_r = (linear_to_db(last_vu_r) - ref_db).clamp(-20.0, 6.0);

            self.telemetry.vu_left_db = vu_db_l as f32;
            self.telemetry.vu_right_db = vu_db_r as f32;
            self.telemetry.bus_peak_left_dbfs = linear_to_db(peak_l) as f32;
            self.telemetry.bus_peak_right_dbfs = linear_to_db(peak_r) as f32;
            self.telemetry.bus_rms_left_dbfs = linear_to_db(rms_l) as f32;
            self.telemetry.bus_rms_right_dbfs = linear_to_db(rms_r) as f32;
            self.telemetry.overload_left = vu_db_l >= 3.0 || peak_l >= 0.99;
            self.telemetry.overload_right = vu_db_r >= 3.0 || peak_r >= 0.99;
        }
        self.telemetry.sample_cursor = self.sample_cursor;
        Ok(())
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TapeConsoleDspError> {
        let frames = left.len();
        if right.len() != frames {
            return Err(TapeConsoleDspError::BufferLengthMismatch {
                in_l: frames,
                in_r: right.len(),
                out_l: frames,
                out_r: right.len(),
            });
        }

        if self.telemetry_curves_dirty {
            self.refresh_telemetry_curves();
        }

        let mut peak_l = 0.0_f64;
        let mut peak_r = 0.0_f64;
        let mut sum_sq_l = 0.0_f64;
        let mut sum_sq_r = 0.0_f64;
        let mut last_vu_l = 0.0_f64;
        let mut last_vu_r = 0.0_f64;

        for i in 0..frames {
            let (ol, or, vl, vr) =
                self.process_stereo_sample(sanitize_f32(left[i]), sanitize_f32(right[i]));
            left[i] = ol as f32;
            right[i] = or as f32;

            let al = ol.abs();
            let ar = or.abs();
            if al > peak_l {
                peak_l = al;
            }
            if ar > peak_r {
                peak_r = ar;
            }
            sum_sq_l += ol * ol;
            sum_sq_r += or * or;
            last_vu_l = vl;
            last_vu_r = vr;
            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }

        self.flush_all_states();

        if frames > 0 {
            let inv_n = 1.0 / (frames as f64);
            let rms_l = (sum_sq_l * inv_n).sqrt();
            let rms_r = (sum_sq_r * inv_n).sqrt();
            let ref_db = sanitize_f64(self.config.calibration_ref_dbfs).clamp(-24.0, -6.0);
            let vu_db_l = (linear_to_db(last_vu_l) - ref_db).clamp(-20.0, 6.0);
            let vu_db_r = (linear_to_db(last_vu_r) - ref_db).clamp(-20.0, 6.0);

            self.telemetry.vu_left_db = vu_db_l as f32;
            self.telemetry.vu_right_db = vu_db_r as f32;
            self.telemetry.bus_peak_left_dbfs = linear_to_db(peak_l) as f32;
            self.telemetry.bus_peak_right_dbfs = linear_to_db(peak_r) as f32;
            self.telemetry.bus_rms_left_dbfs = linear_to_db(rms_l) as f32;
            self.telemetry.bus_rms_right_dbfs = linear_to_db(rms_r) as f32;
            self.telemetry.overload_left = vu_db_l >= 3.0 || peak_l >= 0.99;
            self.telemetry.overload_right = vu_db_r >= 3.0 || peak_r >= 0.99;
        }
        self.telemetry.sample_cursor = self.sample_cursor;
        Ok(())
    }

    pub fn process_offline(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>), TapeConsoleDspError> {
        let len = in_l.len();
        if in_r.len() != len {
            return Err(TapeConsoleDspError::BufferLengthMismatch {
                in_l: len,
                in_r: in_r.len(),
                out_l: len,
                out_r: len,
            });
        }
        let mut out_l = vec![0.0_f32; len];
        let mut out_r = vec![0.0_f32; len];
        self.process_block(in_l, in_r, &mut out_l, &mut out_r)?;
        Ok((out_l, out_r))
    }

    fn flush_all_states(&mut self) {
        self.oversampler_l.flush_state();
        self.oversampler_r.flush_state();
        self.hysteresis_l.flush_state();
        self.hysteresis_r.flush_state();
        self.head_bump_l.flush_state();
        self.head_bump_r.flush_state();
        self.wow_l.flush_state();
        self.wow_r.flush_state();
        self.noise_l.flush_state();
        self.noise_r.flush_state();
        self.transformer_l.flush_state();
        self.transformer_r.flush_state();
        self.crosstalk.flush_state();
        self.vu_l.flush_state();
        self.vu_r.flush_state();
    }
}
