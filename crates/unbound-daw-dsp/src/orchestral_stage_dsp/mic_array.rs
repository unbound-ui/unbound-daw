use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, TAU};

use crate::orchestral_stage_dsp::params::{
    SPEED_OF_SOUND_MPS, STAGE_MAX_X_METERS, SectionStagePlacement, flush_denormal_f32,
};
use crate::smoother::ParamSmoother;

const CLOSE_MIC_DISTANCE_M: f32 = 1.6;
const DISTANCE_REF_M: f32 = 2.0;

const DECCA_LEFT_POS: (f32, f32, f32) = (-1.0, -0.5, 3.2);
const DECCA_CENTER_POS: (f32, f32, f32) = (0.0, -1.7, 3.2);
const DECCA_RIGHT_POS: (f32, f32, f32) = (1.0, -0.5, 3.2);

const OUTRIGGER_LEFT_POS: (f32, f32, f32) = (-4.5, -0.3, 3.2);
const OUTRIGGER_RIGHT_POS: (f32, f32, f32) = (4.5, -0.3, 3.2);

const AMBIENT_LEFT_POS: (f32, f32, f32) = (-3.0, -7.5, 4.5);
const AMBIENT_RIGHT_POS: (f32, f32, f32) = (3.0, -7.5, 4.5);

const HALL_HALF_WIDTH_M: f32 = 11.0;
const HALL_BACK_WALL_Y_M: f32 = 16.0;
const HALL_CEILING_Z_M: f32 = 14.0;
const WALL_REFLECTION_GAIN: f32 = 0.72;

const MAX_DELAY_SECONDS: f32 = 0.25;
const PLACEMENT_SMOOTH_TAU_MS: f64 = 16.0;

const AIR_BASE_CUTOFF_HZ: f32 = 20_000.0;
const AIR_DISTANCE_FACTOR: f32 = 0.08;
const AIR_MIN_CUTOFF_HZ: f32 = 1_200.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct MicBusSample {
    pub close_l: f32,
    pub close_r: f32,
    pub decca_l: f32,
    pub decca_r: f32,
    pub outrigger_l: f32,
    pub outrigger_r: f32,
    pub ambient_l: f32,
    pub ambient_r: f32,
}

#[derive(Debug, Clone)]
pub struct FractionalDelayLine {
    buffer: Vec<f32>,
    mask: usize,
    write_idx: usize,
}

