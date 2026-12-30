use std::f64::consts::SQRT_2;

use crate::RenderSeed;
use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{AnalogTapeConfig, TapeMeterTelemetry};
use super::error::{AnalogTapeDspError, db_to_linear, sanitize_f32, validate_sample_rate};
use super::head_model::{HeadResponseModel, TapeEmphasisPair};
use super::hysteresis::JilesAthertonCore;
use super::noise_floor::TapeNoiseFloor;
use super::oversampler::HalfBandOversampler4x;
use super::vu_ballistics::StereoVuBallistics;
use super::wow_flutter::StereoWowFlutter;

const PARAM_SMOOTH_TAU_MS: f64 = 5.0;

#[derive(Debug, Clone)]
pub struct AnalogTapeEngine {
    sample_rate_hz: f64,
    config: AnalogTapeConfig,
    seed: RenderSeed,
    input_drive_smoother: ParamSmoother,
    output_trim_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    bypass_smoother: ParamSmoother,
    emphasis: [TapeEmphasisPair; 2],
    oversampler: [HalfBandOversampler4x; 2],
    hysteresis: [JilesAthertonCore; 2],
    head_model: [HeadResponseModel; 2],
    wow_flutter: StereoWowFlutter,
    noise_floor: TapeNoiseFloor,
    vu_input: StereoVuBallistics,
    vu_output: StereoVuBallistics,
    telemetry: TapeMeterTelemetry,
}

impl AnalogTapeEngine {
    pub fn new(
        sample_rate_hz: f64,
        config: AnalogTapeConfig,
        seed: RenderSeed,
    ) -> Result<Self, AnalogTapeDspError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;

        let physics = config.physics();
        let internal_sr = sr * (config.oversampling.factor() as f64);
        let ref_dbfs = config.calibration.reference_dbfs();

        let input_drive_gain = db_to_linear(config.input_drive_db);
        let output_trim_gain = db_to_linear(config.output_trim_db);
        let bypass_val = if config.bypass { 1.0 } else { 0.0 };

        let emphasis_ch = TapeEmphasisPair::new(sr, config.eq_standard);
        let oversampler_ch = HalfBandOversampler4x::new(config.oversampling);
        let hysteresis_ch = JilesAthertonCore::new(
            internal_sr,
            physics,
            config.bias_trim,
            config.saturation_amount,
        );
        let head_ch = HeadResponseModel::new(sr, physics, config.head_bump_db);

        let wow_flutter = StereoWowFlutter::new(
            sr,
            seed,
            physics.wow_depth_pct,
            physics.flutter_depth_pct,
            config.wow_amount,
            config.flutter_amount,
        );
        let noise_floor = TapeNoiseFloor::new(
            sr,
            seed,
            config.speed,
            config.hiss_enabled,
            config.hiss_level_db,
            config.hum_frequency,
            config.hum_level_db,
        );

        let mut engine = Self {
            sample_rate_hz: sr,
            config,
            seed,
            input_drive_smoother: ParamSmoother::new(input_drive_gain, PARAM_SMOOTH_TAU_MS, sr),
            output_trim_smoother: ParamSmoother::new(output_trim_gain, PARAM_SMOOTH_TAU_MS, sr),
            dry_wet_smoother: ParamSmoother::new(config.dry_wet, PARAM_SMOOTH_TAU_MS, sr),
            bypass_smoother: ParamSmoother::new(bypass_val, PARAM_SMOOTH_TAU_MS, sr),
            emphasis: [emphasis_ch, emphasis_ch],
            oversampler: [oversampler_ch, oversampler_ch],
            hysteresis: [hysteresis_ch, hysteresis_ch],
            head_model: [head_ch, head_ch],
            wow_flutter,
            noise_floor,
            vu_input: StereoVuBallistics::new(sr, ref_dbfs),
            vu_output: StereoVuBallistics::new(sr, ref_dbfs),
            telemetry: TapeMeterTelemetry::default(),
        };
        engine.refresh_telemetry();
        Ok(engine)
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn config(&self) -> AnalogTapeConfig {
        self.config
    }

    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub const fn latency_samples(&self) -> usize {
        self.oversampler[0].latency_samples()
    }

    pub const fn telemetry(&self) -> TapeMeterTelemetry {
        self.telemetry
    }

