use std::f32::consts::{PI, TAU};

use crate::smoother::flush_denormal;

use super::plan_dto::{
    BANDLIMITED_MIP_LEVELS, BANDLIMITED_TABLE_SIZE, FM_OPERATOR_COUNT, FmAdditiveCompiledPlan,
    FmModulationMode, OperatorFreqMode, OperatorWaveform, OversampleFactor,
};

const SINE_TABLE_SIZE: usize = 2048;
const INV_TAU_F64: f64 = 1.0 / std::f64::consts::TAU;
const HB_LEN: usize = 15;

const HB_COEFFS: [f32; HB_LEN] = [
    -0.001_549_48,
    0.0,
    0.011_692_52,
    0.0,
    -0.055_327_36,
    0.0,
    0.295_184_3,
    0.5,
    0.295_184_3,
    0.0,
    -0.055_327_36,
    0.0,
    0.011_692_52,
    0.0,
    -0.001_549_48,
];

#[derive(Clone, Debug)]
pub struct BandlimitedTables {
    sine_table: [f32; SINE_TABLE_SIZE],
    saw_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
    square_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
    triangle_mips: [[f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS],
}

impl Default for BandlimitedTables {
    fn default() -> Self {
        Self::new()
    }
}

impl BandlimitedTables {
    pub fn new() -> Self {
        let mut sine_table = [0.0_f32; SINE_TABLE_SIZE];
        for (i, slot) in sine_table.iter_mut().enumerate() {
            let ph = (i as f32) / (SINE_TABLE_SIZE as f32);
            *slot = (TAU * ph).sin();
        }

        let mut saw_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];
        let mut square_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];
        let mut triangle_mips = [[0.0_f32; BANDLIMITED_TABLE_SIZE]; BANDLIMITED_MIP_LEVELS];

        let max_harmonics_per_mip: [usize; BANDLIMITED_MIP_LEVELS] =
            [256, 128, 64, 32, 16, 8, 4, 3, 2, 1];

        for mip in 0..BANDLIMITED_MIP_LEVELS {
            let max_h = max_harmonics_per_mip[mip];
            let sigma_denom = (max_h + 1) as f32;
            let mut max_saw = 0.0_f32;
            let mut max_sq = 0.0_f32;
            let mut max_tri = 0.0_f32;

            for i in 0..BANDLIMITED_TABLE_SIZE {
                let ph = (i as f32) / (BANDLIMITED_TABLE_SIZE as f32);
                let base_angle = TAU * ph;
                let mut saw = 0.0_f32;
                let mut sq = 0.0_f32;
                let mut tri = 0.0_f32;

                for h in 1..=max_h {
                    let hf = h as f32;
                    let x = PI * hf / sigma_denom;
                    let sigma = if x.abs() < 1e-6 { 1.0 } else { x.sin() / x };
                    let s = (base_angle * hf).sin();
                    let sign_saw = if (h & 1) == 1 { 1.0 } else { -1.0 };
                    saw += sign_saw * sigma * (2.0 / (PI * hf)) * s;
                    if (h & 1) == 1 {
                        sq += sigma * (4.0 / (PI * hf)) * s;
                        let tri_sign = if ((h - 1) / 2) & 1 == 0 { 1.0 } else { -1.0 };
                        tri += tri_sign * sigma * (8.0 / (PI * PI * hf * hf)) * s;
                    }
                }
                saw_mips[mip][i] = saw;
                square_mips[mip][i] = sq;
                triangle_mips[mip][i] = tri;
                max_saw = max_saw.max(saw.abs());
                max_sq = max_sq.max(sq.abs());
                max_tri = max_tri.max(tri.abs());
            }

            if max_saw > 1e-6 {
                let inv = 1.0 / max_saw;
                for v in &mut saw_mips[mip] {
                    *v *= inv;
                }
            }
            if max_sq > 1e-6 {
                let inv = 1.0 / max_sq;
                for v in &mut square_mips[mip] {
                    *v *= inv;
                }
            }
            if max_tri > 1e-6 {
                let inv = 1.0 / max_tri;
                for v in &mut triangle_mips[mip] {
                    *v *= inv;
                }
            }
        }

