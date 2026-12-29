use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::common::{
    FractionalDelayLine, InterpolationMode, MAX_BPM, MAX_SMOOTHING_TAU_MS, MIN_BPM,
    MIN_SMOOTHING_TAU_MS, NoteDivision, OnePoleHighPass, OnePoleLowPass, PhaseLfo, sanitize_sample,
    soft_limit, tape_soft_saturate, validate_freq_below_nyquist, validate_range,
    validate_sample_rate, validate_stereo_buffers,
};
use crate::fx_delay_mod::error::DelayModError;
use crate::smoother::{ParamSmoother, flush_denormal};

pub const MIN_DELAY_MS: f64 = 1.0;
pub const MAX_DELAY_MS: f64 = 2_000.0;
pub const MIN_DELAY_FEEDBACK: f64 = 0.0;
pub const MAX_DELAY_FEEDBACK: f64 = 0.98;
pub const MIN_WOW_RATE_HZ: f64 = 0.1;
pub const MAX_WOW_RATE_HZ: f64 = 3.0;
pub const MAX_WOW_DEPTH_MS: f64 = 8.0;
pub const MIN_FLUTTER_RATE_HZ: f64 = 3.0;
pub const MAX_FLUTTER_RATE_HZ: f64 = 18.0;
pub const MAX_FLUTTER_DEPTH_MS: f64 = 2.5;
pub const MIN_DELAY_LOW_CUT_HZ: f64 = 20.0;
pub const MAX_DELAY_LOW_CUT_HZ: f64 = 2_000.0;
pub const MIN_DELAY_HIGH_CUT_HZ: f64 = 400.0;
pub const MAX_DELAY_HIGH_CUT_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelaySyncMode {
    FreeMs,
    TempoSync(NoteDivision),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelayRoutingMode {
    Stereo,
    PingPong,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PingPongTapeDelayConfig {
    pub delay_time_ms: f64,
    pub sync_mode: DelaySyncMode,
    pub bpm: f64,
    pub routing_mode: DelayRoutingMode,
    pub interpolation: InterpolationMode,
    pub feedback: f64,
    pub tape_drive: f64,
    pub tape_bias: f64,
    pub wow_rate_hz: f64,
    pub wow_depth_ms: f64,
    pub flutter_rate_hz: f64,
    pub flutter_depth_ms: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub dry_wet: f64,
    pub smoothing_tau_ms: f64,
}

impl PingPongTapeDelayConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DelayModError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_range(
            "delay_time_ms",
            self.delay_time_ms,
            MIN_DELAY_MS,
            MAX_DELAY_MS,
        )?;
        validate_range("bpm", self.bpm, MIN_BPM, MAX_BPM)?;
        validate_range(
            "feedback",
            self.feedback,
            MIN_DELAY_FEEDBACK,
            MAX_DELAY_FEEDBACK,
        )?;
        validate_range("tape_drive", self.tape_drive, 0.0, 1.0)?;
        validate_range("tape_bias", self.tape_bias, -0.5, 0.5)?;
        validate_range(
            "wow_rate_hz",
            self.wow_rate_hz,
            MIN_WOW_RATE_HZ,
            MAX_WOW_RATE_HZ,
        )?;
        validate_range("wow_depth_ms", self.wow_depth_ms, 0.0, MAX_WOW_DEPTH_MS)?;
        validate_range(
            "flutter_rate_hz",
            self.flutter_rate_hz,
            MIN_FLUTTER_RATE_HZ,
            MAX_FLUTTER_RATE_HZ,
        )?;
        validate_range(
            "flutter_depth_ms",
            self.flutter_depth_ms,
            0.0,
            MAX_FLUTTER_DEPTH_MS,
        )?;
        validate_freq_below_nyquist(
            "low_cut_hz",
            self.low_cut_hz,
            MIN_DELAY_LOW_CUT_HZ,
            MAX_DELAY_LOW_CUT_HZ,
            sample_rate_hz,
        )?;
        validate_freq_below_nyquist(
            "high_cut_hz",
            self.high_cut_hz,
            MIN_DELAY_HIGH_CUT_HZ,
            MAX_DELAY_HIGH_CUT_HZ,
            sample_rate_hz,
        )?;
        if self.low_cut_hz >= self.high_cut_hz {
            return Err(DelayModError::InvalidFilterRange {
                low_cut_hz: self.low_cut_hz,
                high_cut_hz: self.high_cut_hz,
            });
        }
        validate_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        validate_range(
            "smoothing_tau_ms",
            self.smoothing_tau_ms,
            MIN_SMOOTHING_TAU_MS,
            MAX_SMOOTHING_TAU_MS,
        )?;
        Ok(())
    }

    pub fn effective_delay_ms(&self) -> f64 {
        let raw_ms = match self.sync_mode {
            DelaySyncMode::FreeMs => self.delay_time_ms,
            DelaySyncMode::TempoSync(division) => division.to_delay_ms(self.bpm),
        };
        raw_ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS)
    }
}