impl FractionalDelayLine {
    pub fn new(min_capacity: usize) -> Self {
        let len = min_capacity.max(64).next_power_of_two();
        Self {
            buffer: vec![0.0; len],
            mask: len - 1,
            write_idx: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_idx = 0;
    }

    pub fn max_delay_samples(&self) -> f32 {
        self.buffer.len().saturating_sub(4) as f32
    }

    #[inline]
    pub fn write(&mut self, sample: f32) {
        self.buffer[self.write_idx] = flush_denormal_f32(sample);
        self.write_idx = (self.write_idx + 1) & self.mask;
    }

    #[inline]
    pub fn read_lagrange3(&self, delay_samples: f32) -> f32 {
        let max_delay = self.max_delay_samples();
        let d = delay_samples.clamp(1.0, max_delay);
        let int_delay = d.floor() as usize;
        let t = d - int_delay as f32;

        let latest = self.write_idx.wrapping_sub(1);
        let idx_m1 = latest.wrapping_sub(int_delay.saturating_sub(1)) & self.mask;
        let idx_0 = latest.wrapping_sub(int_delay) & self.mask;
        let idx_1 = latest.wrapping_sub(int_delay + 1) & self.mask;
        let idx_2 = latest.wrapping_sub(int_delay + 2) & self.mask;

        let y_m1 = self.buffer[idx_m1];
        let y_0 = self.buffer[idx_0];
        let y_1 = self.buffer[idx_1];
        let y_2 = self.buffer[idx_2];

        let t_p1 = t + 1.0;
        let t_m1 = t - 1.0;
        let t_m2 = t - 2.0;

        let c_m1 = -(t * t_m1 * t_m2) * (1.0 / 6.0);
        let c_0 = (t_p1 * t_m1 * t_m2) * 0.5;
        let c_1 = -(t_p1 * t * t_m2) * 0.5;
        let c_2 = (t_p1 * t * t_m1) * (1.0 / 6.0);

        flush_denormal_f32(c_m1 * y_m1 + c_0 * y_0 + c_1 * y_1 + c_2 * y_2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AirAbsorptionFilter {
    sample_rate: f32,
    state: f32,
}

impl AirAbsorptionFilter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            state: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32, distance_meters: f32) -> f32 {
        let d = distance_meters.max(0.0);
        let max_fc = self.sample_rate * 0.45;
        let cutoff = (AIR_BASE_CUTOFF_HZ / (1.0 + AIR_DISTANCE_FACTOR * d))
            .clamp(AIR_MIN_CUTOFF_HZ.min(max_fc), max_fc);
        let alpha = (1.0 - (-TAU * cutoff / self.sample_rate).exp()).clamp(0.001, 1.0);
        self.state = flush_denormal_f32(self.state + alpha * (input - self.state));
        self.state
    }
}

#[inline]
fn distance_3d(a: (f32, f32, f32), b: (f32, f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    let dz = a.2 - b.2;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[inline]
fn distance_attenuation(distance_m: f32) -> f32 {
    DISTANCE_REF_M / distance_m.max(DISTANCE_REF_M)
}

pub fn compute_decca_center_distance(stage_x_meters: f32, stage_y_meters: f32) -> f32 {
    distance_3d((stage_x_meters, stage_y_meters, 0.0), DECCA_CENTER_POS)
}

pub fn compute_decca_center_delay_ms(stage_x_meters: f32, stage_y_meters: f32) -> f32 {
    (compute_decca_center_distance(stage_x_meters, stage_y_meters) / SPEED_OF_SOUND_MPS) * 1000.0
}

pub fn compute_outrigger_distances(stage_x_meters: f32, stage_y_meters: f32) -> (f32, f32) {
    let src = (stage_x_meters, stage_y_meters, 0.0);
    (
        distance_3d(src, OUTRIGGER_LEFT_POS),
        distance_3d(src, OUTRIGGER_RIGHT_POS),
    )
}

fn first_order_mirror_sources(x: f32, y: f32) -> [(f32, f32, f32); 4] {
    [
        (-2.0 * HALL_HALF_WIDTH_M - x, y, 0.0),
        (2.0 * HALL_HALF_WIDTH_M - x, y, 0.0),
        (x, 2.0 * HALL_BACK_WALL_Y_M - y, 0.0),
        (x, y, 2.0 * HALL_CEILING_Z_M),
    ]
}

pub fn compute_earliest_reflection_ms(stage_x_meters: f32, stage_y_meters: f32) -> f32 {
    let mirrors = first_order_mirror_sources(stage_x_meters, stage_y_meters);
    let mut min_dist = f32::MAX;
    for mirror in mirrors {
        let d = distance_3d(mirror, DECCA_CENTER_POS);
        if d < min_dist {
            min_dist = d;
        }
    }
    (min_dist / SPEED_OF_SOUND_MPS) * 1000.0
}

#[derive(Debug, Clone)]
pub struct SectionSpatialProcessor {
    sample_rate: f32,
    samples_per_meter: f32,
    x_smoother: ParamSmoother,
    y_smoother: ParamSmoother,
    delay_line: FractionalDelayLine,
    decca_l_air: AirAbsorptionFilter,
    decca_c_air: AirAbsorptionFilter,
    decca_r_air: AirAbsorptionFilter,
    outrigger_l_air: AirAbsorptionFilter,
    outrigger_r_air: AirAbsorptionFilter,
    ambient_l_air: AirAbsorptionFilter,
    ambient_r_air: AirAbsorptionFilter,
    er_l_air: AirAbsorptionFilter,
    er_r_air: AirAbsorptionFilter,
}

impl SectionSpatialProcessor {
    pub fn new(sample_rate: f32) -> Self {
        let sr64 = f64::from(sample_rate);
        let default_place = SectionStagePlacement::default();
        let delay_capacity = ((MAX_DELAY_SECONDS * sample_rate).ceil() as usize) + 16;
        Self {
            sample_rate,
            samples_per_meter: sample_rate / SPEED_OF_SOUND_MPS,
            x_smoother: ParamSmoother::new(
                f64::from(default_place.stage_x_meters),
                PLACEMENT_SMOOTH_TAU_MS,
                sr64,
            ),
            y_smoother: ParamSmoother::new(
                f64::from(default_place.stage_y_meters),
                PLACEMENT_SMOOTH_TAU_MS,
                sr64,
            ),
            delay_line: FractionalDelayLine::new(delay_capacity),
            decca_l_air: AirAbsorptionFilter::new(sample_rate),
            decca_c_air: AirAbsorptionFilter::new(sample_rate),
            decca_r_air: AirAbsorptionFilter::new(sample_rate),
            outrigger_l_air: AirAbsorptionFilter::new(sample_rate),
            outrigger_r_air: AirAbsorptionFilter::new(sample_rate),
            ambient_l_air: AirAbsorptionFilter::new(sample_rate),
            ambient_r_air: AirAbsorptionFilter::new(sample_rate),
            er_l_air: AirAbsorptionFilter::new(sample_rate),
            er_r_air: AirAbsorptionFilter::new(sample_rate),
        }
    }

    pub fn set_placement(&mut self, placement: SectionStagePlacement, snap: bool) {
        let clean = placement.sanitized();
        if snap {
            self.x_smoother.reset(f64::from(clean.stage_x_meters));
            self.y_smoother.reset(f64::from(clean.stage_y_meters));
        } else {
            self.x_smoother.set_target(f64::from(clean.stage_x_meters));
            self.y_smoother.set_target(f64::from(clean.stage_y_meters));
        }
    }

    pub fn current_position(&self) -> (f32, f32) {
        (
            self.x_smoother.current() as f32,
            self.y_smoother.current() as f32,
        )
    }

    pub fn reset(&mut self) {
        self.delay_line.reset();
        self.decca_l_air.reset();
        self.decca_c_air.reset();
        self.decca_r_air.reset();
        self.outrigger_l_air.reset();
        self.outrigger_r_air.reset();
        self.ambient_l_air.reset();
        self.ambient_r_air.reset();
        self.er_l_air.reset();
        self.er_r_air.reset();
        self.x_smoother.reset(self.x_smoother.target());
        self.y_smoother.reset(self.y_smoother.target());
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> MicBusSample {
        let x = self.x_smoother.next() as f32;
        let y = self.y_smoother.next() as f32;
        let src = (x, y, 0.0);

        self.delay_line.write(input);

        let close_delay = CLOSE_MIC_DISTANCE_M * self.samples_per_meter;
        let close_mono = self.delay_line.read_lagrange3(close_delay);
        let pan = (x / STAGE_MAX_X_METERS).clamp(-1.0, 1.0);
        let pan_angle = (pan + 1.0) * FRAC_PI_4;
        let close_l = close_mono * pan_angle.cos();
        let close_r = close_mono * pan_angle.sin();

        let d_decca_l = distance_3d(src, DECCA_LEFT_POS);
        let d_decca_c = distance_3d(src, DECCA_CENTER_POS);
        let d_decca_r = distance_3d(src, DECCA_RIGHT_POS);

        let raw_dl = self
            .delay_line
            .read_lagrange3(d_decca_l * self.samples_per_meter)
            * distance_attenuation(d_decca_l);
        let raw_dc = self
            .delay_line
            .read_lagrange3(d_decca_c * self.samples_per_meter)
            * distance_attenuation(d_decca_c);
        let raw_dr = self
            .delay_line
            .read_lagrange3(d_decca_r * self.samples_per_meter)
            * distance_attenuation(d_decca_r);

        let dl = self.decca_l_air.process(raw_dl, d_decca_l);
        let dc = self.decca_c_air.process(raw_dc, d_decca_c) * FRAC_1_SQRT_2;
        let dr = self.decca_r_air.process(raw_dr, d_decca_r);

        let decca_l = dl + dc;
        let decca_r = dr + dc;

        let d_out_l = distance_3d(src, OUTRIGGER_LEFT_POS);
        let d_out_r = distance_3d(src, OUTRIGGER_RIGHT_POS);

        let raw_ol = self
            .delay_line
            .read_lagrange3(d_out_l * self.samples_per_meter)
            * distance_attenuation(d_out_l);
        let raw_or = self
            .delay_line
            .read_lagrange3(d_out_r * self.samples_per_meter)
            * distance_attenuation(d_out_r);

        let outrigger_l = self.outrigger_l_air.process(raw_ol, d_out_l);
        let outrigger_r = self.outrigger_r_air.process(raw_or, d_out_r);

        let d_amb_l = distance_3d(src, AMBIENT_LEFT_POS);
        let d_amb_r = distance_3d(src, AMBIENT_RIGHT_POS);

        let raw_al = self
            .delay_line
            .read_lagrange3(d_amb_l * self.samples_per_meter)
            * distance_attenuation(d_amb_l);
        let raw_ar = self
            .delay_line
            .read_lagrange3(d_amb_r * self.samples_per_meter)
            * distance_attenuation(d_amb_r);

        let amb_direct_l = self.ambient_l_air.process(raw_al, d_amb_l);
        let amb_direct_r = self.ambient_r_air.process(raw_ar, d_amb_r);

        let mirrors = first_order_mirror_sources(x, y);
        let mut er_sum_l = 0.0_f32;
        let mut er_sum_r = 0.0_f32;
        let mut er_dist_l_avg = 0.0_f32;
        let mut er_dist_r_avg = 0.0_f32;

        for mirror in mirrors {
            let dl_er = distance_3d(mirror, AMBIENT_LEFT_POS);
            let dr_er = distance_3d(mirror, AMBIENT_RIGHT_POS);
            er_dist_l_avg += dl_er * 0.25;
            er_dist_r_avg += dr_er * 0.25;
            er_sum_l += self
                .delay_line
                .read_lagrange3(dl_er * self.samples_per_meter)
                * distance_attenuation(dl_er)
                * WALL_REFLECTION_GAIN;
            er_sum_r += self
                .delay_line
                .read_lagrange3(dr_er * self.samples_per_meter)
                * distance_attenuation(dr_er)
                * WALL_REFLECTION_GAIN;
        }

        let er_l = self.er_l_air.process(er_sum_l * 0.5, er_dist_l_avg);
        let er_r = self.er_r_air.process(er_sum_r * 0.5, er_dist_r_avg);

        MicBusSample {
            close_l: flush_denormal_f32(close_l),
            close_r: flush_denormal_f32(close_r),
            decca_l: flush_denormal_f32(decca_l),
            decca_r: flush_denormal_f32(decca_r),
            outrigger_l: flush_denormal_f32(outrigger_l),
            outrigger_r: flush_denormal_f32(outrigger_r),
            ambient_l: flush_denormal_f32(amb_direct_l + er_l),
            ambient_r: flush_denormal_f32(amb_direct_r + er_r),
        }
    }
}