        Self {
            sine_table,
            saw_mips,
            square_mips,
            triangle_mips,
        }
    }

    #[inline]
    pub fn sample_sine(&self, phase: f64) -> f32 {
        let p = wrap_unit_f64(phase) * (SINE_TABLE_SIZE as f64);
        let idx0 = (p as usize) & (SINE_TABLE_SIZE - 1);
        let idx1 = (idx0 + 1) & (SINE_TABLE_SIZE - 1);
        let frac = (p - (idx0 as f64)) as f32;
        self.sine_table[idx0] + (self.sine_table[idx1] - self.sine_table[idx0]) * frac
    }

    #[inline]
    fn sample_mip(table: &[f32; BANDLIMITED_TABLE_SIZE], phase: f64) -> f32 {
        let p = wrap_unit_f64(phase) * (BANDLIMITED_TABLE_SIZE as f64);
        let idx0 = (p as usize) & (BANDLIMITED_TABLE_SIZE - 1);
        let idx1 = (idx0 + 1) & (BANDLIMITED_TABLE_SIZE - 1);
        let frac = (p - (idx0 as f64)) as f32;
        table[idx0] + (table[idx1] - table[idx0]) * frac
    }

    #[inline]
    pub fn sample_waveform(
        &self,
        waveform: OperatorWaveform,
        phase: f64,
        phase_inc_abs: f64,
    ) -> f32 {
        let p = wrap_unit_f64(phase);
        let mip = select_mip_level(phase_inc_abs);
        match waveform {
            OperatorWaveform::Sine => self.sample_sine(p),
            OperatorWaveform::BandlimitedSaw => {
                let mip_val = Self::sample_mip(&self.saw_mips[mip], p);
                if mip == 0 && phase_inc_abs > 1e-6 && phase_inc_abs < 0.25 {
                    let naive = (2.0 * p - 1.0) as f32;
                    let blep = poly_blep(p, phase_inc_abs);
                    0.5 * mip_val + 0.5 * (naive - blep)
                } else {
                    mip_val
                }
            }
            OperatorWaveform::BandlimitedSquare => {
                let mip_val = Self::sample_mip(&self.square_mips[mip], p);
                if mip == 0 && phase_inc_abs > 1e-6 && phase_inc_abs < 0.25 {
                    let naive = if p < 0.5 { 1.0_f32 } else { -1.0_f32 };
                    let blep = poly_blep(p, phase_inc_abs)
                        - poly_blep(wrap_unit_f64(p + 0.5), phase_inc_abs);
                    0.5 * mip_val + 0.5 * (naive + blep)
                } else {
                    mip_val
                }
            }
            OperatorWaveform::Triangle => Self::sample_mip(&self.triangle_mips[mip], p),
            OperatorWaveform::HalfSine => {
                let s = self.sample_sine(p);
                if s > 0.0 {
                    s * 2.0 - 0.636_619_75
                } else {
                    -0.636_619_75
                }
            }
            OperatorWaveform::AbsSine => self.sample_sine(p).abs() * 2.0 - 1.273_239_5,
            OperatorWaveform::EvenHarmonicSine => {
                0.65 * self.sample_sine(p) + 0.35 * self.sample_sine(p * 2.0)
            }
            OperatorWaveform::OddHarmonicPulse => {
                0.70 * self.sample_sine(p) + 0.30 * self.sample_sine(p * 3.0)
            }
        }
    }
}

#[inline]
fn select_mip_level(phase_inc_abs: f64) -> usize {
    if phase_inc_abs <= 0.0018 {
        0
    } else if phase_inc_abs <= 0.0036 {
        1
    } else if phase_inc_abs <= 0.0072 {
        2
    } else if phase_inc_abs <= 0.0145 {
        3
    } else if phase_inc_abs <= 0.029 {
        4
    } else if phase_inc_abs <= 0.058 {
        5
    } else if phase_inc_abs <= 0.115 {
        6
    } else if phase_inc_abs <= 0.155 {
        7
    } else if phase_inc_abs <= 0.22 {
        8
    } else {
        9
    }
}

#[inline]
fn poly_blep(t: f64, dt: f64) -> f32 {
    if t < dt {
        let x = t / dt;
        (x + x - x * x - 1.0) as f32
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        (x * x + x + x + 1.0) as f32
    } else {
        0.0
    }
}

#[inline]
pub fn wrap_unit_f64(x: f64) -> f64 {
    if x.is_finite() {
        let frac = x - x.floor();
        if frac >= 1.0 { 0.0 } else { frac }
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug)]
struct HalfbandStage {
    buf_l: [f32; HB_LEN],
    buf_r: [f32; HB_LEN],
    pos: usize,
}

impl Default for HalfbandStage {
    fn default() -> Self {
        Self {
            buf_l: [0.0; HB_LEN],
            buf_r: [0.0; HB_LEN],
            pos: 0,
        }
    }
}

impl HalfbandStage {
    fn reset(&mut self) {
        self.buf_l = [0.0; HB_LEN];
        self.buf_r = [0.0; HB_LEN];
        self.pos = 0;
    }

    #[inline]
    fn push(&mut self, l: f32, r: f32) {
        self.buf_l[self.pos] = l;
        self.buf_r[self.pos] = r;
        self.pos = (self.pos + 1) % HB_LEN;
    }