#[derive(Debug, Clone)]
pub struct PingPongTapeDelay {
    sample_rate_hz: f64,
    config: PingPongTapeDelayConfig,
    delay_l: FractionalDelayLine,
    delay_r: FractionalDelayLine,
    hp_l: OnePoleHighPass,
    hp_r: OnePoleHighPass,
    lp_l: OnePoleLowPass,
    lp_r: OnePoleLowPass,
    wow_lfo: PhaseLfo,
    flutter_lfo: PhaseLfo,
    delay_ms_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    tape_drive_smoother: ParamSmoother,
    tape_bias_smoother: ParamSmoother,
    wow_depth_smoother: ParamSmoother,
    flutter_depth_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    ping_pong_mix_smoother: ParamSmoother,
    fb_state_l: f64,
    fb_state_r: f64,
}

impl PingPongTapeDelay {
    pub fn new(
        config: PingPongTapeDelayConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, DelayModError> {
        config.validate(sample_rate_hz)?;
        let max_ms = MAX_DELAY_MS + MAX_WOW_DEPTH_MS + MAX_FLUTTER_DEPTH_MS + 4.0;
        let max_samples = ((max_ms * 0.001 * sample_rate_hz).ceil() as usize).max(16);
        let initial_delay_ms = config.effective_delay_ms();
        let initial_ping_pong = match config.routing_mode {
            DelayRoutingMode::Stereo => 0.0,
            DelayRoutingMode::PingPong => 1.0,
        };
        let tau = config.smoothing_tau_ms;

        Ok(Self {
            sample_rate_hz,
            config,
            delay_l: FractionalDelayLine::new(max_samples),
            delay_r: FractionalDelayLine::new(max_samples),
            hp_l: OnePoleHighPass::new(config.low_cut_hz, sample_rate_hz),
            hp_r: OnePoleHighPass::new(config.low_cut_hz, sample_rate_hz),
            lp_l: OnePoleLowPass::new(config.high_cut_hz, sample_rate_hz),
            lp_r: OnePoleLowPass::new(config.high_cut_hz, sample_rate_hz),
            wow_lfo: PhaseLfo::new(0.0),
            flutter_lfo: PhaseLfo::new(0.17),
            delay_ms_smoother: ParamSmoother::new(initial_delay_ms, tau, sample_rate_hz),
            feedback_smoother: ParamSmoother::new(config.feedback, tau, sample_rate_hz),
            tape_drive_smoother: ParamSmoother::new(config.tape_drive, tau, sample_rate_hz),
            tape_bias_smoother: ParamSmoother::new(config.tape_bias, tau, sample_rate_hz),
            wow_depth_smoother: ParamSmoother::new(config.wow_depth_ms, tau, sample_rate_hz),
            flutter_depth_smoother: ParamSmoother::new(
                config.flutter_depth_ms,
                tau,
                sample_rate_hz,
            ),
            dry_wet_smoother: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            ping_pong_mix_smoother: ParamSmoother::new(initial_ping_pong, tau, sample_rate_hz),
            fb_state_l: 0.0,
            fb_state_r: 0.0,
        })
    }

    pub const fn config(&self) -> PingPongTapeDelayConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.hp_l.reset();
        self.hp_r.reset();
        self.lp_l.reset();
        self.lp_r.reset();
        self.wow_lfo.reset();
        self.flutter_lfo.reset();
        self.delay_ms_smoother
            .reset(self.config.effective_delay_ms());
        self.feedback_smoother.reset(self.config.feedback);
        self.tape_drive_smoother.reset(self.config.tape_drive);
        self.tape_bias_smoother.reset(self.config.tape_bias);
        self.wow_depth_smoother.reset(self.config.wow_depth_ms);
        self.flutter_depth_smoother
            .reset(self.config.flutter_depth_ms);
        self.dry_wet_smoother.reset(self.config.dry_wet);
        let pp = match self.config.routing_mode {
            DelayRoutingMode::Stereo => 0.0,
            DelayRoutingMode::PingPong => 1.0,
        };
        self.ping_pong_mix_smoother.reset(pp);
        self.fb_state_l = 0.0;
        self.fb_state_r = 0.0;
    }