    pub fn set_config(&mut self, config: AnalogTapeConfig) -> Result<(), AnalogTapeDspError> {
        config.validate()?;
        let sr = self.sample_rate_hz;
        let physics = config.physics();
        let internal_sr = sr * (config.oversampling.factor() as f64);
        let ref_dbfs = config.calibration.reference_dbfs();

        self.input_drive_smoother
            .set_target(db_to_linear(config.input_drive_db));
        self.output_trim_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.dry_wet_smoother.set_target(config.dry_wet);
        self.bypass_smoother
            .set_target(if config.bypass { 1.0 } else { 0.0 });

        for ch in 0..2 {
            self.emphasis[ch].update(sr, config.eq_standard);
            self.oversampler[ch].set_mode(config.oversampling);
            self.hysteresis[ch].update_params(
                internal_sr,
                physics,
                config.bias_trim,
                config.saturation_amount,
            );
            self.head_model[ch].update(sr, physics, config.head_bump_db);
        }

        self.wow_flutter.update_params(
            sr,
            physics.wow_depth_pct,
            physics.flutter_depth_pct,
            config.wow_amount,
            config.flutter_amount,
        );
        self.noise_floor.update_params(
            sr,
            config.speed,
            config.hiss_enabled,
            config.hiss_level_db,
            config.hum_frequency,
            config.hum_level_db,
        );
        self.vu_input.update_params(sr, ref_dbfs);
        self.vu_output.update_params(sr, ref_dbfs);

        self.config = config;
        self.refresh_telemetry();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.input_drive_smoother
            .reset(db_to_linear(self.config.input_drive_db));
        self.output_trim_smoother
            .reset(db_to_linear(self.config.output_trim_db));
        self.dry_wet_smoother.reset(self.config.dry_wet);
        self.bypass_smoother
            .reset(if self.config.bypass { 1.0 } else { 0.0 });

        for ch in 0..2 {
            self.emphasis[ch].reset();
            self.oversampler[ch].reset();
            self.hysteresis[ch].reset();
            self.head_model[ch].reset();
        }
        self.wow_flutter.reset();
        self.noise_floor.reset();
        self.vu_input.reset();
        self.vu_output.reset();
        self.refresh_telemetry();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = flush_denormal(sanitize_f32(left));
        let dry_r = flush_denormal(sanitize_f32(right));

        self.vu_input.process_frame(dry_l, dry_r);

        let drive_gain = self.input_drive_smoother.next();
        let trim_gain = self.output_trim_smoother.next();
        let wet_mix = self.dry_wet_smoother.next();
        let bypass_mix = self.bypass_smoother.next();

        let cal_peak = db_to_linear(self.config.calibration.reference_dbfs()) * SQRT_2;
        let to_tape = drive_gain / cal_peak.max(1e-9);
        let from_tape = if self.config.auto_gain_comp {
            cal_peak * trim_gain / drive_gain.max(1e-4)
        } else {
            cal_peak * trim_gain
        };

        let mut wet = [dry_l * to_tape, dry_r * to_tape];
        for (ch, sample) in wet.iter_mut().enumerate() {
            let pre = self.emphasis[ch].pre.process(*sample);
            let hyst = &mut self.hysteresis[ch];
            let sat = self.oversampler[ch].process_sample(pre, |s| hyst.process_sample(s));
            let de = self.emphasis[ch].de.process(sat);
            let headed = self.head_model[ch].process_sample(de);
            *sample = headed * from_tape;
        }

        let (mod_l, mod_r) = self.wow_flutter.process_frame(wet[0], wet[1]);
        let (noise_l, noise_r) = self.noise_floor.next_frame();

        let tape_l = mod_l + noise_l;
        let tape_r = mod_r + noise_r;

        let mixed_l = dry_l + wet_mix * (tape_l - dry_l);
        let mixed_r = dry_r + wet_mix * (tape_r - dry_r);

        let out_l = flush_denormal(mixed_l + bypass_mix * (dry_l - mixed_l));
        let out_r = flush_denormal(mixed_r + bypass_mix * (dry_r - mixed_r));

        self.vu_output.process_frame(out_l, out_r);
        self.refresh_telemetry();

        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<TapeMeterTelemetry, AnalogTapeDspError> {
        if left.len() != right.len() {
            return Err(AnalogTapeDspError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(self.telemetry)
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<TapeMeterTelemetry, AnalogTapeDspError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(AnalogTapeDspError::OddInterleavedLength {
                len: interleaved.len(),
            });
        }
        for pair in interleaved.as_chunks_mut::<2>().0 {
            let (ol, or) = self.process_frame(pair[0], pair[1]);
            pair[0] = ol;
            pair[1] = or;
        }
        Ok(self.telemetry)
    }

    pub fn render_offline_stereo(
        sample_rate_hz: f64,
        config: AnalogTapeConfig,
        seed: RenderSeed,
        input_left: &[f32],
        input_right: &[f32],
    ) -> Result<(Vec<f32>, Vec<f32>, TapeMeterTelemetry), AnalogTapeDspError> {
        if input_left.len() != input_right.len() {
            return Err(AnalogTapeDspError::BufferLengthMismatch {
                left_len: input_left.len(),
                right_len: input_right.len(),
            });
        }
        let mut engine = Self::new(sample_rate_hz, config, seed)?;
        let mut out_left = input_left.to_vec();
        let mut out_right = input_right.to_vec();
        let telemetry = engine.process_block(&mut out_left, &mut out_right)?;
        Ok((out_left, out_right, telemetry))
    }

    fn refresh_telemetry(&mut self) {
        let reel_omega = if self.config.bypass {
            0.0
        } else {
            self.config.speed.reel_angular_velocity_rad_s()
        };
        self.telemetry = TapeMeterTelemetry {
            input_vu_l: self.vu_input.left.vu_db(),
            input_vu_r: self.vu_input.right.vu_db(),
            output_vu_l: self.vu_output.left.vu_db(),
            output_vu_r: self.vu_output.right.vu_db(),
            peak_dbfs_l: self.vu_output.left.peak_dbfs(),
            peak_dbfs_r: self.vu_output.right.peak_dbfs(),
            overload_l: self.vu_output.left.is_overloaded(),
            overload_r: self.vu_output.right.is_overloaded(),
            reel_angular_velocity_rad_s: reel_omega,
        };
    }
}
