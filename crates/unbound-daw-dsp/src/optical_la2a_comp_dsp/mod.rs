use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoMode {
    Compress,
    Limit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidGainDb,
    InvalidR37Emphasis,
    InvalidMix,
    InvalidOutputDrive,
    InvalidBlockLength,
    NonFiniteSample,
}

impl OptoError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidPeakReduction => "峰值衰减量必须为有限值且位于 0 至 100 之间",
            Self::InvalidGainDb => "输出补偿增益必须为有限值且位于 -12 dB 至 +40 dB 之间",
            Self::InvalidR37Emphasis => "R37 侧链高频预加重系数必须位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿比混合系数必须位于 0.0 至 1.0 之间",
            Self::InvalidOutputDrive => "输出级饱和驱动系数必须位于 0.0 至 1.0 之间",
            Self::InvalidBlockLength => "立体声处理缓冲区左右声道长度必须一致",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for OptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoConfig {
    pub sample_rate_hz: f32,
    pub mode: OptoMode,
    pub peak_reduction: f32,
    pub gain_db: f32,
    pub r37_emphasis: f32,
    pub mix: f32,
    pub output_drive: f32,
    pub stereo_link: bool,
    pub bypass: bool,
}

impl Default for OptoConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: OptoMode::Compress,
            peak_reduction: 35.0,
            gain_db: 0.0,
            r37_emphasis: 0.35,
            mix: 1.0,
            output_drive: 0.12,
            stereo_link: true,
            bypass: false,
        }
    }
}

