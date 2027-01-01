#![no_std]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const MIN_PEAK_REDUCTION: f32 = 0.0;
const MAX_PEAK_REDUCTION: f32 = 100.0;
const DEFAULT_PEAK_REDUCTION: f32 = 40.0;
const MIN_MAKEUP_GAIN_DB: f32 = -24.0;
const MAX_MAKEUP_GAIN_DB: f32 = 40.0;
const MIN_HF_EMPHASIS: f32 = 0.0;
const MAX_HF_EMPHASIS: f32 = 100.0;
const DEFAULT_HF_EMPHASIS: f32 = 35.0;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const MIN_LINEAR_LEVEL: f32 = 1.0e-12;
const LN_2: f32 = core::f32::consts::LN_2;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const LN_10: f32 = core::f32::consts::LN_10;
const DB_TO_LN_FACTOR: f32 = LN_10 / 20.0;
const LN_TO_DB_FACTOR: f32 = 20.0 / LN_10;
const ATTACK_BASE_MS: f32 = 10.0;
const FAST_RELEASE_MS: f32 = 60.0;
const SLOW_RELEASE_MIN_MS: f32 = 500.0;
const SLOW_RELEASE_MAX_MS: f32 = 4_500.0;
const MEMORY_CHARGE_MS: f32 = 320.0;
const MEMORY_DECAY_MS: f32 = 3_800.0;
const EMPHASIS_CUTOFF_HZ: f32 = 1_800.0;
const DC_BLOCK_CUTOFF_HZ: f32 = 10.0;
const MAX_GR_DB: f32 = 48.0;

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
    InvalidMix,
    InvalidEmphasis,
    InvalidStereoLink,
    InvalidTubeWarmth,
    InvalidBlockLength,
    NonFiniteState,
}

impl OptoError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidPeakReduction => "峰值削减量无效，必须在 0 至 100 之间且为有限值",
            Self::InvalidGainDb => "补偿增益无效，必须在 -24 至 40 dB 之间且为有限值",
            Self::InvalidMix => "干湿比无效，必须在 0 至 1 之间且为有限值",
            Self::InvalidEmphasis => "高频强调参数无效，必须在 0 至 100 之间且为有限值",
            Self::InvalidStereoLink => "立体声联动参数无效，必须在 0 至 1 之间且为有限值",
            Self::InvalidTubeWarmth => "电子管润色参数无效，必须在 0 至 1 之间且为有限值",
            Self::InvalidBlockLength => "立体声左右声道缓冲区长度不一致",
            Self::NonFiniteState => "光电管内部状态出现非有限值",
        }
    }
}

impl fmt::Display for OptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoParams {
    pub sample_rate_hz: f32,
    pub peak_reduction: f32,
    pub makeup_gain_db: f32,
    pub mix: f32,
    pub hf_emphasis: f32,
    pub stereo_link: f32,
    pub mode: OptoMode,
    pub bypass: bool,
    pub tube_warmth: f32,
}

impl Default for OptoParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            peak_reduction: DEFAULT_PEAK_REDUCTION,
            makeup_gain_db: 0.0,
            mix: 1.0,
            hf_emphasis: DEFAULT_HF_EMPHASIS,
            stereo_link: 1.0,
            mode: OptoMode::Compress,
            bypass: false,
            tube_warmth: 0.25,
        }
    }
}