    #[inline]
    fn decimate_pair(&mut self, l0: f32, r0: f32, l1: f32, r1: f32) -> (f32, f32) {
        self.push(l0, r0);
        self.push(l1, r1);
        let mut acc_l = 0.0_f32;
        let mut acc_r = 0.0_f32;
        let mut idx = self.pos;
        for &c in &HB_COEFFS {
            if c != 0.0 {
                acc_l += c * self.buf_l[idx];
                acc_r += c * self.buf_r[idx];
            }
            idx += 1;
            if idx == HB_LEN {
                idx = 0;
            }
        }
        (
            flush_denormal(acc_l as f64) as f32,
            flush_denormal(acc_r as f64) as f32,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct OperatorState {
    phase: f64,
    prev_out_1: f32,
    prev_out_2: f32,
}

impl Default for OperatorState {
    fn default() -> Self {
        Self {
            phase: 0.0,
            prev_out_1: 0.0,
            prev_out_2: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OperatorNoteContext {
    pub f0_hz: f32,
    pub midi_note: u8,
    pub velocity: f32,
    pub sample_rate: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct OperatorModInputs {
    pub op_level_mul: [f32; FM_OPERATOR_COUNT],
    pub op_pitch_semitones: [f32; FM_OPERATOR_COUNT],
    pub matrix_mod_add: [[f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
    pub mod_wheel_scale: f32,
}

impl Default for OperatorModInputs {
    fn default() -> Self {
        Self {
            op_level_mul: [1.0; FM_OPERATOR_COUNT],
            op_pitch_semitones: [0.0; FM_OPERATOR_COUNT],
            matrix_mod_add: [[0.0; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
            mod_wheel_scale: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OperatorBankState {
    ops: [OperatorState; FM_OPERATOR_COUNT],
    hb_stage1: HalfbandStage,
    hb_stage2: HalfbandStage,
    last_op_levels: [f32; FM_OPERATOR_COUNT],
}

impl Default for OperatorBankState {
    fn default() -> Self {
        Self {
            ops: [OperatorState::default(); FM_OPERATOR_COUNT],
            hb_stage1: HalfbandStage::default(),
            hb_stage2: HalfbandStage::default(),
            last_op_levels: [0.0; FM_OPERATOR_COUNT],
        }
    }
}

impl OperatorBankState {
    pub fn reset(&mut self) {
        self.ops = [OperatorState::default(); FM_OPERATOR_COUNT];
        self.hb_stage1.reset();
        self.hb_stage2.reset();
        self.last_op_levels = [0.0; FM_OPERATOR_COUNT];
    }

    pub fn note_on(&mut self, plan: &FmAdditiveCompiledPlan) {
        for i in 0..FM_OPERATOR_COUNT {
            self.ops[i] = OperatorState {
                phase: plan.operators[i].phase_offset_norm as f64,
                prev_out_1: 0.0,
                prev_out_2: 0.0,
            };
        }
        self.hb_stage1.reset();
        self.hb_stage2.reset();
        self.last_op_levels = [0.0; FM_OPERATOR_COUNT];
    }

    pub fn last_op_levels(&self) -> &[f32; FM_OPERATOR_COUNT] {
        &self.last_op_levels
    }

    pub fn process_sample(
        &mut self,
        tables: &BandlimitedTables,
        plan: &FmAdditiveCompiledPlan,
        ctx: OperatorNoteContext,
        mods: &OperatorModInputs,
    ) -> (f32, f32) {
        let os = plan.oversample;
        let os_factor = os.factor() as f64;
        let sub_sr = (ctx.sample_rate.max(8000.0) as f64) * os_factor;

        match os {
            OversampleFactor::X1 => self.step_sub_sample(tables, plan, ctx, sub_sr, mods),
            OversampleFactor::X2 => {
                let (l0, r0) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                let (l1, r1) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                self.hb_stage1.decimate_pair(l0, r0, l1, r1)
            }
            OversampleFactor::X4 => {
                let (l0, r0) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                let (l1, r1) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                let (m0l, m0r) = self.hb_stage1.decimate_pair(l0, r0, l1, r1);
                let (l2, r2) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                let (l3, r3) = self.step_sub_sample(tables, plan, ctx, sub_sr, mods);
                let (m1l, m1r) = self.hb_stage1.decimate_pair(l2, r2, l3, r3);
                self.hb_stage2.decimate_pair(m0l, m0r, m1l, m1r)
            }
        }
    }

    fn step_sub_sample(
        &mut self,
        tables: &BandlimitedTables,
        plan: &FmAdditiveCompiledPlan,
        ctx: OperatorNoteContext,
        sub_sr: f64,
        mods: &OperatorModInputs,
    ) -> (f32, f32) {
        let f0_hz = ctx.f0_hz;
        let midi_note = ctx.midi_note;
        let velocity = ctx.velocity;
        let mut prev_snapshot = [0.0_f32; FM_OPERATOR_COUNT];
        for i in 0..FM_OPERATOR_COUNT {
            prev_snapshot[i] = self.ops[i].prev_out_1;
        }

        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        let note_offset = (midi_note as f32) - 60.0;

        for i in 0..FM_OPERATOR_COUNT {
            let op = &plan.operators[i];
            if !op.enabled {
                self.ops[i].prev_out_2 = self.ops[i].prev_out_1;
                self.ops[i].prev_out_1 = 0.0;
                self.last_op_levels[i] = 0.0;
                continue;
            }

            let detune_mul = 2.0_f64
                .powf(((op.detune_cents + mods.op_pitch_semitones[i] * 100.0) as f64) / 1200.0);
            let base_freq = match op.freq_mode {
                OperatorFreqMode::Ratio => {
                    let kt_mul =
                        2.0_f64.powf(((note_offset * (op.key_tracking - 1.0)) as f64) / 12.0);
                    (f0_hz as f64) * (op.ratio as f64) * kt_mul * detune_mul
                }
                OperatorFreqMode::FixedHz => (op.fixed_hz as f64) * detune_mul,
            };
            let d_phase = (base_freq / sub_sr).clamp(-0.48, 0.48);

            let fb_avg = 0.5 * (self.ops[i].prev_out_1 + self.ops[i].prev_out_2);
            let fb_stab = (op.feedback_damping * fb_avg).tanh();
            let self_depth =
                (op.self_feedback + plan.matrix.mod_depths[i][i] + mods.matrix_mod_add[i][i])
                    .clamp(-4.0, 4.0);
            let fb_mod = self_depth * fb_stab;

            let mut ext_mod = 0.0_f32;
            let mut ext_abs_sum = 0.0_f32;
            for (j, &src_y) in prev_snapshot.iter().enumerate() {
                if j == i {
                    continue;
                }
                let depth = (plan.matrix.mod_depths[j][i] + mods.matrix_mod_add[j][i])
                    * mods.mod_wheel_scale;
                if depth.abs() > 1e-7 {
                    ext_mod += depth * src_y;
                    ext_abs_sum += depth.abs();
                }
            }

            let raw = match op.mod_mode {
                FmModulationMode::PhaseMod => {
                    self.ops[i].phase = wrap_unit_f64(self.ops[i].phase + d_phase);
                    let eval_phase = wrap_unit_f64(
                        self.ops[i].phase + ((ext_mod + fb_mod) as f64) * INV_TAU_F64,
                    );
                    tables.sample_waveform(op.waveform, eval_phase, d_phase.abs())
                }
                FmModulationMode::ThruZeroLinearFm => {
                    let mod_total = (ext_mod + fb_mod).clamp(-12.0, 12.0) as f64;
                    let inst_d_phase = (d_phase * (1.0 + mod_total)).clamp(-0.49, 0.49);
                    self.ops[i].phase = wrap_unit_f64(self.ops[i].phase + inst_d_phase);
                    tables.sample_waveform(op.waveform, self.ops[i].phase, inst_d_phase.abs())
                }
                FmModulationMode::RingMod => {
                    self.ops[i].phase = wrap_unit_f64(self.ops[i].phase + d_phase);
                    let eval_phase =
                        wrap_unit_f64(self.ops[i].phase + (fb_mod as f64) * INV_TAU_F64);
                    let carrier = tables.sample_waveform(op.waveform, eval_phase, d_phase.abs());
                    let rm_weight = ext_abs_sum.clamp(0.0, 1.0);
                    carrier * ((1.0 - rm_weight) + ext_mod)
                }
            };

            let vel_gain = 1.0 - op.velocity_sensitivity + op.velocity_sensitivity * velocity;
            let level = (op.output_level * mods.op_level_mul[i] * vel_gain).clamp(0.0, 4.0);
            let out = flush_denormal((raw * level) as f64) as f32;
            let bounded = if out.is_finite() {
                out.clamp(-4.0, 4.0)
            } else {
                0.0
            };

            self.ops[i].prev_out_2 = self.ops[i].prev_out_1;
            self.ops[i].prev_out_1 = bounded;
            self.last_op_levels[i] = bounded.abs();

            let mix = plan.matrix.carrier_mix[i];
            if mix > 1e-7 {
                let pan_angle = (op.pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * PI;
                let g_l = pan_angle.cos() * mix;
                let g_r = pan_angle.sin() * mix;
                out_l += bounded * g_l;
                out_r += bounded * g_r;
            }
        }

        (
            flush_denormal(out_l as f64) as f32,
            flush_denormal(out_r as f64) as f32,
        )
    }
}