impl OptoConfig {
    pub fn validate(&self) -> Result<(), OptoError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(OptoError::InvalidSampleRate);
        }
        if !self.peak_reduction.is_finite()
            || self.peak_reduction < 0.0
            || self.peak_reduction > 100.0
        {
            return Err(OptoError::InvalidPeakReduction);
        }
        if !self.gain_db.is_finite() || self.gain_db < -12.0 || self.gain_db > 40.0 {
            return Err(OptoError::InvalidGainDb);
        }
        if !self.r37_emphasis.is_finite() || self.r37_emphasis < 0.0 || self.r37_emphasis > 1.0 {
            return Err(OptoError::InvalidR37Emphasis);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OptoError::InvalidMix);
        }
        if !self.output_drive.is_finite() || self.output_drive < 0.0 || self.output_drive > 1.0 {
            return Err(OptoError::InvalidOutputDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoMeter {
    pub input_db: f32,
    pub gr_db: f32,
    pub output_db: f32,
    pub fast_stage: f32,
    pub slow_stage: f32,
    pub memory_charge: f32,
    pub photocell_resistance_norm: f32,
}

impl Default for OptoMeter {
    fn default() -> Self {
        Self {
            input_db: -240.0,
            gr_db: 0.0,
            output_db: -240.0,
            fast_stage: 0.0,
            slow_stage: 0.0,
            memory_charge: 0.0,
            photocell_resistance_norm: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct SidechainEmphasis {
    hp_prev_in: f32,
    hp_prev_out: f32,
    coeff: f32,
}

impl SidechainEmphasis {
    fn new(sample_rate_hz: f32) -> Self {
        let cutoff = 120.0_f32;
        let rc = 1.0 / (core::f32::consts::TAU * cutoff);
        let dt = 1.0 / sample_rate_hz;
        let coeff = rc / (rc + dt);
        Self {
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            coeff,
        }
    }

    fn reset(&mut self) {
        self.hp_prev_in = 0.0;
        self.hp_prev_out = 0.0;
    }

    fn process(&mut self, input: f32, amount: f32) -> f32 {
        let hp = self.coeff * (self.hp_prev_out + input - self.hp_prev_in);
        self.hp_prev_in = input;
        self.hp_prev_out = hp;
        input * (1.0 - amount) + (hp * 1.45) * amount
    }
}

#[derive(Clone, Copy, Debug)]
struct T4PhotocellState {
    fast_stage: f32,
    slow_stage: f32,
    memory_charge: f32,
    resistance_norm: f32,
    attack_fast_coeff: f32,
    release_fast_coeff: f32,
    attack_slow_coeff: f32,
    release_slow_base_coeff: f32,
    release_slow_tail_coeff: f32,
    memory_charge_coeff: f32,
    memory_decay_coeff: f32,
}

impl T4PhotocellState {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            fast_stage: 0.0,
            slow_stage: 0.0,
            memory_charge: 0.0,
            resistance_norm: 1.0,
            attack_fast_coeff: time_coeff(sample_rate_hz, 0.0085),
            release_fast_coeff: time_coeff(sample_rate_hz, 0.060),
            attack_slow_coeff: time_coeff(sample_rate_hz, 0.042),
            release_slow_base_coeff: time_coeff(sample_rate_hz, 0.48),
            release_slow_tail_coeff: time_coeff(sample_rate_hz, 4.20),
            memory_charge_coeff: time_coeff(sample_rate_hz, 0.32),
            memory_decay_coeff: time_coeff(sample_rate_hz, 2.80),
        }
    }

    fn reset(&mut self) {
        self.fast_stage = 0.0;
        self.slow_stage = 0.0;
        self.memory_charge = 0.0;
        self.resistance_norm = 1.0;
    }

    fn step(&mut self, detector_lin: f32, peak_reduction: f32, mode: OptoMode) -> f32 {
        let drive_norm = peak_reduction * 0.01;
        let threshold_lin = 0.56 - 0.48 * drive_norm;
        let ratio_weight = match mode {
            OptoMode::Compress => 0.68,
            OptoMode::Limit => 0.94,
        };
        let excess = (detector_lin - threshold_lin).max(0.0);
        let knee_softness = match mode {
            OptoMode::Compress => 0.24,
            OptoMode::Limit => 0.09,
        };
        let el_brightness = if excess <= 0.0 {
            0.0
        } else {
            let scaled = excess / (excess + knee_softness);
            (scaled * (0.45 + 1.35 * drive_norm) * (0.7 + 0.6 * ratio_weight)).clamp(0.0, 1.0)
        };

        if el_brightness > self.fast_stage {
            let boost = 1.0 - 0.35 * el_brightness;
            let coeff = self.attack_fast_coeff.powf_approx(boost);
            self.fast_stage = el_brightness + coeff * (self.fast_stage - el_brightness);
        } else {
            self.fast_stage =
                el_brightness + self.release_fast_coeff * (self.fast_stage - el_brightness);
        }

        if el_brightness > self.memory_charge {
            self.memory_charge =
                el_brightness + self.memory_charge_coeff * (self.memory_charge - el_brightness);
        } else {
            self.memory_charge =
                el_brightness + self.memory_decay_coeff * (self.memory_charge - el_brightness);
        }

        if el_brightness > self.slow_stage {
            self.slow_stage =
                el_brightness + self.attack_slow_coeff * (self.slow_stage - el_brightness);
        } else {
            let mem = self.memory_charge.clamp(0.0, 1.0);
            let rel_coeff =
                self.release_slow_base_coeff * (1.0 - mem) + self.release_slow_tail_coeff * mem;
            self.slow_stage = el_brightness + rel_coeff * (self.slow_stage - el_brightness);
        }

        let slow_blend = 0.22 + 0.58 * self.memory_charge.clamp(0.0, 1.0);
        let cell_illum =
            (self.fast_stage * (1.0 - slow_blend) + self.slow_stage * slow_blend).clamp(0.0, 1.0);

        let max_gr_db = match mode {
            OptoMode::Compress => 22.0,
            OptoMode::Limit => 34.0,
        };
        let nonlinear_illum = cell_illum * (0.55 + 0.45 * cell_illum);
        let gr_db = nonlinear_illum * max_gr_db;
        self.resistance_norm = (1.0 / (1.0 + 9.0 * nonlinear_illum)).clamp(0.05, 1.0);
        gr_db
    }
}

trait PowfApprox {
    fn powf_approx(self, exp: f32) -> f32;
}

impl PowfApprox for f32 {
    fn powf_approx(self, exp: f32) -> f32 {
        if self <= 0.0 {
            0.0
        } else {
            core_exp(core_ln(self) * exp)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OpticalLa2aCompressor {
    config: OptoConfig,
    makeup_gain_lin: f32,
    emphasis_l: SidechainEmphasis,
    emphasis_r: SidechainEmphasis,
    cell_l: T4PhotocellState,
    cell_r: T4PhotocellState,
    meter: OptoMeter,
    meter_release_coeff: f32,
}

impl OpticalLa2aCompressor {
    pub fn new(config: OptoConfig) -> Result<Self, OptoError> {
        config.validate()?;
        Ok(Self {
            makeup_gain_lin: db_to_lin(config.gain_db),
            emphasis_l: SidechainEmphasis::new(config.sample_rate_hz),
            emphasis_r: SidechainEmphasis::new(config.sample_rate_hz),
            cell_l: T4PhotocellState::new(config.sample_rate_hz),
            cell_r: T4PhotocellState::new(config.sample_rate_hz),
            meter: OptoMeter::default(),
            meter_release_coeff: time_coeff(config.sample_rate_hz, 0.120),
            config,
        })
    }

    pub fn config(&self) -> OptoConfig {
        self.config
    }

    pub fn meter(&self) -> OptoMeter {
        self.meter
    }

    pub fn set_config(&mut self, config: OptoConfig) -> Result<(), OptoError> {
        config.validate()?;
        let sr_changed = (self.config.sample_rate_hz - config.sample_rate_hz).abs() > 0.01;
        self.config = config;
        self.makeup_gain_lin = db_to_lin(config.gain_db);
        if sr_changed {
            self.emphasis_l = SidechainEmphasis::new(config.sample_rate_hz);
            self.emphasis_r = SidechainEmphasis::new(config.sample_rate_hz);
            self.cell_l = T4PhotocellState::new(config.sample_rate_hz);
            self.cell_r = T4PhotocellState::new(config.sample_rate_hz);
            self.meter_release_coeff = time_coeff(config.sample_rate_hz, 0.120);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.emphasis_l.reset();
        self.emphasis_r.reset();
        self.cell_l.reset();
        self.cell_r.reset();
        self.meter = OptoMeter::default();
    }

    pub fn process_mono_sample(&mut self, input: f32) -> Result<f32, OptoError> {
        if !input.is_finite() {
            return Err(OptoError::NonFiniteSample);
        }
        if self.config.bypass {
            let in_db = lin_to_db(input.abs());
            self.meter.input_db = in_db;
            self.meter.gr_db = 0.0;
            self.meter.output_db = in_db;
            return Ok(input);
        }

        let sc = self.emphasis_l.process(input, self.config.r37_emphasis);
        let det = sc.abs();
        let gr_db = self
            .cell_l
            .step(det, self.config.peak_reduction, self.config.mode);
        let comp_gain = db_to_lin(-gr_db) * self.makeup_gain_lin;
        let wet = apply_tube_stage(input * comp_gain, self.config.output_drive);
        let out = input * (1.0 - self.config.mix) + wet * self.config.mix;
        self.update_meter(input.abs(), gr_db, out.abs());
        Ok(out)
    }

    pub fn process_stereo_sample(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), OptoError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(OptoError::NonFiniteSample);
        }
        if self.config.bypass {
            let peak_in = left.abs().max(right.abs());
            let in_db = lin_to_db(peak_in);
            self.meter.input_db = in_db;
            self.meter.gr_db = 0.0;
            self.meter.output_db = in_db;
            return Ok((left, right));
        }

        let sc_l = self.emphasis_l.process(left, self.config.r37_emphasis);
        let sc_r = self.emphasis_r.process(right, self.config.r37_emphasis);
        let (gr_l, gr_r) = if self.config.stereo_link {
            let linked = sc_l.abs().max(sc_r.abs());
            let gr = self
                .cell_l
                .step(linked, self.config.peak_reduction, self.config.mode);
            self.cell_r.fast_stage = self.cell_l.fast_stage;
            self.cell_r.slow_stage = self.cell_l.slow_stage;
            self.cell_r.memory_charge = self.cell_l.memory_charge;
            self.cell_r.resistance_norm = self.cell_l.resistance_norm;
            (gr, gr)
        } else {
            let gr_left =
                self.cell_l
                    .step(sc_l.abs(), self.config.peak_reduction, self.config.mode);
            let gr_right =
                self.cell_r
                    .step(sc_r.abs(), self.config.peak_reduction, self.config.mode);
            (gr_left, gr_right)
        };

        let gain_l = db_to_lin(-gr_l) * self.makeup_gain_lin;
        let gain_r = db_to_lin(-gr_r) * self.makeup_gain_lin;
        let wet_l = apply_tube_stage(left * gain_l, self.config.output_drive);
        let wet_r = apply_tube_stage(right * gain_r, self.config.output_drive);
        let out_l = left * (1.0 - self.config.mix) + wet_l * self.config.mix;
        let out_r = right * (1.0 - self.config.mix) + wet_r * self.config.mix;
        self.update_meter(
            left.abs().max(right.abs()),
            gr_l.max(gr_r),
            out_l.abs().max(out_r.abs()),
        );
        Ok((out_l, out_r))
    }

    pub fn process_mono_block(&mut self, samples: &mut [f32]) -> Result<(), OptoError> {
        for s in samples.iter_mut() {
            *s = self.process_mono_sample(*s)?;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoError> {
        if left.len() != right.len() {
            return Err(OptoError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn update_meter(&mut self, input_abs: f32, gr_db: f32, output_abs: f32) {
        let in_db = lin_to_db(input_abs);
        let out_db = lin_to_db(output_abs);
        self.meter.input_db = in_db.max(self.meter.input_db - 0.05).clamp(-240.0, 24.0);
        self.meter.output_db = out_db.max(self.meter.output_db - 0.05).clamp(-240.0, 24.0);
        if gr_db >= self.meter.gr_db {
            self.meter.gr_db = gr_db;
        } else {
            self.meter.gr_db = gr_db + self.meter_release_coeff * (self.meter.gr_db - gr_db);
        }
        self.meter.fast_stage = self.cell_l.fast_stage.max(self.cell_r.fast_stage);
        self.meter.slow_stage = self.cell_l.slow_stage.max(self.cell_r.slow_stage);
        self.meter.memory_charge = self.cell_l.memory_charge.max(self.cell_r.memory_charge);
        self.meter.photocell_resistance_norm =
            self.cell_l.resistance_norm.min(self.cell_r.resistance_norm);
    }
}

fn time_coeff(sample_rate_hz: f32, time_seconds: f32) -> f32 {
    if time_seconds <= 0.0 {
        0.0
    } else {
        core_exp(-1.0 / (sample_rate_hz * time_seconds))
    }
}

fn apply_tube_stage(x: f32, drive: f32) -> f32 {
    if drive <= 0.0001 {
        return x;
    }
    let gain = 1.0 + drive * 1.35;
    let biased = x * gain + 0.06 * drive * x * x;
    let sat = core_tanh(biased);
    let norm = core_tanh(gain).max(0.001);
    (sat / norm) * (1.0 - 0.15 * drive) + x * (0.15 * drive)
}

pub fn db_to_lin(db: f32) -> f32 {
    core_exp(db * (core::f32::consts::LN_10 / 20.0))
}

pub fn lin_to_db(lin: f32) -> f32 {
    if lin <= 1.0e-12 {
        -240.0
    } else {
        core_ln(lin) * (20.0 / core::f32::consts::LN_10)
    }
}

fn core_exp(x: f32) -> f32 {
    let clamped = x.clamp(-87.0, 88.0);
    let ln2 = core::f32::consts::LN_2;
    let scaled = clamped / ln2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f32) * ln2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.166_666_67
                    + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_888_9)))));
    let exp_k = k + 127;
    if exp_k <= 0 {
        return 0.0;
    }
    if exp_k >= 255 {
        return f32::MAX;
    }
    let scale = f32::from_bits((exp_k as u32) << 23);
    p * scale
}

fn core_ln(x: f32) -> f32 {
    if x <= 0.0 {
        return -87.0;
    }
    let bits = x.to_bits();
    let mut e = ((bits >> 23) & 0xff) as i32 - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > core::f32::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let poly =
        u * (1.0 + u2 * (0.333_333_34 + u2 * (0.2 + u2 * (0.142_857_15 + u2 * 0.111_111_11))));
    2.0 * poly + (e as f32) * core::f32::consts::LN_2
}

fn core_tanh(x: f32) -> f32 {
    let clamped = x.clamp(-10.0, 10.0);
    let e2x = core_exp(2.0 * clamped);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
