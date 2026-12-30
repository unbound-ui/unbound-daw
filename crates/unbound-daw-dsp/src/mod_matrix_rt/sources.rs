use std::f64::consts::TAU;

use unbound_daw_core::automation::LfoWaveform;

use crate::smoother::{ParamSmoother, flush_denormal};
use crate::{DeterministicRng, RenderSeed};

use super::error::{ModMatrixRtError, validate_finite, validate_range};
use super::types::{
    MAX_ENV_SENSITIVITY_DB, MAX_ENV_TIME_MS, MAX_LFO_RATE_HZ, MAX_SMOOTH_MS, MAX_STEP_MOD_STEPS,
    MAX_STEP_SWING, MIN_ENV_SENSITIVITY_DB, MIN_ENV_TIME_MS, MIN_LFO_RATE_HZ, MIN_SMOOTH_MS,
    ModCurveKind, ModPolarity, ModSourceConfig, MpeAxis, MpeInputFrame, SyncDivision,
    TRACK_MACRO_SLOT_COUNT, sanitize_bipolar, sanitize_unit,
};

#[derive(Debug, Clone, Copy)]
pub struct CompiledLfo {
    waveform: LfoWaveform,
    rate_hz: f64,
    sync_bpm: bool,
    sync_division: SyncDivision,
    phase_offset: f64,
    retrigger: bool,
    retrigger_origin_frame: u64,
    polarity: ModPolarity,
    seed: u64,
    use_smoother: bool,
    smoother: ParamSmoother,
    initialized: bool,
}