impl OptoParams {
    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Result<Self, OptoError> {
        let params = Self {
            sample_rate_hz,
            ..Self::default()
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), OptoError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(OptoError::InvalidSampleRate);
        }
        if !self.peak_reduction.is_finite()
            || self.peak_reduction < MIN_PEAK_REDUCTION
            || self.peak_reduction > MAX_PEAK_REDUCTION
        {
            return Err(OptoError::InvalidPeakReduction);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_GAIN_DB
            || self.makeup_gain_db > MAX_MAKEUP_GAIN_DB
        {
            return Err(OptoError::InvalidGainDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OptoError::InvalidMix);
        }
        if !self.hf_emphasis.is_finite()
            || self.hf_emphasis < MIN_HF_EMPHASIS
            || self.hf_emphasis > MAX_HF_EMPHASIS
        {
            return Err(OptoError::InvalidEmphasis);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(OptoError::InvalidStereoLink);
        }
        if !self.tube_warmth.is_finite() || self.tube_warmth < 0.0 || self.tube_warmth > 1.0 {
            return Err(OptoError::InvalidTubeWarmth);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoTelemetry {
    pub gain_reduction_db: f32,
    pub fast_cell_charge: f32,
    pub slow_cell_charge: f32,
    pub sidechain_level_db: f32,
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub memory_ratio: f32,
    pub is_engaged: bool,
}

impl Default for OptoTelemetry {
    fn default() -> Self {
        Self {
            gain_reduction_db: 0.0,
            fast_cell_charge: 0.0,
            slow_cell_charge: 0.0,
            sidechain_level_db: -120.0,
            input_peak_db: -120.0,
            output_peak_db: -120.0,
            memory_ratio: 0.0,
            is_engaged: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OptoCellState {
    fast_env: f32,
    slow_env: f32,
    memory_charge: f32,
    emphasis_lp: f32,
    current_gr_db: f32,
    current_gain_lin: f32,
    last_drive: f32,
}

impl OptoCellState {
    fn new() -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            memory_charge: 0.0,
            emphasis_lp: 0.0,
            current_gr_db: 0.0,
            current_gain_lin: 1.0,
            last_drive: 0.0,
        }
    }

    fn is_finite(&self) -> bool {
        self.fast_env.is_finite()
            && self.slow_env.is_finite()
            && self.memory_charge.is_finite()
            && self.emphasis_lp.is_finite()
            && self.current_gr_db.is_finite()
            && self.current_gain_lin.is_finite()
            && self.last_drive.is_finite()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoLevelerDsp {
    params: OptoParams,
    left_cell: OptoCellState,
    right_cell: OptoCellState,
    dc_x1_l: f32,
    dc_y1_l: f32,
    dc_x1_r: f32,
    dc_y1_r: f32,
    attack_coeff: f32,
    fast_release_coeff: f32,
    memory_charge_coeff: f32,
    memory_decay_coeff: f32,
    emphasis_coeff: f32,
    dc_coeff: f32,
    makeup_lin: f32,
    last_telemetry: OptoTelemetry,
    sample_counter: u64,
}

impl OptoLevelerDsp {
    pub fn new(params: OptoParams) -> Result<Self, OptoError> {
        params.validate()?;
        let mut dsp = Self {
            params,
            left_cell: OptoCellState::new(),
            right_cell: OptoCellState::new(),
            dc_x1_l: 0.0,
            dc_y1_l: 0.0,
            dc_x1_r: 0.0,
            dc_y1_r: 0.0,
            attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            memory_charge_coeff: 0.0,
            memory_decay_coeff: 0.0,
            emphasis_coeff: 0.0,
            dc_coeff: 0.995,
            makeup_lin: 1.0,
            last_telemetry: OptoTelemetry::default(),
            sample_counter: 0,
        };
        dsp.recompute_coeffs();
        Ok(dsp)
    }

    pub fn params(&self) -> OptoParams {
        self.params
    }

    pub fn set_params(&mut self, params: OptoParams) -> Result<(), OptoError> {
        params.validate()?;
        self.params = params;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_cell = OptoCellState::new();
        self.right_cell = OptoCellState::new();
        self.dc_x1_l = 0.0;
        self.dc_y1_l = 0.0;
        self.dc_x1_r = 0.0;
        self.dc_y1_r = 0.0;
        self.last_telemetry = OptoTelemetry::default();
        self.sample_counter = 0;
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn telemetry(&self) -> OptoTelemetry {
        self.last_telemetry
    }

    pub fn sample_counter(&self) -> u64 {
        self.sample_counter
    }

    pub fn validate_state(&self) -> Result<(), OptoError> {
        if self.left_cell.is_finite()
            && self.right_cell.is_finite()
            && self.dc_x1_l.is_finite()
            && self.dc_y1_l.is_finite()
            && self.dc_x1_r.is_finite()
            && self.dc_y1_r.is_finite()
            && self.makeup_lin.is_finite()
        {
            Ok(())
        } else {
            Err(OptoError::NonFiniteState)
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        self.sample_counter = self.sample_counter.wrapping_add(1);
        let in_peak_db = lin_to_db(abs_f32(dry));

        if self.params.bypass {
            self.left_cell.current_gr_db = 0.0;
            self.left_cell.current_gain_lin = 1.0;
            self.last_telemetry = OptoTelemetry {
                gain_reduction_db: 0.0,
                fast_cell_charge: self.left_cell.fast_env,
                slow_cell_charge: self.left_cell.slow_env,
                sidechain_level_db: in_peak_db,
                input_peak_db: in_peak_db,
                output_peak_db: in_peak_db,
                memory_ratio: self.left_cell.memory_charge,
                is_engaged: false,
            };
            return dry;
        }

        let sc_drive = self.compute_emphasized_level(dry, self.left_cell.emphasis_lp);
        self.left_cell.emphasis_lp = flush_denormal(
            self.left_cell.emphasis_lp + self.emphasis_coeff * (dry - self.left_cell.emphasis_lp),
        );
        let (gain_lin, gr_db, mem_ratio) = self.advance_cell_left(sc_drive);
        let wet = self.apply_output_stage_left(dry, gain_lin);
        let out = flush_denormal(dry + self.params.mix * (wet - dry));
        let out_peak_db = lin_to_db(abs_f32(out));

        self.last_telemetry = OptoTelemetry {
            gain_reduction_db: gr_db,
            fast_cell_charge: self.left_cell.fast_env,
            slow_cell_charge: self.left_cell.slow_env,
            sidechain_level_db: lin_to_db(sc_drive),
            input_peak_db: in_peak_db,
            output_peak_db: out_peak_db,
            memory_ratio: mem_ratio,
            is_engaged: gr_db > 0.05,
        };
        out
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        self.sample_counter = self.sample_counter.wrapping_add(1);
        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        let in_peak_db = lin_to_db(in_peak);

        if self.params.bypass {
            self.left_cell.current_gr_db = 0.0;
            self.right_cell.current_gr_db = 0.0;
            self.left_cell.current_gain_lin = 1.0;
            self.right_cell.current_gain_lin = 1.0;
            self.last_telemetry = OptoTelemetry {
                gain_reduction_db: 0.0,
                fast_cell_charge: max_f32(self.left_cell.fast_env, self.right_cell.fast_env),
                slow_cell_charge: max_f32(self.left_cell.slow_env, self.right_cell.slow_env),
                sidechain_level_db: in_peak_db,
                input_peak_db: in_peak_db,
                output_peak_db: in_peak_db,
                memory_ratio: max_f32(self.left_cell.memory_charge, self.right_cell.memory_charge),
                is_engaged: false,
            };
            return (dry_l, dry_r);
        }

        let sc_l = self.compute_emphasized_level(dry_l, self.left_cell.emphasis_lp);
        self.left_cell.emphasis_lp = flush_denormal(
            self.left_cell.emphasis_lp + self.emphasis_coeff * (dry_l - self.left_cell.emphasis_lp),
        );
        let sc_r = self.compute_emphasized_level(dry_r, self.right_cell.emphasis_lp);
        self.right_cell.emphasis_lp = flush_denormal(
            self.right_cell.emphasis_lp
                + self.emphasis_coeff * (dry_r - self.right_cell.emphasis_lp),
        );

        let linked_sc = max_f32(sc_l, sc_r);
        let link = self.params.stereo_link;
        let eff_l = sc_l + link * (linked_sc - sc_l);
        let eff_r = sc_r + link * (linked_sc - sc_r);

        let (gain_l, gr_l, mem_l) = self.advance_cell_left(eff_l);
        let (gain_r, gr_r, mem_r) = self.advance_cell_right(eff_r);

        let wet_l = self.apply_output_stage_left(dry_l, gain_l);
        let wet_r = self.apply_output_stage_right(dry_r, gain_r);
        let out_l = flush_denormal(dry_l + self.params.mix * (wet_l - dry_l));
        let out_r = flush_denormal(dry_r + self.params.mix * (wet_r - dry_r));
        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        let gr_max = max_f32(gr_l, gr_r);

        self.last_telemetry = OptoTelemetry {
            gain_reduction_db: gr_max,
            fast_cell_charge: max_f32(self.left_cell.fast_env, self.right_cell.fast_env),
            slow_cell_charge: max_f32(self.left_cell.slow_env, self.right_cell.slow_env),
            sidechain_level_db: lin_to_db(linked_sc),
            input_peak_db: in_peak_db,
            output_peak_db: lin_to_db(out_peak),
            memory_ratio: max_f32(mem_l, mem_r),
            is_engaged: gr_max > 0.05,
        };
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) -> Result<OptoTelemetry, OptoError> {
        let mut peak_gr = 0.0_f32;
        let mut peak_in_db = -120.0_f32;
        let mut peak_out_db = -120.0_f32;
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
            if self.last_telemetry.gain_reduction_db > peak_gr {
                peak_gr = self.last_telemetry.gain_reduction_db;
            }
            if self.last_telemetry.input_peak_db > peak_in_db {
                peak_in_db = self.last_telemetry.input_peak_db;
            }
            if self.last_telemetry.output_peak_db > peak_out_db {
                peak_out_db = self.last_telemetry.output_peak_db;
            }
        }
        self.validate_state()?;
        let mut telemetry = self.last_telemetry;
        telemetry.gain_reduction_db = peak_gr;
        telemetry.input_peak_db = peak_in_db;
        telemetry.output_peak_db = peak_out_db;
        telemetry.is_engaged = peak_gr > 0.05;
        Ok(telemetry)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<OptoTelemetry, OptoError> {
        if left.len() != right.len() {
            return Err(OptoError::InvalidBlockLength);
        }
        let mut peak_gr = 0.0_f32;
        let mut peak_in_db = -120.0_f32;
        let mut peak_out_db = -120.0_f32;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
            if self.last_telemetry.gain_reduction_db > peak_gr {
                peak_gr = self.last_telemetry.gain_reduction_db;
            }
            if self.last_telemetry.input_peak_db > peak_in_db {
                peak_in_db = self.last_telemetry.input_peak_db;
            }
            if self.last_telemetry.output_peak_db > peak_out_db {
                peak_out_db = self.last_telemetry.output_peak_db;
            }
        }
        self.validate_state()?;
        let mut telemetry = self.last_telemetry;
        telemetry.gain_reduction_db = peak_gr;
        telemetry.input_peak_db = peak_in_db;
        telemetry.output_peak_db = peak_out_db;
        telemetry.is_engaged = peak_gr > 0.05;
        Ok(telemetry)
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.params.sample_rate_hz;
        self.attack_coeff = coeff_from_ms(ATTACK_BASE_MS, sr);
        self.fast_release_coeff = coeff_from_ms(FAST_RELEASE_MS, sr);
        self.memory_charge_coeff = coeff_from_ms(MEMORY_CHARGE_MS, sr);
        self.memory_decay_coeff = coeff_from_ms(MEMORY_DECAY_MS, sr);
        let emph_omega = core::f32::consts::TAU * EMPHASIS_CUTOFF_HZ / sr;
        self.emphasis_coeff = clamp_f32(1.0 - exp_f32(-emph_omega), 0.001, 0.999);
        let dc_omega = core::f32::consts::TAU * DC_BLOCK_CUTOFF_HZ / sr;
        self.dc_coeff = clamp_f32(exp_f32(-dc_omega), 0.90, 0.9999);
        self.makeup_lin = db_to_lin(self.params.makeup_gain_db);
    }

    fn compute_emphasized_level(&self, sample: f32, lp_state: f32) -> f32 {
        let hp = sample - lp_state;
        let emph_amt = (self.params.hf_emphasis / MAX_HF_EMPHASIS) * 1.35;
        abs_f32(sample + emph_amt * hp)
    }

    fn compute_target_drive(&self, sidechain_lin: f32) -> f32 {
        let pr_norm = self.params.peak_reduction / MAX_PEAK_REDUCTION;
        if pr_norm <= 0.0 {
            return 0.0;
        }
        let threshold_db = -3.0 - 30.0 * pr_norm;
        let level_db = lin_to_db(sidechain_lin);
        let knee_db = match self.params.mode {
            OptoMode::Compress => 8.0,
            OptoMode::Limit => 3.5,
        };
        let over_db = soft_knee_over(level_db, threshold_db, knee_db);
        if over_db <= 0.0 {
            return 0.0;
        }
        let slope = match self.params.mode {
            OptoMode::Compress => 0.72,
            OptoMode::Limit => 0.92,
        };
        let gr_db = clamp_f32(over_db * slope * (0.45 + 0.55 * pr_norm), 0.0, MAX_GR_DB);
        gr_db / MAX_GR_DB
    }

    fn advance_cell_state(
        cell: &mut OptoCellState,
        target_drive: f32,
        sample_rate_hz: f32,
        attack_coeff: f32,
        fast_release_coeff: f32,
        memory_charge_coeff: f32,
        memory_decay_coeff: f32,
    ) -> (f32, f32, f32) {
        let clamped_drive = clamp_f32(target_drive, 0.0, 1.0);
        cell.last_drive = clamped_drive;

        let fast_target = clamped_drive;
        if fast_target > cell.fast_env {
            let adaptive_attack = clamp_f32(attack_coeff * (1.0 + 1.5 * fast_target), 0.0001, 0.95);
            cell.fast_env += adaptive_attack * (fast_target - cell.fast_env);
        } else {
            cell.fast_env += fast_release_coeff * (fast_target - cell.fast_env);
        }
        cell.fast_env = flush_denormal(clamp_f32(cell.fast_env, 0.0, 1.0));

        if clamped_drive > cell.memory_charge {
            cell.memory_charge += memory_charge_coeff * (clamped_drive - cell.memory_charge);
        } else {
            cell.memory_charge += memory_decay_coeff * (clamped_drive - cell.memory_charge);
        }
        cell.memory_charge = flush_denormal(clamp_f32(cell.memory_charge, 0.0, 1.0));

        let slow_ms =
            SLOW_RELEASE_MIN_MS + (SLOW_RELEASE_MAX_MS - SLOW_RELEASE_MIN_MS) * cell.memory_charge;
        let slow_release_coeff = coeff_from_ms(slow_ms, sample_rate_hz);
        if clamped_drive > cell.slow_env {
            let slow_attack = clamp_f32(attack_coeff * 0.45, 0.00005, 0.5);
            cell.slow_env += slow_attack * (clamped_drive - cell.slow_env);
        } else {
            cell.slow_env += slow_release_coeff * (clamped_drive - cell.slow_env);
        }
        cell.slow_env = flush_denormal(clamp_f32(cell.slow_env, 0.0, 1.0));

        let memory_weight = clamp_f32(0.18 + 0.67 * cell.memory_charge, 0.0, 0.85);
        let blended = cell.fast_env + memory_weight * (cell.slow_env - cell.fast_env);
        let gr_db = clamp_f32(blended * MAX_GR_DB, 0.0, MAX_GR_DB);
        let gain_lin = db_to_lin(-gr_db);

        cell.current_gr_db = gr_db;
        cell.current_gain_lin = gain_lin;
        (gain_lin, gr_db, memory_weight)
    }

    fn advance_cell_left(&mut self, sidechain_lin: f32) -> (f32, f32, f32) {
        let drive = self.compute_target_drive(sidechain_lin);
        Self::advance_cell_state(
            &mut self.left_cell,
            drive,
            self.params.sample_rate_hz,
            self.attack_coeff,
            self.fast_release_coeff,
            self.memory_charge_coeff,
            self.memory_decay_coeff,
        )
    }

    fn advance_cell_right(&mut self, sidechain_lin: f32) -> (f32, f32, f32) {
        let drive = self.compute_target_drive(sidechain_lin);
        Self::advance_cell_state(
            &mut self.right_cell,
            drive,
            self.params.sample_rate_hz,
            self.attack_coeff,
            self.fast_release_coeff,
            self.memory_charge_coeff,
            self.memory_decay_coeff,
        )
    }

    fn apply_output_stage_left(&mut self, sample: f32, gain_lin: f32) -> f32 {
        let leveled = sample * gain_lin * self.makeup_lin;
        let warmed = apply_tube_warmth(leveled, self.params.tube_warmth);
        let y = flush_denormal(warmed - self.dc_x1_l + self.dc_coeff * self.dc_y1_l);
        self.dc_x1_l = warmed;
        self.dc_y1_l = y;
        sanitize_sample(y)
    }

    fn apply_output_stage_right(&mut self, sample: f32, gain_lin: f32) -> f32 {
        let leveled = sample * gain_lin * self.makeup_lin;
        let warmed = apply_tube_warmth(leveled, self.params.tube_warmth);
        let y = flush_denormal(warmed - self.dc_x1_r + self.dc_coeff * self.dc_y1_r);
        self.dc_x1_r = warmed;
        self.dc_y1_r = y;
        sanitize_sample(y)
    }
}

fn soft_knee_over(level_db: f32, threshold_db: f32, knee_db: f32) -> f32 {
    let diff = level_db - threshold_db;
    let half_knee = 0.5 * knee_db;
    if diff <= -half_knee {
        0.0
    } else if diff >= half_knee {
        diff
    } else {
        let x = diff + half_knee;
        (x * x) / (2.0 * knee_db)
    }
}

fn apply_tube_warmth(x: f32, warmth: f32) -> f32 {
    if warmth <= 0.0001 {
        return x;
    }
    let drive = 1.0 + warmth * 0.85;
    let asym = x + 0.06 * warmth * x * x;
    let sat = tanh_approx(asym * drive) / tanh_approx(drive);
    x + warmth * (sat - x)
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else {
        flush_denormal(clamp_f32(x, -8.0, 8.0))
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f32::MAX } else { 0.0 };
    }
    let clamped = clamp_f32(x, -87.0, 87.0);
    let scaled = clamped * INV_LN_2;
    let k = floor_f32(scaled + 0.5) as i32;
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + 0.5 * r2
        + (r2 * r) * (1.0 / 6.0)
        + (r2 * r2) * (1.0 / 24.0)
        + (r2 * r2 * r) * (1.0 / 120.0);
    let pow2k_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    poly * f32::from_bits(pow2k_bits)
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    if (i as f32) > x {
        (i - 1) as f32
    } else {
        i as f32
    }
}

fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -27.631_021;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let m = (mant - 1.0) / (mant + 1.0);
    let m2 = m * m;
    let series = m * (2.0 + m2 * (2.0 / 3.0 + m2 * (2.0 / 5.0 + m2 * (2.0 / 7.0))));
    (exp as f32) * LN_2 + series
}

fn db_to_lin(db: f32) -> f32 {
    exp_f32(clamp_f32(db, -140.0, 60.0) * DB_TO_LN_FACTOR)
}

fn lin_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= MIN_LINEAR_LEVEL {
        -120.0
    } else {
        clamp_f32(ln_f32(lin) * LN_TO_DB_FACTOR, -120.0, 60.0)
    }
}

fn tanh_approx(x: f32) -> f32 {
    let c = clamp_f32(x, -4.0, 4.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

fn coeff_from_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    let denom = max_f32(ms * sample_rate_hz, 1.0);
    clamp_f32(1.0 - exp_f32(-1_000.0 / denom), 0.000_01, 0.999_9)
}

#[cfg(test)]
mod tests;
