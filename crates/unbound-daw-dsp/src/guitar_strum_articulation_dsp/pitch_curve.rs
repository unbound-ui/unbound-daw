use core::f64::consts::TAU;

use crate::smoother::{ParamSmoother, flush_denormal};

pub const MAX_BEND_CONTROL_POINTS: usize = 16;
const PITCH_DELAY_BUFFER_LEN: usize = 1024;
const PITCH_WINDOW_SAMPLES: f64 = 256.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BendControlPoint {
    pub normalized_time: f32,
    pub semitone_offset: f32,
}

impl Default for BendControlPoint {
    fn default() -> Self {
        Self {
            normalized_time: 0.0,
            semitone_offset: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BendCurve {
    points: [BendControlPoint; MAX_BEND_CONTROL_POINTS],
    count: usize,
    pre_bend: bool,
}

impl Default for BendCurve {
    fn default() -> Self {
        Self {
            points: [BendControlPoint::default(); MAX_BEND_CONTROL_POINTS],
            count: 0,
            pre_bend: false,
        }
    }
}

impl BendCurve {
    pub fn from_points(input: &[BendControlPoint], pre_bend: bool) -> Self {
        let mut curve = Self {
            points: [BendControlPoint::default(); MAX_BEND_CONTROL_POINTS],
            count: 0,
            pre_bend,
        };
        let mut last_t = -1.0_f32;
        for pt in input.iter().take(MAX_BEND_CONTROL_POINTS) {
            if !pt.normalized_time.is_finite() || !pt.semitone_offset.is_finite() {
                continue;
            }
            let t = pt.normalized_time.clamp(0.0, 1.0);
            if t < last_t {
                continue;
            }
            let semi = pt.semitone_offset.clamp(-12.0, 12.0);
            curve.points[curve.count] = BendControlPoint {
                normalized_time: t,
                semitone_offset: semi,
            };
            curve.count += 1;
            last_t = t;
        }
        curve
    }

    pub fn full_step_bend() -> Self {
        Self::from_points(
            &[
                BendControlPoint {
                    normalized_time: 0.0,
                    semitone_offset: 0.0,
                },
                BendControlPoint {
                    normalized_time: 0.35,
                    semitone_offset: 2.0,
                },
                BendControlPoint {
                    normalized_time: 1.0,
                    semitone_offset: 2.0,
                },
            ],
            false,
        )
    }

    pub fn pre_bend_release(semitones: f32) -> Self {
        let safe_semi = if semitones.is_finite() {
            semitones.clamp(-12.0, 12.0)
        } else {
            2.0
        };
        Self::from_points(
            &[
                BendControlPoint {
                    normalized_time: 0.0,
                    semitone_offset: safe_semi,
                },
                BendControlPoint {
                    normalized_time: 0.3,
                    semitone_offset: safe_semi,
                },
                BendControlPoint {
                    normalized_time: 0.85,
                    semitone_offset: 0.0,
                },
                BendControlPoint {
                    normalized_time: 1.0,
                    semitone_offset: 0.0,
                },
            ],
            true,
        )
    }

    pub const fn is_pre_bend(&self) -> bool {
        self.pre_bend
    }

    pub const fn len(&self) -> usize {
        self.count
    }

    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn evaluate(&self, normalized_time: f32) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        if self.count == 1 {
            return self.points[0].semitone_offset;
        }
        let t = if normalized_time.is_finite() {
            normalized_time.clamp(0.0, 1.0)
        } else {
            0.0
        };

        if t <= self.points[0].normalized_time {
            return self.points[0].semitone_offset;
        }
        if t >= self.points[self.count - 1].normalized_time {
            return self.points[self.count - 1].semitone_offset;
        }

        let mut seg = 0_usize;
        while seg + 1 < self.count && t > self.points[seg + 1].normalized_time {
            seg += 1;
        }

        let p0 = self.points[seg];
        let p1 = self.points[seg + 1];
        let dt = f64::from(p1.normalized_time - p0.normalized_time);
        if dt <= 1e-6 {
            return p1.semitone_offset;
        }

        let u = ((f64::from(t) - f64::from(p0.normalized_time)) / dt).clamp(0.0, 1.0);
        let y0 = f64::from(p0.semitone_offset);
        let y1 = f64::from(p1.semitone_offset);
        let m0 = self.monotone_tangent(seg);
        let m1 = self.monotone_tangent(seg + 1);

        let u2 = u * u;
        let u3 = u2 * u;
        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;

        let val = h00 * y0 + h10 * dt * m0 + h01 * y1 + h11 * dt * m1;
        val as f32
    }

    fn secant_slope(&self, idx: usize) -> f64 {
        let p0 = self.points[idx];
        let p1 = self.points[idx + 1];
        let dt = f64::from(p1.normalized_time - p0.normalized_time);
        if dt <= 1e-6 {
            0.0
        } else {
            (f64::from(p1.semitone_offset) - f64::from(p0.semitone_offset)) / dt
        }
    }

    fn monotone_tangent(&self, idx: usize) -> f64 {
        if self.count < 2 {
            return 0.0;
        }
        if idx == 0 {
            return self.secant_slope(0);
        }
        if idx + 1 >= self.count {
            return self.secant_slope(self.count - 2);
        }
        let d_left = self.secant_slope(idx - 1);
        let d_right = self.secant_slope(idx);
        if d_left * d_right <= 0.0 {
            0.0
        } else {
            (2.0 * d_left * d_right) / (d_left + d_right)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlideMode {
    LegatoStep,
    ContinuousGlissando,
}

#[derive(Debug, Clone)]
pub struct PitchCurveModulator {
    sample_rate: f32,
    bend_smoother: ParamSmoother,
    slide_smoother: ParamSmoother,
    vibrato_depth_smoother: ParamSmoother,
    vibrato_rate_hz: f32,
    vibrato_phase: f64,
    slide_glide_ms: f32,
    active_curve: BendCurve,
    curve_active: bool,
    curve_elapsed_samples: u64,
    curve_duration_samples: u64,
    slide_active: bool,
    slide_mode: SlideMode,
    slide_from_semitones: f32,
    slide_to_semitones: f32,
    slide_elapsed_samples: u64,
    slide_duration_samples: u64,
    current_total_semitones: f32,
    delay_left: [f32; PITCH_DELAY_BUFFER_LEN],
    delay_right: [f32; PITCH_DELAY_BUFFER_LEN],
    write_pos: usize,
    phasor: f64,
}

impl PitchCurveModulator {
    pub fn new(sample_rate: f32) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate);
        Self {
            sample_rate: safe_sr,
            bend_smoother: ParamSmoother::new(0.0, 8.0, f64::from(safe_sr)),
            slide_smoother: ParamSmoother::new(0.0, 6.0, f64::from(safe_sr)),
            vibrato_depth_smoother: ParamSmoother::new(0.0, 12.0, f64::from(safe_sr)),
            vibrato_rate_hz: 5.5,
            vibrato_phase: 0.0,
            slide_glide_ms: 45.0,
            active_curve: BendCurve::default(),
            curve_active: false,
            curve_elapsed_samples: 0,
            curve_duration_samples: 0,
            slide_active: false,
            slide_mode: SlideMode::ContinuousGlissando,
            slide_from_semitones: 0.0,
            slide_to_semitones: 0.0,
            slide_elapsed_samples: 0,
            slide_duration_samples: 0,
            current_total_semitones: 0.0,
            delay_left: [0.0; PITCH_DELAY_BUFFER_LEN],
            delay_right: [0.0; PITCH_DELAY_BUFFER_LEN],
            write_pos: 0,
            phasor: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.bend_smoother.reset(0.0);
        self.slide_smoother.reset(0.0);
        self.vibrato_depth_smoother.reset(0.0);
        self.vibrato_phase = 0.0;
        self.curve_active = false;
        self.curve_elapsed_samples = 0;
        self.curve_duration_samples = 0;
        self.slide_active = false;
        self.slide_elapsed_samples = 0;
        self.slide_duration_samples = 0;
        self.current_total_semitones = 0.0;
        self.delay_left.fill(0.0);
        self.delay_right.fill(0.0);
        self.write_pos = 0;
        self.phasor = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let safe_sr = sanitize_sample_rate(sample_rate);
        let bend_target = self.bend_smoother.target();
        let slide_target = self.slide_smoother.target();
        let vib_target = self.vibrato_depth_smoother.target();
        self.sample_rate = safe_sr;
        self.bend_smoother = ParamSmoother::new(bend_target, 8.0, f64::from(safe_sr));
        self.slide_smoother = ParamSmoother::new(slide_target, 6.0, f64::from(safe_sr));
        self.vibrato_depth_smoother = ParamSmoother::new(vib_target, 12.0, f64::from(safe_sr));
    }

    pub fn set_params(
        &mut self,
        bend_semitones: f32,
        vibrato_depth_cents: f32,
        vibrato_rate_hz: f32,
        slide_glide_ms: f32,
    ) {
        let safe_bend = clamp_finite(bend_semitones, -12.0, 12.0, 0.0);
        let safe_vib_depth = clamp_finite(vibrato_depth_cents, 0.0, 200.0, 0.0);
        let safe_vib_rate = clamp_finite(vibrato_rate_hz, 0.1, 16.0, 5.5);
        let safe_glide = clamp_finite(slide_glide_ms, 1.0, 1_000.0, 45.0);

        if !self.curve_active {
            self.bend_smoother.set_target(f64::from(safe_bend));
        }
        self.vibrato_depth_smoother
            .set_target(f64::from(safe_vib_depth));
        self.vibrato_rate_hz = safe_vib_rate;
        self.slide_glide_ms = safe_glide;
    }

    pub fn trigger_bend_curve(&mut self, curve: BendCurve, duration_ms: f32) {
        let safe_ms = clamp_finite(duration_ms, 5.0, 10_000.0, 250.0);
        let duration_samples =
            ((f64::from(safe_ms) * 0.001 * f64::from(self.sample_rate)).round() as u64).max(1);
        self.active_curve = curve;
        self.curve_active = !curve.is_empty();
        self.curve_elapsed_samples = 0;
        self.curve_duration_samples = duration_samples;
        if self.curve_active {
            let start_val = f64::from(curve.evaluate(0.0));
            if curve.is_pre_bend() {
                self.bend_smoother.reset(start_val);
            } else {
                self.bend_smoother.set_target(start_val);
            }
        }
    }

    pub fn trigger_slide(&mut self, from_semitones: f32, to_semitones: f32, mode: SlideMode) {
        let from = clamp_finite(from_semitones, -24.0, 24.0, 0.0);
        let to = clamp_finite(to_semitones, -24.0, 24.0, 0.0);
        let duration_samples =
            ((f64::from(self.slide_glide_ms) * 0.001 * f64::from(self.sample_rate)).round() as u64)
                .max(1);
        self.slide_active = true;
        self.slide_mode = mode;
        self.slide_from_semitones = from;
        self.slide_to_semitones = to;
        self.slide_elapsed_samples = 0;
        self.slide_duration_samples = duration_samples;
        self.slide_smoother.reset(f64::from(from));
    }

    pub const fn current_pitch_semitones(&self) -> f32 {
        self.current_total_semitones
    }

    pub fn current_pitch_ratio(&self) -> f32 {
        2.0_f64.powf(f64::from(self.current_total_semitones) / 12.0) as f32
    }

    #[inline]
    pub fn next_pitch_semitones(&mut self) -> f64 {
        if self.curve_active {
            let norm =
                (self.curve_elapsed_samples as f64) / (self.curve_duration_samples.max(1) as f64);
            let target = f64::from(self.active_curve.evaluate(norm as f32));
            self.bend_smoother.set_target(target);
            self.curve_elapsed_samples = self.curve_elapsed_samples.saturating_add(1);
            if self.curve_elapsed_samples >= self.curve_duration_samples {
                self.curve_active = false;
            }
        }
        let bend = self.bend_smoother.next();

        if self.slide_active {
            let norm = ((self.slide_elapsed_samples as f64)
                / (self.slide_duration_samples.max(1) as f64))
                .clamp(0.0, 1.0);
            let raw_slide = match self.slide_mode {
                SlideMode::ContinuousGlissando => {
                    let s = norm * norm * (3.0 - 2.0 * norm);
                    f64::from(self.slide_from_semitones)
                        + (f64::from(self.slide_to_semitones)
                            - f64::from(self.slide_from_semitones))
                            * s
                }
                SlideMode::LegatoStep => {
                    let interp = f64::from(self.slide_from_semitones)
                        + (f64::from(self.slide_to_semitones)
                            - f64::from(self.slide_from_semitones))
                            * norm;
                    interp.round()
                }
            };
            self.slide_smoother.set_target(raw_slide);
            self.slide_elapsed_samples = self.slide_elapsed_samples.saturating_add(1);
            if self.slide_elapsed_samples >= self.slide_duration_samples {
                self.slide_active = false;
                self.slide_smoother
                    .set_target(f64::from(self.slide_to_semitones));
            }
        }
        let slide = self.slide_smoother.next();

        let vib_depth_cents = self.vibrato_depth_smoother.next();
        let phase_inc = f64::from(self.vibrato_rate_hz) / f64::from(self.sample_rate);
        self.vibrato_phase += phase_inc;
        if self.vibrato_phase >= 1.0 {
            self.vibrato_phase -= self.vibrato_phase.floor();
        }
        let vibrato = (vib_depth_cents * 0.01) * (self.vibrato_phase * TAU).sin();

        let total = flush_denormal(bend + slide + vibrato);
        self.current_total_semitones = total as f32;
        total
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, in_left: f64, in_right: f64) -> (f64, f64) {
        let total_semitones = self.next_pitch_semitones();

        self.delay_left[self.write_pos] = in_left as f32;
        self.delay_right[self.write_pos] = in_right as f32;
        let current_write = self.write_pos;
        self.write_pos = (self.write_pos + 1) % PITCH_DELAY_BUFFER_LEN;

        if total_semitones.abs() < 1e-4 {
            return (in_left, in_right);
        }

        let ratio = 2.0_f64.powf(total_semitones / 12.0);
        let rate_delta = (1.0 - ratio) / PITCH_WINDOW_SAMPLES;
        self.phasor += rate_delta;
        self.phasor -= self.phasor.floor();

        let p0 = self.phasor;
        let p1 = (self.phasor + 0.5) - (self.phasor + 0.5).floor();

        let d0 = 2.0 + p0 * PITCH_WINDOW_SAMPLES;
        let d1 = 2.0 + p1 * PITCH_WINDOW_SAMPLES;

        let w0 = 0.5 * (1.0 - (TAU * p0).cos());
        let w1 = 0.5 * (1.0 - (TAU * p1).cos());

        let l0 = read_fractional(&self.delay_left, current_write, d0);
        let l1 = read_fractional(&self.delay_left, current_write, d1);
        let r0 = read_fractional(&self.delay_right, current_write, d0);
        let r1 = read_fractional(&self.delay_right, current_write, d1);

        let out_l = flush_denormal(l0 * w0 + l1 * w1);
        let out_r = flush_denormal(r0 * w0 + r1 * w1);
        (out_l, out_r)
    }
}

#[inline]
fn read_fractional(
    buf: &[f32; PITCH_DELAY_BUFFER_LEN],
    write_pos: usize,
    delay_samples: f64,
) -> f64 {
    let clamped = delay_samples.clamp(1.0, (PITCH_DELAY_BUFFER_LEN - 3) as f64);
    let idx_floor = clamped.floor() as usize;
    let frac = clamped - (idx_floor as f64);
    let p0 = (write_pos + PITCH_DELAY_BUFFER_LEN - idx_floor) % PITCH_DELAY_BUFFER_LEN;
    let p1 = (p0 + PITCH_DELAY_BUFFER_LEN - 1) % PITCH_DELAY_BUFFER_LEN;
    let s0 = f64::from(buf[p0]);
    let s1 = f64::from(buf[p1]);
    s0 + (s1 - s0) * frac
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= 8_000.0 {
        sample_rate.min(384_000.0)
    } else {
        48_000.0
    }
}

fn clamp_finite(value: f32, min_val: f32, max_val: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback
    }
}