impl CompiledLfo {
    #[expect(clippy::too_many_arguments)]
    pub fn compile(
        waveform: LfoWaveform,
        rate_hz: f64,
        sync_bpm: bool,
        sync_division: SyncDivision,
        phase_offset: f64,
        retrigger: bool,
        smooth_ms: f64,
        polarity: ModPolarity,
        seed: u64,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let rate_hz = validate_range("rate_hz", rate_hz, MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)?;
        let phase_offset = validate_finite("phase_offset", phase_offset)?;
        let smooth_ms = validate_range("smooth_ms", smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        let use_smoother = smooth_ms > 0.0;
        let smoother = ParamSmoother::new(0.0, smooth_ms.max(0.1), sample_rate_hz);
        Ok(Self {
            waveform,
            rate_hz,
            sync_bpm,
            sync_division,
            phase_offset,
            retrigger,
            retrigger_origin_frame: 0,
            polarity,
            seed,
            use_smoother,
            smoother,
            initialized: false,
        })
    }

    pub fn reset(&mut self) {
        self.retrigger_origin_frame = 0;
        self.smoother.reset(0.0);
        self.initialized = false;
    }

    pub fn retrigger_at(&mut self, abs_frame: u64) {
        if self.retrigger {
            self.retrigger_origin_frame = abs_frame;
        }
    }

    #[inline]
    pub fn step_sample(&mut self, abs_frame: u64, sample_rate_hz: f64, bpm: f64) -> f64 {
        let rel_frame = abs_frame.saturating_sub(self.retrigger_origin_frame);
        let effective_rate = if self.sync_bpm {
            ((bpm / 60.0) / self.sync_division.beats()).clamp(MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)
        } else {
            self.rate_hz
        };
        let raw_cycles = (rel_frame as f64) * effective_rate / sample_rate_hz + self.phase_offset;
        let phase = raw_cycles.rem_euclid(1.0);
        let bipolar_val = match self.waveform {
            LfoWaveform::Sine => (TAU * phase).sin(),
            LfoWaveform::Triangle => {
                let shifted = (phase + 0.25).rem_euclid(1.0);
                1.0 - 4.0 * (shifted - 0.5).abs()
            }
            LfoWaveform::SawUp => 2.0 * phase - 1.0,
            LfoWaveform::SawDown => 1.0 - 2.0 * phase,
            LfoWaveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => {
                let cycle_idx = raw_cycles.floor() as i64;
                let mut rng = DeterministicRng::derive(
                    RenderSeed::new(self.seed),
                    cycle_idx as u64 ^ 0xA24B_AED4_963E_E407,
                );
                rng.next_f64_bipolar()
            }
        };
        let raw = match self.polarity {
            ModPolarity::Bipolar => sanitize_bipolar(bipolar_val),
            ModPolarity::Unipolar => sanitize_unit(0.5 * (bipolar_val + 1.0)),
        };
        let out = if self.use_smoother {
            if !self.initialized {
                self.smoother.reset(raw);
                self.initialized = true;
                raw
            } else {
                self.smoother.set_target(raw);
                self.smoother.next()
            }
        } else {
            raw
        };
        match self.polarity {
            ModPolarity::Bipolar => sanitize_bipolar(out),
            ModPolarity::Unipolar => sanitize_unit(out),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledEnvelopeFollower {
    attack_coef: f64,
    release_coef: f64,
    sensitivity_gain: f64,
    hp_coef: f64,
    lp_coef: f64,
    hp_prev_in: f64,
    hp_prev_out: f64,
    lp_state: f64,
    env_state: f64,
}

impl CompiledEnvelopeFollower {
    pub fn compile(
        attack_ms: f64,
        release_ms: f64,
        sensitivity_db: f64,
        low_cut_hz: f64,
        high_cut_hz: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let attack_ms = validate_range("attack_ms", attack_ms, MIN_ENV_TIME_MS, MAX_ENV_TIME_MS)?;
        let release_ms =
            validate_range("release_ms", release_ms, MIN_ENV_TIME_MS, MAX_ENV_TIME_MS)?;
        let sensitivity_db = validate_range(
            "sensitivity_db",
            sensitivity_db,
            MIN_ENV_SENSITIVITY_DB,
            MAX_ENV_SENSITIVITY_DB,
        )?;
        let nyquist = sample_rate_hz * 0.49;
        let low_cut_hz = validate_range("low_cut_hz", low_cut_hz, 5.0, nyquist)?;
        let high_cut_hz = validate_range("high_cut_hz", high_cut_hz, 20.0, nyquist)?;
        if low_cut_hz >= high_cut_hz {
            return Err(ModMatrixRtError::InvalidCutoffRange {
                low_cut_hz,
                high_cut_hz,
            });
        }
        let attack_samples = (attack_ms * 0.001 * sample_rate_hz).max(1.0);
        let release_samples = (release_ms * 0.001 * sample_rate_hz).max(1.0);
        let attack_coef = (1.0 - (-1.0 / attack_samples).exp()).clamp(1e-6, 1.0);
        let release_coef = (1.0 - (-1.0 / release_samples).exp()).clamp(1e-6, 1.0);
        let sensitivity_gain = 10.0_f64.powf(sensitivity_db / 20.0);

        let hp_rc = 1.0 / (TAU * low_cut_hz);
        let dt = 1.0 / sample_rate_hz;
        let hp_coef = (hp_rc / (hp_rc + dt)).clamp(0.0, 0.999_999);

        let lp_rc = 1.0 / (TAU * high_cut_hz);
        let lp_coef = (dt / (lp_rc + dt)).clamp(1e-6, 1.0);

        Ok(Self {
            attack_coef,
            release_coef,
            sensitivity_gain,
            hp_coef,
            lp_coef,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            lp_state: 0.0,
            env_state: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.hp_prev_in = 0.0;
        self.hp_prev_out = 0.0;
        self.lp_state = 0.0;
        self.env_state = 0.0;
    }

    #[inline]
    pub fn step_sample(&mut self, sidechain_sample: f64) -> f64 {
        let input = if sidechain_sample.is_finite() {
            sidechain_sample
        } else {
            0.0
        };
        let hp_out = flush_denormal(self.hp_coef * (self.hp_prev_out + input - self.hp_prev_in));
        self.hp_prev_in = input;
        self.hp_prev_out = hp_out;

        self.lp_state = flush_denormal(self.lp_state + self.lp_coef * (hp_out - self.lp_state));
        let rectified = (self.lp_state.abs() * self.sensitivity_gain).min(4.0);
        let coef = if rectified > self.env_state {
            self.attack_coef
        } else {
            self.release_coef
        };
        self.env_state = flush_denormal(self.env_state + coef * (rectified - self.env_state));
        sanitize_unit(self.env_state)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledStepModulator {
    step_count: u8,
    steps: [f64; MAX_STEP_MOD_STEPS],
    sync_division: SyncDivision,
    swing: f64,
    polarity: ModPolarity,
    use_smoother: bool,
    smoother: ParamSmoother,
    initialized: bool,
}

impl CompiledStepModulator {
    pub fn compile(
        step_count: u8,
        steps: [f64; MAX_STEP_MOD_STEPS],
        sync_division: SyncDivision,
        swing: f64,
        smooth_ms: f64,
        polarity: ModPolarity,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let count = usize::from(step_count);
        if count == 0 || count > MAX_STEP_MOD_STEPS {
            return Err(ModMatrixRtError::InvalidStepCount {
                count: step_count,
                max: MAX_STEP_MOD_STEPS,
            });
        }
        let swing = validate_range("swing", swing, 0.0, MAX_STEP_SWING)?;
        let smooth_ms = validate_range("smooth_ms", smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        let mut sanitized = [0.0; MAX_STEP_MOD_STEPS];
        for idx in 0..count {
            let v = validate_finite("step_value", steps[idx])?;
            sanitized[idx] = match polarity {
                ModPolarity::Unipolar => sanitize_unit(v),
                ModPolarity::Bipolar => sanitize_bipolar(v),
            };
        }
        let use_smoother = smooth_ms > 0.0;
        let smoother = ParamSmoother::new(sanitized[0], smooth_ms.max(0.1), sample_rate_hz);
        Ok(Self {
            step_count,
            steps: sanitized,
            sync_division,
            swing,
            polarity,
            use_smoother,
            smoother,
            initialized: false,
        })
    }

    pub fn reset(&mut self) {
        self.smoother.reset(self.steps[0]);
        self.initialized = false;
    }

    #[inline]
    pub fn step_index_at(&self, abs_frame: u64, sample_rate_hz: f64, bpm: f64) -> usize {
        let step_beats = self.sync_division.beats();
        let beats_per_sample = (bpm / 60.0) / sample_rate_hz;
        let total_steps_f = (abs_frame as f64) * beats_per_sample / step_beats;
        let pair_idx = (total_steps_f * 0.5).floor() as u64;
        let frac_in_pair = total_steps_f - (pair_idx as f64) * 2.0;
        let even_duration = 1.0 + self.swing;
        let step_in_pair = u64::from(frac_in_pair >= even_duration);
        let global_step = pair_idx.saturating_mul(2).saturating_add(step_in_pair);
        (global_step % u64::from(self.step_count)) as usize
    }

    #[inline]
    pub fn step_sample(&mut self, abs_frame: u64, sample_rate_hz: f64, bpm: f64) -> f64 {
        let idx = self.step_index_at(abs_frame, sample_rate_hz, bpm);
        let raw = self.steps[idx];
        let out = if self.use_smoother {
            if !self.initialized {
                self.smoother.reset(raw);
                self.initialized = true;
                raw
            } else {
                self.smoother.set_target(raw);
                self.smoother.next()
            }
        } else {
            raw
        };
        match self.polarity {
            ModPolarity::Unipolar => sanitize_unit(out),
            ModPolarity::Bipolar => sanitize_bipolar(out),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledMpeModulator {
    axis: MpeAxis,
    curve: ModCurveKind,
    use_smoother: bool,
    smoother: ParamSmoother,
    initialized: bool,
}

impl CompiledMpeModulator {
    pub fn compile(
        axis: MpeAxis,
        curve: ModCurveKind,
        smooth_ms: f64,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let smooth_ms = validate_range("smooth_ms", smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        let use_smoother = smooth_ms > 0.0;
        let smoother = ParamSmoother::new(0.0, smooth_ms.max(0.1), sample_rate_hz);
        Ok(Self {
            axis,
            curve,
            use_smoother,
            smoother,
            initialized: false,
        })
    }

    pub fn reset(&mut self) {
        self.smoother.reset(0.0);
        self.initialized = false;
    }

    #[inline]
    pub fn step_sample(&mut self, mpe: &MpeInputFrame) -> f64 {
        let polarity = if self.axis.is_bipolar() {
            ModPolarity::Bipolar
        } else {
            ModPolarity::Unipolar
        };
        let raw = self.curve.apply(mpe.axis_value(self.axis), polarity);
        let out = if self.use_smoother {
            if !self.initialized {
                self.smoother.reset(raw);
                self.initialized = true;
                raw
            } else {
                self.smoother.set_target(raw);
                self.smoother.next()
            }
        } else {
            raw
        };
        match polarity {
            ModPolarity::Bipolar => sanitize_bipolar(out),
            ModPolarity::Unipolar => sanitize_unit(out),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledRandomWalk {
    rate_hz: f64,
    sync_bpm: bool,
    sync_division: SyncDivision,
    seed: u64,
    polarity: ModPolarity,
    use_smoother: bool,
    smoother: ParamSmoother,
    last_step_idx: u64,
    current_anchor: f64,
    initialized: bool,
}

impl CompiledRandomWalk {
    pub fn compile(
        rate_hz: f64,
        sync_bpm: bool,
        sync_division: SyncDivision,
        slew_ms: f64,
        seed: u64,
        polarity: ModPolarity,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        let rate_hz = validate_range("rate_hz", rate_hz, MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)?;
        let slew_ms = validate_range("slew_ms", slew_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        let initial_anchor = Self::initial_value(seed, polarity);
        let use_smoother = slew_ms > 0.0;
        let smoother = ParamSmoother::new(initial_anchor, slew_ms.max(0.1), sample_rate_hz);
        Ok(Self {
            rate_hz,
            sync_bpm,
            sync_division,
            seed,
            polarity,
            use_smoother,
            smoother,
            last_step_idx: 0,
            current_anchor: initial_anchor,
            initialized: false,
        })
    }

    #[inline]
    fn initial_value(seed: u64, polarity: ModPolarity) -> f64 {
        let mut rng = DeterministicRng::derive(RenderSeed::new(seed), 0x517C_C1B7_2722_0A95);
        let v = rng.next_f64_bipolar() * 0.5;
        match polarity {
            ModPolarity::Bipolar => sanitize_bipolar(v),
            ModPolarity::Unipolar => sanitize_unit(0.5 * (v + 1.0)),
        }
    }

    pub fn reset(&mut self) {
        self.last_step_idx = 0;
        self.current_anchor = Self::initial_value(self.seed, self.polarity);
        self.smoother.reset(self.current_anchor);
        self.initialized = false;
    }

    #[inline]
    fn advance_anchor_step(&mut self, step_idx: u64) {
        let mut rng = DeterministicRng::derive(
            RenderSeed::new(self.seed),
            step_idx.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03,
        );
        let delta = rng.next_f64_bipolar() * 0.35;
        let next_raw = match self.polarity {
            ModPolarity::Bipolar => {
                let candidate = self.current_anchor + delta;
                if candidate > 1.0 {
                    2.0 - candidate
                } else if candidate < -1.0 {
                    -2.0 - candidate
                } else {
                    candidate
                }
            }
            ModPolarity::Unipolar => {
                let candidate = self.current_anchor + delta * 0.5;
                if candidate > 1.0 {
                    2.0 - candidate
                } else if candidate < 0.0 {
                    -candidate
                } else {
                    candidate
                }
            }
        };
        self.current_anchor = match self.polarity {
            ModPolarity::Bipolar => sanitize_bipolar(next_raw),
            ModPolarity::Unipolar => sanitize_unit(next_raw),
        };
    }

    #[inline]
    pub fn step_sample(&mut self, abs_frame: u64, sample_rate_hz: f64, bpm: f64) -> f64 {
        let effective_rate = if self.sync_bpm {
            ((bpm / 60.0) / self.sync_division.beats()).clamp(MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)
        } else {
            self.rate_hz
        };
        let step_idx = ((abs_frame as f64) * effective_rate / sample_rate_hz).floor() as u64;
        if !self.initialized {
            self.last_step_idx = step_idx;
            self.smoother.reset(self.current_anchor);
            self.initialized = true;
        } else if step_idx > self.last_step_idx {
            let mut cursor = self.last_step_idx;
            while cursor < step_idx {
                cursor += 1;
                self.advance_anchor_step(cursor);
            }
            self.last_step_idx = step_idx;
        }
        let out = if self.use_smoother {
            self.smoother.set_target(self.current_anchor);
            self.smoother.next()
        } else {
            self.current_anchor
        };
        match self.polarity {
            ModPolarity::Bipolar => sanitize_bipolar(out),
            ModPolarity::Unipolar => sanitize_unit(out),
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[expect(clippy::large_enum_variant)]
pub enum CompiledModSourceRuntime {
    Inactive,
    Lfo(CompiledLfo),
    EnvelopeFollower(CompiledEnvelopeFollower),
    StepModulator(CompiledStepModulator),
    Mpe(CompiledMpeModulator),
    Macro { slot_index: u8 },
    RandomWalk(CompiledRandomWalk),
}

impl CompiledModSourceRuntime {
    pub fn compile(
        config: &ModSourceConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, ModMatrixRtError> {
        match *config {
            ModSourceConfig::Lfo {
                waveform,
                rate_hz,
                sync_bpm,
                sync_division,
                phase_offset,
                retrigger,
                smooth_ms,
                polarity,
                seed,
            } => Ok(Self::Lfo(CompiledLfo::compile(
                waveform,
                rate_hz,
                sync_bpm,
                sync_division,
                phase_offset,
                retrigger,
                smooth_ms,
                polarity,
                seed,
                sample_rate_hz,
            )?)),
            ModSourceConfig::EnvelopeFollower {
                attack_ms,
                release_ms,
                sensitivity_db,
                low_cut_hz,
                high_cut_hz,
            } => Ok(Self::EnvelopeFollower(CompiledEnvelopeFollower::compile(
                attack_ms,
                release_ms,
                sensitivity_db,
                low_cut_hz,
                high_cut_hz,
                sample_rate_hz,
            )?)),
            ModSourceConfig::StepModulator {
                step_count,
                steps,
                sync_division,
                swing,
                smooth_ms,
                polarity,
            } => Ok(Self::StepModulator(CompiledStepModulator::compile(
                step_count,
                steps,
                sync_division,
                swing,
                smooth_ms,
                polarity,
                sample_rate_hz,
            )?)),
            ModSourceConfig::Mpe {
                axis,
                curve,
                smooth_ms,
            } => Ok(Self::Mpe(CompiledMpeModulator::compile(
                axis,
                curve,
                smooth_ms,
                sample_rate_hz,
            )?)),
            ModSourceConfig::Macro { slot_index } => {
                if usize::from(slot_index) >= TRACK_MACRO_SLOT_COUNT {
                    return Err(ModMatrixRtError::InvalidMacroSlot {
                        slot_index,
                        max: TRACK_MACRO_SLOT_COUNT,
                    });
                }
                Ok(Self::Macro { slot_index })
            }
            ModSourceConfig::RandomWalk {
                rate_hz,
                sync_bpm,
                sync_division,
                slew_ms,
                seed,
                polarity,
            } => Ok(Self::RandomWalk(CompiledRandomWalk::compile(
                rate_hz,
                sync_bpm,
                sync_division,
                slew_ms,
                seed,
                polarity,
                sample_rate_hz,
            )?)),
        }
    }

    pub fn reset(&mut self) {
        match self {
            Self::Inactive | Self::Macro { .. } => {}
            Self::Lfo(lfo) => lfo.reset(),
            Self::EnvelopeFollower(env) => env.reset(),
            Self::StepModulator(step) => step.reset(),
            Self::Mpe(mpe) => mpe.reset(),
            Self::RandomWalk(rw) => rw.reset(),
        }
    }

    pub fn retrigger_at(&mut self, abs_frame: u64) {
        if let Self::Lfo(lfo) = self {
            lfo.retrigger_at(abs_frame);
        }
    }

    #[inline]
    pub fn step_sample(
        &mut self,
        abs_frame: u64,
        sample_rate_hz: f64,
        bpm: f64,
        sidechain_sample: f64,
        mpe: &MpeInputFrame,
        macro_values: &[f64; TRACK_MACRO_SLOT_COUNT],
    ) -> f64 {
        match self {
            Self::Inactive => 0.0,
            Self::Lfo(lfo) => lfo.step_sample(abs_frame, sample_rate_hz, bpm),
            Self::EnvelopeFollower(env) => env.step_sample(sidechain_sample),
            Self::StepModulator(step) => step.step_sample(abs_frame, sample_rate_hz, bpm),
            Self::Mpe(mpe_mod) => mpe_mod.step_sample(mpe),
            Self::Macro { slot_index } => sanitize_unit(macro_values[usize::from(*slot_index)]),
            Self::RandomWalk(rw) => rw.step_sample(abs_frame, sample_rate_hz, bpm),
        }
    }
}