    pub fn set_delay_time_ms(&mut self, delay_time_ms: f64) -> Result<(), DelayModError> {
        validate_range("delay_time_ms", delay_time_ms, MIN_DELAY_MS, MAX_DELAY_MS)?;
        self.config.delay_time_ms = delay_time_ms;
        self.delay_ms_smoother
            .set_target(self.config.effective_delay_ms());
        Ok(())
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), DelayModError> {
        validate_range("bpm", bpm, MIN_BPM, MAX_BPM)?;
        self.config.bpm = bpm;
        self.delay_ms_smoother
            .set_target(self.config.effective_delay_ms());
        Ok(())
    }

    pub fn set_sync_mode(&mut self, sync_mode: DelaySyncMode) {
        self.config.sync_mode = sync_mode;
        self.delay_ms_smoother
            .set_target(self.config.effective_delay_ms());
    }

    pub fn set_routing_mode(&mut self, routing_mode: DelayRoutingMode) {
        self.config.routing_mode = routing_mode;
        let target = match routing_mode {
            DelayRoutingMode::Stereo => 0.0,
            DelayRoutingMode::PingPong => 1.0,
        };
        self.ping_pong_mix_smoother.set_target(target);
    }

    pub fn set_interpolation(&mut self, interpolation: InterpolationMode) {
        self.config.interpolation = interpolation;
    }

    pub fn set_feedback(&mut self, feedback: f64) -> Result<(), DelayModError> {
        validate_range("feedback", feedback, MIN_DELAY_FEEDBACK, MAX_DELAY_FEEDBACK)?;
        self.config.feedback = feedback;
        self.feedback_smoother.set_target(feedback);
        Ok(())
    }

    pub fn set_tape_drive(&mut self, tape_drive: f64) -> Result<(), DelayModError> {
        validate_range("tape_drive", tape_drive, 0.0, 1.0)?;
        self.config.tape_drive = tape_drive;
        self.tape_drive_smoother.set_target(tape_drive);
        Ok(())
    }

    pub fn set_tape_bias(&mut self, tape_bias: f64) -> Result<(), DelayModError> {
        validate_range("tape_bias", tape_bias, -0.5, 0.5)?;
        self.config.tape_bias = tape_bias;
        self.tape_bias_smoother.set_target(tape_bias);
        Ok(())
    }

    pub fn set_wow_depth_ms(&mut self, wow_depth_ms: f64) -> Result<(), DelayModError> {
        validate_range("wow_depth_ms", wow_depth_ms, 0.0, MAX_WOW_DEPTH_MS)?;
        self.config.wow_depth_ms = wow_depth_ms;
        self.wow_depth_smoother.set_target(wow_depth_ms);
        Ok(())
    }

    pub fn set_flutter_depth_ms(&mut self, flutter_depth_ms: f64) -> Result<(), DelayModError> {
        validate_range(
            "flutter_depth_ms",
            flutter_depth_ms,
            0.0,
            MAX_FLUTTER_DEPTH_MS,
        )?;
        self.config.flutter_depth_ms = flutter_depth_ms;
        self.flutter_depth_smoother.set_target(flutter_depth_ms);
        Ok(())
    }

