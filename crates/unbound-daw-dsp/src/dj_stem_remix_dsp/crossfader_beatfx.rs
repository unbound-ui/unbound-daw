use std::f64::consts::{FRAC_PI_2, TAU};

use crate::smoother::{ParamSmoother, flush_denormal};

const DELAY_LINE_CAPACITY: usize = 131_072;
const DELAY_LINE_MASK: usize = DELAY_LINE_CAPACITY - 1;
const REVERB_COMB_LENGTHS_L: [usize; 4] = [1_557, 1_617, 1_491, 1_422];
const REVERB_COMB_LENGTHS_R: [usize; 4] = [1_580, 1_640, 1_514, 1_445];
const REVERB_ALLPASS_LENGTHS_L: [usize; 2] = [225, 556];
const REVERB_ALLPASS_LENGTHS_R: [usize; 2] = [248, 579];
const FAST_CUT_EDGE: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfaderAssign {
    SideA,
    Thru,
    SideB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfaderCurve {
    Linear,
    ConstantPower,
    FastCutScratch,
    CenterDip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatFxKind {
    Bypass,
    BeatEcho,
    BeatRoll,
    StutterGate,
    SyncFlanger,
    WashReverb,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatFxParams {
    pub kind: BeatFxKind,
    pub wet_mix: f32,
    pub beat_division: f32,
    pub feedback: f32,
    pub bpm: f32,
}

impl Default for BeatFxParams {
    fn default() -> Self {
        Self {
            kind: BeatFxKind::Bypass,
            wet_mix: 0.0,
            beat_division: 0.5,
            feedback: 0.45,
            bpm: 128.0,
        }
    }
}

pub fn evaluate_crossfader_gains(position: f32, curve: CrossfaderCurve) -> (f32, f32) {
    let x = if position.is_finite() {
        f64::from(position).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let (ga, gb) = match curve {
        CrossfaderCurve::Linear => (1.0 - x, x),
        CrossfaderCurve::ConstantPower => ((FRAC_PI_2 * x).cos(), (FRAC_PI_2 * x).sin()),
        CrossfaderCurve::FastCutScratch => {
            let a = if x >= 1.0 - FAST_CUT_EDGE {
                ((1.0 - x) / FAST_CUT_EDGE).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let b = if x <= FAST_CUT_EDGE {
                (x / FAST_CUT_EDGE).clamp(0.0, 1.0)
            } else {
                1.0
            };
            (a, b)
        }
        CrossfaderCurve::CenterDip => ((1.0 - x).powf(1.5), x.powf(1.5)),
    };
    (ga as f32, gb as f32)
}

#[derive(Debug, Clone)]
struct CombDelay {
    buf: Vec<f64>,
    pos: usize,
    filter_store: f64,
}

impl CombDelay {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            pos: 0,
            filter_store: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
        self.filter_store = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, feedback: f64, damp: f64) -> f64 {
        let output = self.buf[self.pos];
        self.filter_store = flush_denormal(output * (1.0 - damp) + self.filter_store * damp);
        self.buf[self.pos] = flush_denormal(input + self.filter_store * feedback);
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
struct AllpassDelay {
    buf: Vec<f64>,
    pos: usize,
}

impl AllpassDelay {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let buffered = self.buf[self.pos];
        let output = flush_denormal(buffered - input);
        self.buf[self.pos] = flush_denormal(input + buffered * 0.5);
        self.pos += 1;
        if self.pos >= self.buf.len() {
            self.pos = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
pub struct BeatFxProcessor {
    sample_rate_hz: f64,
    params: BeatFxParams,
    wet_smoother: ParamSmoother,
    feedback_smoother: ParamSmoother,
    gate_env_smoother: ParamSmoother,
    delay_l: Vec<f64>,
    delay_r: Vec<f64>,
    write_pos: usize,
    echo_lp_l: f64,
    echo_lp_r: f64,
    roll_capture_active: bool,
    roll_slice_len: usize,
    roll_read_offset: usize,
    phase_samples: f64,
    combs_l: [CombDelay; 4],
    combs_r: [CombDelay; 4],
    allpasses_l: [AllpassDelay; 2],
    allpasses_r: [AllpassDelay; 2],
}

impl BeatFxProcessor {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        Self {
            sample_rate_hz: sr,
            params: BeatFxParams::default(),
            wet_smoother: ParamSmoother::new(0.0, 6.0, sr),
            feedback_smoother: ParamSmoother::new(0.45, 8.0, sr),
            gate_env_smoother: ParamSmoother::new(1.0, 2.0, sr),
            delay_l: vec![0.0; DELAY_LINE_CAPACITY],
            delay_r: vec![0.0; DELAY_LINE_CAPACITY],
            write_pos: 0,
            echo_lp_l: 0.0,
            echo_lp_r: 0.0,
            roll_capture_active: false,
            roll_slice_len: 12_000,
            roll_read_offset: 0,
            phase_samples: 0.0,
            combs_l: [
                CombDelay::new(REVERB_COMB_LENGTHS_L[0]),
                CombDelay::new(REVERB_COMB_LENGTHS_L[1]),
                CombDelay::new(REVERB_COMB_LENGTHS_L[2]),
                CombDelay::new(REVERB_COMB_LENGTHS_L[3]),
            ],
            combs_r: [
                CombDelay::new(REVERB_COMB_LENGTHS_R[0]),
                CombDelay::new(REVERB_COMB_LENGTHS_R[1]),
                CombDelay::new(REVERB_COMB_LENGTHS_R[2]),
                CombDelay::new(REVERB_COMB_LENGTHS_R[3]),
            ],
            allpasses_l: [
                AllpassDelay::new(REVERB_ALLPASS_LENGTHS_L[0]),
                AllpassDelay::new(REVERB_ALLPASS_LENGTHS_L[1]),
            ],
            allpasses_r: [
                AllpassDelay::new(REVERB_ALLPASS_LENGTHS_R[0]),
                AllpassDelay::new(REVERB_ALLPASS_LENGTHS_R[1]),
            ],
        }
    }

    pub fn set_params(&mut self, params: BeatFxParams) {
        let was_roll =
            matches!(self.params.kind, BeatFxKind::BeatRoll) && self.params.wet_mix > 0.01;
        let now_roll = matches!(params.kind, BeatFxKind::BeatRoll) && params.wet_mix > 0.01;
        if !was_roll && now_roll {
            self.roll_capture_active = true;
            self.roll_slice_len =
                self.beat_period_samples(params.bpm, params.beat_division)
                    .clamp(64.0, (DELAY_LINE_CAPACITY / 2) as f64) as usize;
            self.roll_read_offset = 0;
        } else if !now_roll {
            self.roll_capture_active = false;
        }
        self.params = params;
        let wet = if matches!(params.kind, BeatFxKind::Bypass) || !params.wet_mix.is_finite() {
            0.0
        } else {
            f64::from(params.wet_mix).clamp(0.0, 1.0)
        };
        let fb = if params.feedback.is_finite() {
            f64::from(params.feedback).clamp(0.0, 0.92)
        } else {
            0.45
        };
        self.wet_smoother.set_target(wet);
        self.feedback_smoother.set_target(fb);
    }

    pub fn reset(&mut self) {
        self.delay_l.fill(0.0);
        self.delay_r.fill(0.0);
        self.write_pos = 0;
        self.echo_lp_l = 0.0;
        self.echo_lp_r = 0.0;
        self.roll_capture_active = false;
        self.roll_read_offset = 0;
        self.phase_samples = 0.0;
        self.wet_smoother.reset(self.wet_smoother.target());
        self.feedback_smoother
            .reset(self.feedback_smoother.target());
        self.gate_env_smoother.reset(1.0);
        for c in &mut self.combs_l {
            c.reset();
        }
        for c in &mut self.combs_r {
            c.reset();
        }
        for a in &mut self.allpasses_l {
            a.reset();
        }
        for a in &mut self.allpasses_r {
            a.reset();
        }
    }

    fn beat_period_samples(&self, bpm: f32, division: f32) -> f64 {
        let safe_bpm = if bpm.is_finite() {
            f64::from(bpm).clamp(20.0, 300.0)
        } else {
            128.0
        };
        let safe_div = if division.is_finite() {
            f64::from(division).clamp(0.0625, 4.0)
        } else {
            0.5
        };
        (60.0 / safe_bpm) * safe_div * self.sample_rate_hz
    }

    #[inline]
    fn read_delay_linear(&self, delay_samples: f64) -> (f64, f64) {
        let d = delay_samples.clamp(1.0, (DELAY_LINE_CAPACITY - 2) as f64);
        let int_d = d.floor() as usize;
        let frac = d - (int_d as f64);
        let idx0 = self.write_pos.wrapping_sub(int_d) & DELAY_LINE_MASK;
        let idx1 = self.write_pos.wrapping_sub(int_d + 1) & DELAY_LINE_MASK;
        let l = self.delay_l[idx0] + (self.delay_l[idx1] - self.delay_l[idx0]) * frac;
        let r = self.delay_r[idx0] + (self.delay_r[idx1] - self.delay_r[idx0]) * frac;
        (flush_denormal(l), flush_denormal(r))
    }

    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let sl = if in_l.is_finite() {
            flush_denormal(in_l)
        } else {
            0.0
        };
        let sr = if in_r.is_finite() {
            flush_denormal(in_r)
        } else {
            0.0
        };

        let wet = self.wet_smoother.next();
        let fb = self.feedback_smoother.next();

        if matches!(self.params.kind, BeatFxKind::Bypass) && wet <= 1e-6 {
            self.delay_l[self.write_pos] = sl;
            self.delay_r[self.write_pos] = sr;
            self.write_pos = (self.write_pos + 1) & DELAY_LINE_MASK;
            return (sl, sr);
        }

        let period = self
            .beat_period_samples(self.params.bpm, self.params.beat_division)
            .clamp(32.0, (DELAY_LINE_CAPACITY - 4) as f64);
        self.phase_samples = (self.phase_samples + 1.0) % period;

        let (fx_l, fx_r) = match self.params.kind {
            BeatFxKind::Bypass => (sl, sr),
            BeatFxKind::BeatEcho => {
                let (dl, dr) = self.read_delay_linear(period);
                self.echo_lp_l = flush_denormal(self.echo_lp_l + 0.35 * (dl - self.echo_lp_l));
                self.echo_lp_r = flush_denormal(self.echo_lp_r + 0.35 * (dr - self.echo_lp_r));
                self.delay_l[self.write_pos] = flush_denormal(sl + self.echo_lp_l * fb);
                self.delay_r[self.write_pos] = flush_denormal(sr + self.echo_lp_r * fb);
                (sl + dl, sr + dr)
            }
            BeatFxKind::BeatRoll => {
                if !self.roll_capture_active {
                    self.delay_l[self.write_pos] = sl;
                    self.delay_r[self.write_pos] = sr;
                    (sl, sr)
                } else {
                    let len = self.roll_slice_len.max(64);
                    let read_idx = self
                        .write_pos
                        .wrapping_sub(len)
                        .wrapping_add(self.roll_read_offset)
                        & DELAY_LINE_MASK;
                    let rl = self.delay_l[read_idx];
                    let rr = self.delay_r[read_idx];
                    self.roll_read_offset += 1;
                    if self.roll_read_offset >= len {
                        self.roll_read_offset = 0;
                    }
                    (rl, rr)
                }
            }
            BeatFxKind::StutterGate => {
                self.delay_l[self.write_pos] = sl;
                self.delay_r[self.write_pos] = sr;
                let duty = 0.5;
                let gate_target = if self.phase_samples < period * duty {
                    1.0
                } else {
                    0.0
                };
                self.gate_env_smoother.set_target(gate_target);
                let g = self.gate_env_smoother.next();
                (flush_denormal(sl * g), flush_denormal(sr * g))
            }
            BeatFxKind::SyncFlanger => {
                let lfo = 0.5 * (1.0 - (TAU * self.phase_samples / period).cos());
                let min_d = 0.0005 * self.sample_rate_hz;
                let max_d = 0.0075 * self.sample_rate_hz;
                let delay = min_d + (max_d - min_d) * lfo;
                let (dl, dr) = self.read_delay_linear(delay);
                let fb_clamped = fb.min(0.75);
                self.delay_l[self.write_pos] = flush_denormal(sl + dl * fb_clamped);
                self.delay_r[self.write_pos] = flush_denormal(sr + dr * fb_clamped);
                (
                    flush_denormal(0.7 * (sl + dl)),
                    flush_denormal(0.7 * (sr + dr)),
                )
            }
            BeatFxKind::WashReverb => {
                self.delay_l[self.write_pos] = sl;
                self.delay_r[self.write_pos] = sr;
                let rev_fb = (0.72 + 0.22 * fb).clamp(0.5, 0.94);
                let damp = 0.35;
                let mono_in = 0.25 * (sl + sr);
                let mut sum_l = 0.0;
                let mut sum_r = 0.0;
                for c in &mut self.combs_l {
                    sum_l += c.process(mono_in, rev_fb, damp);
                }
                for c in &mut self.combs_r {
                    sum_r += c.process(mono_in, rev_fb, damp);
                }
                for a in &mut self.allpasses_l {
                    sum_l = a.process(sum_l);
                }
                for a in &mut self.allpasses_r {
                    sum_r = a.process(sum_r);
                }
                (flush_denormal(sum_l * 0.35), flush_denormal(sum_r * 0.35))
            }
        };

        if !matches!(self.params.kind, BeatFxKind::BeatRoll) || !self.roll_capture_active {
            self.write_pos = (self.write_pos + 1) & DELAY_LINE_MASK;
        }

        let out_l = flush_denormal(sl + (fx_l - sl) * wet);
        let out_r = flush_denormal(sr + (fx_r - sr) * wet);
        (out_l, out_r)
    }
}
