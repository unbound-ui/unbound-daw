use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use serde::{Deserialize, Serialize};

use crate::fx_mastering_dynamics::common::{
    Biquad, DEFAULT_SMOOTHING_TAU_MS, db_to_linear, sanitize_sample_f64, validate_finite_range,
    validate_sample_rate, validate_stereo_io, validate_stereo_slices,
};
use crate::fx_mastering_dynamics::error::MasteringDynamicsError;
use crate::smoother::{ParamSmoother, flush_denormal};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaturationMode {
    Tape,
    Tube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
}

impl OversamplingFactor {
    #[inline]
    pub const fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnalogSaturatorConfig {
    pub mode: SaturationMode,
    pub oversampling: OversamplingFactor,
    pub drive_db: f64,
    pub bias: f64,
    pub tone: f64,
    pub auto_gain: bool,
    pub output_gain_db: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for AnalogSaturatorConfig {
    fn default() -> Self {
        Self {
            mode: SaturationMode::Tape,
            oversampling: OversamplingFactor::X2,
            drive_db: 6.0,
            bias: 0.0,
            tone: 0.0,
            auto_gain: true,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl AnalogSaturatorConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), MasteringDynamicsError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_finite_range("drive_db", self.drive_db, 0.0, 30.0)?;
        validate_finite_range("bias", self.bias, -1.0, 1.0)?;
        validate_finite_range("tone", self.tone, -1.0, 1.0)?;
        validate_finite_range("output_gain_db", self.output_gain_db, -24.0, 24.0)?;
        validate_finite_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_finite_range("smoothing_tau_ms", self.smoothing_tau_ms, 0.5, 50.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let r = (1.0 - (TAU * 10.0 / sample_rate_hz)).clamp(0.95, 0.9999);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(x - self.x_prev + self.r * self.y_prev);
        self.x_prev = x;
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct SaturatorChannel {
    up_lpf1: Biquad,
    up_lpf2: Biquad,
    down_lpf1: Biquad,
    down_lpf2: Biquad,
    tone_filter: Biquad,
    dc_blocker: DcBlocker,
    hysteresis_state: f64,
}

impl SaturatorChannel {
    fn new(sample_rate_hz: f64, oversampling: OversamplingFactor, tone: f64) -> Self {
        let mut ch = Self {
            up_lpf1: Biquad::bypass(),
            up_lpf2: Biquad::bypass(),
            down_lpf1: Biquad::bypass(),
            down_lpf2: Biquad::bypass(),
            tone_filter: Biquad::bypass(),
            dc_blocker: DcBlocker::new(sample_rate_hz),
            hysteresis_state: 0.0,
        };
        ch.configure_oversampling(sample_rate_hz, oversampling);
        ch.configure_tone(sample_rate_hz, tone);
        ch
    }

    fn configure_oversampling(&mut self, sample_rate_hz: f64, oversampling: OversamplingFactor) {
        let factor = oversampling.factor();
        if factor == 1 {
            self.up_lpf1.set_bypass();
            self.up_lpf2.set_bypass();
            self.down_lpf1.set_bypass();
            self.down_lpf2.set_bypass();
        } else {
            let os_sr = sample_rate_hz * (factor as f64);
            let cutoff_hz = sample_rate_hz * 0.44;
            self.up_lpf1.set_low_pass(os_sr, cutoff_hz, FRAC_1_SQRT_2);
            self.up_lpf2.set_low_pass(os_sr, cutoff_hz, FRAC_1_SQRT_2);
            self.down_lpf1.set_low_pass(os_sr, cutoff_hz, FRAC_1_SQRT_2);
            self.down_lpf2.set_low_pass(os_sr, cutoff_hz, FRAC_1_SQRT_2);
        }
        self.up_lpf1.reset();
        self.up_lpf2.reset();
        self.down_lpf1.reset();
        self.down_lpf2.reset();
    }

    fn configure_tone(&mut self, sample_rate_hz: f64, tone: f64) {
        let shelf_freq = 3000.0_f64.min(sample_rate_hz * 0.35);
        self.tone_filter
            .set_high_shelf(sample_rate_hz, shelf_freq, FRAC_1_SQRT_2, tone * 6.0);
    }

    fn reset(&mut self) {
        self.up_lpf1.reset();
        self.up_lpf2.reset();
        self.down_lpf1.reset();
        self.down_lpf2.reset();
        self.tone_filter.reset();
        self.dc_blocker.reset();
        self.hysteresis_state = 0.0;
    }

    #[inline]
    fn shape_sample(&mut self, x: f64, mode: SaturationMode, drive_lin: f64, bias: f64) -> f64 {
        let driven = x * drive_lin;
        match mode {
            SaturationMode::Tape => {
                let magnet = driven + 0.14 * self.hysteresis_state + 0.25 * bias;
                let shaped = magnet.tanh() + 0.08 * (magnet / (1.0 + magnet * magnet));
                self.hysteresis_state =
                    flush_denormal(0.85 * self.hysteresis_state + 0.15 * shaped);
                shaped - (0.25 * bias).tanh()
            }
            SaturationMode::Tube => {
                let effective_bias = 0.28 + 0.32 * bias;
                let shifted = driven + effective_bias;
                let shaped = if shifted >= 0.0 {
                    (shifted * 1.15).tanh()
                } else {
                    (shifted * 0.72).tanh() * 0.92
                };
                let rest = (effective_bias * 1.15).tanh();
                shaped - rest
            }
        }
    }

    #[inline]
    fn process_sample(
        &mut self,
        x: f64,
        mode: SaturationMode,
        oversampling: OversamplingFactor,
        drive_lin: f64,
        bias: f64,
        auto_gain: bool,
    ) -> f64 {
        let factor = oversampling.factor();
        let shaped = if factor == 1 {
            self.shape_sample(x, mode, drive_lin, bias)
        } else {
            let mut acc = 0.0;
            let scale = factor as f64;
            for step in 0..factor {
                let up_in = if step == 0 { x * scale } else { 0.0 };
                let interp = self.up_lpf2.process(self.up_lpf1.process(up_in));
                let nl = self.shape_sample(interp, mode, drive_lin, bias);
                let filtered = self.down_lpf2.process(self.down_lpf1.process(nl));
                if step == 0 {
                    acc = filtered;
                }
            }
            acc
        };

        let dc_free = self.dc_blocker.process(shaped);
        let toned = self.tone_filter.process(dc_free);

        let comp = if auto_gain {
            let ref_out = (0.35 * drive_lin).tanh().max(0.05);
            (0.35 / ref_out).clamp(0.15, 1.0)
        } else {
            1.0
        };

        flush_denormal(toned * comp)
    }
}

#[derive(Debug, Clone)]
pub struct AnalogSaturator {
    sample_rate_hz: f64,
    config: AnalogSaturatorConfig,
    ch_l: SaturatorChannel,
    ch_r: SaturatorChannel,
    drive_db: ParamSmoother,
    bias: ParamSmoother,
    output_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
}

impl AnalogSaturator {
    pub fn new(
        config: AnalogSaturatorConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringDynamicsError> {
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        Ok(Self {
            sample_rate_hz,
            ch_l: SaturatorChannel::new(sample_rate_hz, config.oversampling, config.tone),
            ch_r: SaturatorChannel::new(sample_rate_hz, config.oversampling, config.tone),
            drive_db: ParamSmoother::new(config.drive_db, tau, sample_rate_hz),
            bias: ParamSmoother::new(config.bias, tau, sample_rate_hz),
            output_gain_db: ParamSmoother::new(config.output_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            config,
        })
    }

    pub fn config(&self) -> &AnalogSaturatorConfig {
        &self.config
    }

    pub fn set_mode(&mut self, mode: SaturationMode) {
        self.config.mode = mode;
    }

    pub fn set_oversampling(&mut self, oversampling: OversamplingFactor) {
        if self.config.oversampling != oversampling {
            self.config.oversampling = oversampling;
            self.ch_l
                .configure_oversampling(self.sample_rate_hz, oversampling);
            self.ch_r
                .configure_oversampling(self.sample_rate_hz, oversampling);
        }
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("drive_db", drive_db, 0.0, 30.0)?;
        self.config.drive_db = drive_db;
        self.drive_db.set_target(drive_db);
        Ok(())
    }

    pub fn set_bias(&mut self, bias: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("bias", bias, -1.0, 1.0)?;
        self.config.bias = bias;
        self.bias.set_target(bias);
        Ok(())
    }

    pub fn set_tone(&mut self, tone: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("tone", tone, -1.0, 1.0)?;
        self.config.tone = tone;
        self.ch_l.configure_tone(self.sample_rate_hz, tone);
        self.ch_r.configure_tone(self.sample_rate_hz, tone);
        Ok(())
    }

    pub fn set_auto_gain(&mut self, auto_gain: bool) {
        self.config.auto_gain = auto_gain;
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("output_gain_db", gain_db, -24.0, 24.0)?;
        self.config.output_gain_db = gain_db;
        self.output_gain_db.set_target(gain_db);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), MasteringDynamicsError> {
        validate_finite_range("dry_wet", dry_wet, 0.0, 1.0)?;
        self.config.dry_wet = dry_wet;
        self.dry_wet.set_target(dry_wet);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.ch_l.reset();
        self.ch_r.reset();
    }

    pub const fn latency_samples(&self) -> usize {
        match self.config.oversampling {
            OversamplingFactor::X1 => 0,
            OversamplingFactor::X2 | OversamplingFactor::X4 => 2,
        }
    }

    #[inline]
    pub fn process_frame_f64(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample_f64(in_l);
        let dry_r = sanitize_sample_f64(in_r);

        let drive_lin = db_to_linear(self.drive_db.next());
        let bias = self.bias.next();
        let out_gain = db_to_linear(self.output_gain_db.next());
        let mix = self.dry_wet.next();

        let wet_l = self.ch_l.process_sample(
            dry_l,
            self.config.mode,
            self.config.oversampling,
            drive_lin,
            bias,
            self.config.auto_gain,
        );
        let wet_r = self.ch_r.process_sample(
            dry_r,
            self.config.mode,
            self.config.oversampling,
            drive_lin,
            bias,
            self.config.auto_gain,
        );

        let out_l = flush_denormal((dry_l * (1.0 - mix) + wet_l * mix) * out_gain);
        let out_r = flush_denormal((dry_r * (1.0 - mix) + wet_r * mix) * out_gain);
        (out_l, out_r)
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(f64::from(in_l), f64::from(in_r));
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_slices(left, right)?;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_offline(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), MasteringDynamicsError> {
        validate_stereo_io(in_l, in_r, out_l, out_r)?;
        for (((&il, &ir), ol), or) in in_l
            .iter()
            .zip(in_r.iter())
            .zip(out_l.iter_mut())
            .zip(out_r.iter_mut())
        {
            let (yl, yr) = self.process_frame(il, ir);
            *ol = yl;
            *or = yr;
        }
        Ok(())
    }
}