    pub fn set_filter_cutoffs(
        &mut self,
        low_cut_hz: f64,
        high_cut_hz: f64,
    ) -> Result<(), DelayModError> {
        validate_freq_below_nyquist(
            "low_cut_hz",
            low_cut_hz,
            MIN_DELAY_LOW_CUT_HZ,
            MAX_DELAY_LOW_CUT_HZ,
            self.sample_rate_hz,
        )?;
        validate_freq_below_nyquist(
            "high_cut_hz",
            high_cut_hz,
            MIN_DELAY_HIGH_CUT_HZ,
            MAX_DELAY_HIGH_CUT_HZ,
            self.sample_rate_hz,
        )?;
        if low_cut_hz >= high_cut_hz {
            return Err(DelayModError::InvalidFilterRange {
                low_cut_hz,
                high_cut_hz,
            });
        }
        self.config.low_cut_hz = low_cut_hz;
        self.config.high_cut_hz = high_cut_hz;
        self.hp_l.set_cutoff(low_cut_hz, self.sample_rate_hz);
        self.hp_r.set_cutoff(low_cut_hz, self.sample_rate_hz);
        self.lp_l.set_cutoff(high_cut_hz, self.sample_rate_hz);
        self.lp_r.set_cutoff(high_cut_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), DelayModError> {
        validate_range("dry_wet", dry_wet, 0.0, 1.0)?;
        self.config.dry_wet = dry_wet;
        self.dry_wet_smoother.set_target(dry_wet);
        Ok(())
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);

        let base_delay_ms = self.delay_ms_smoother.next();
        let feedback = self.feedback_smoother.next();
        let tape_drive = self.tape_drive_smoother.next();
        let tape_bias = self.tape_bias_smoother.next();
        let wow_depth_ms = self.wow_depth_smoother.next();
        let flutter_depth_ms = self.flutter_depth_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();
        let pp_mix = self.ping_pong_mix_smoother.next();

        let wow_phase = self
            .wow_lfo
            .advance(self.config.wow_rate_hz, self.sample_rate_hz);
        let flutter_phase = self
            .flutter_lfo
            .advance(self.config.flutter_rate_hz, self.sample_rate_hz);

        let wow_l = PhaseLfo::sine_at(wow_phase) * wow_depth_ms;
        let wow_r = PhaseLfo::sine_at(wow_phase + 0.13) * wow_depth_ms;
        let flutter_l = PhaseLfo::sine_at(flutter_phase) * flutter_depth_ms;
        let flutter_r = PhaseLfo::sine_at(flutter_phase + 0.29) * flutter_depth_ms;

        let delay_samples_l =
            ((base_delay_ms + wow_l + flutter_l).max(0.2) * 0.001) * self.sample_rate_hz;
        let delay_samples_r =
            ((base_delay_ms + wow_r + flutter_r).max(0.2) * 0.001) * self.sample_rate_hz;

        let wet_l = self
            .delay_l
            .read(delay_samples_l, self.config.interpolation);
        let wet_r = self
            .delay_r
            .read(delay_samples_r, self.config.interpolation);

        let shaped_l = self.lp_l.process(self.hp_l.process(wet_l));
        let shaped_r = self.lp_r.process(self.hp_r.process(wet_r));

        let sat_l = tape_soft_saturate(shaped_l, tape_drive, tape_bias);
        let sat_r = tape_soft_saturate(shaped_r, tape_drive, tape_bias);

        let mono_sum = 0.5 * (dry_l + dry_r);
        let input_to_l = dry_l * (1.0 - pp_mix) + mono_sum * pp_mix;
        let input_to_r = dry_r * (1.0 - pp_mix);

        let fb_to_l = sat_l * (1.0 - pp_mix) + sat_r * pp_mix;
        let fb_to_r = sat_r * (1.0 - pp_mix) + sat_l * pp_mix;

        self.fb_state_l = flush_denormal(soft_limit(input_to_l + fb_to_l * feedback));
        self.fb_state_r = flush_denormal(soft_limit(input_to_r + fb_to_r * feedback));

        self.delay_l.write(self.fb_state_l);
        self.delay_r.write(self.fb_state_r);

        let dry_gain = 1.0 - dry_wet;
        let out_l = flush_denormal(dry_l * dry_gain + sat_l * dry_wet);
        let out_r = flush_denormal(dry_r * dry_gain + sat_r * dry_wet);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), DelayModError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), DelayModError> {
        validate_stereo_buffers(in_l, in_r, out_l, out_r)?;
        for i in 0..in_l.len() {
            let (l, r) = self.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
            out_l[i] = l as f32;
            out_r[i] = r as f32;
        }
        Ok(())
    }
}
