use std::f64::consts::PI;

use unbound_daw_core::timebase::SampleRate;

const LOW_CROSSOVER_HZ: f64 = 200.0;
const HIGH_CROSSOVER_HZ: f64 = 4000.0;

const SUB_BASS_CUTOFF_HZ: f64 = 60.0;
const BASS_CUTOFF_HZ: f64 = 250.0;
const LOW_MID_CUTOFF_HZ: f64 = 1_000.0;
const HIGH_MID_CUTOFF_HZ: f64 = 4_000.0;
const PRESENCE_CUTOFF_HZ: f64 = 8_000.0;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub(super) fn new(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(super) fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }

    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let k = (PI * clamped / sample_rate_hz).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::new(k2, 2.0 * k2, k2, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let k = (PI * clamped / sample_rate_hz).tan();
        let k2 = k * k;
        let sqrt2 = std::f64::consts::SQRT_2;
        let a0 = 1.0 + sqrt2 * k + k2;
        Self::new(1.0, -2.0, 1.0, a0, 2.0 * (k2 - 1.0), 1.0 - sqrt2 * k + k2)
    }

    fn high_shelf_bs1770(sample_rate_hz: f64) -> Self {
        let db_gain = 3.999_843_853_973_347;
        let f0 = 1_681.974_450_955_533_f64.min(sample_rate_hz * 0.45);
        let q = 0.707_175_236_955_419_6;
        let k = (PI * f0 / sample_rate_hz).tan();
        let vh = 10.0_f64.powf(db_gain / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let b0 = vh + vb * k / q + k2;
        let b1 = 2.0 * (k2 - vh);
        let b2 = vh - vb * k / q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / q + k2;
        Self::new(b0, b1, b2, a0, a1, a2)
    }

    fn rlb_highpass_bs1770(sample_rate_hz: f64) -> Self {
        let f0 = 38.135_470_876_024_44_f64.min(sample_rate_hz * 0.45);
        let q = 0.500_327_037_323_877_3;
        let k = (PI * f0 / sample_rate_hz).tan();
        let k2 = k * k;
        let a0 = 1.0 + k / q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / q + k2;
        Self::new(1.0, -2.0, 1.0, a0, a1, a2)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThreeBandCrossover {
    low_stage_a: Biquad,
    low_stage_b: Biquad,
    mid_hp: Biquad,
    mid_lp: Biquad,
    high_stage_a: Biquad,
    high_stage_b: Biquad,
}

impl ThreeBandCrossover {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            low_stage_a: Biquad::butterworth_lowpass(LOW_CROSSOVER_HZ, sr),
            low_stage_b: Biquad::butterworth_lowpass(LOW_CROSSOVER_HZ, sr),
            mid_hp: Biquad::butterworth_highpass(LOW_CROSSOVER_HZ, sr),
            mid_lp: Biquad::butterworth_lowpass(HIGH_CROSSOVER_HZ, sr),
            high_stage_a: Biquad::butterworth_highpass(HIGH_CROSSOVER_HZ, sr),
            high_stage_b: Biquad::butterworth_highpass(HIGH_CROSSOVER_HZ, sr),
        }
    }

    pub fn process_mono(&mut self, sample: f64) -> (f64, f64, f64) {
        let low = self.low_stage_b.process(self.low_stage_a.process(sample));
        let mid = self.mid_lp.process(self.mid_hp.process(sample));
        let high = self.high_stage_b.process(self.high_stage_a.process(sample));
        (low, mid, high)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SixBandCrossover {
    sub_lp_a: Biquad,
    sub_lp_b: Biquad,
    bass_hp: Biquad,
    bass_lp: Biquad,
    low_mid_hp: Biquad,
    low_mid_lp: Biquad,
    high_mid_hp: Biquad,
    high_mid_lp: Biquad,
    presence_hp: Biquad,
    presence_lp: Biquad,
    brilliance_hp_a: Biquad,
    brilliance_hp_b: Biquad,
}

impl SixBandCrossover {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            sub_lp_a: Biquad::butterworth_lowpass(SUB_BASS_CUTOFF_HZ, sr),
            sub_lp_b: Biquad::butterworth_lowpass(SUB_BASS_CUTOFF_HZ, sr),
            bass_hp: Biquad::butterworth_highpass(SUB_BASS_CUTOFF_HZ, sr),
            bass_lp: Biquad::butterworth_lowpass(BASS_CUTOFF_HZ, sr),
            low_mid_hp: Biquad::butterworth_highpass(BASS_CUTOFF_HZ, sr),
            low_mid_lp: Biquad::butterworth_lowpass(LOW_MID_CUTOFF_HZ, sr),
            high_mid_hp: Biquad::butterworth_highpass(LOW_MID_CUTOFF_HZ, sr),
            high_mid_lp: Biquad::butterworth_lowpass(HIGH_MID_CUTOFF_HZ, sr),
            presence_hp: Biquad::butterworth_highpass(HIGH_MID_CUTOFF_HZ, sr),
            presence_lp: Biquad::butterworth_lowpass(PRESENCE_CUTOFF_HZ, sr),
            brilliance_hp_a: Biquad::butterworth_highpass(PRESENCE_CUTOFF_HZ, sr),
            brilliance_hp_b: Biquad::butterworth_highpass(PRESENCE_CUTOFF_HZ, sr),
        }
    }

    pub fn process_mono(&mut self, sample: f64) -> [f64; 6] {
        let sub = self.sub_lp_b.process(self.sub_lp_a.process(sample));
        let bass = self.bass_lp.process(self.bass_hp.process(sample));
        let low_mid = self.low_mid_lp.process(self.low_mid_hp.process(sample));
        let high_mid = self.high_mid_lp.process(self.high_mid_hp.process(sample));
        let presence = self.presence_lp.process(self.presence_hp.process(sample));
        let brilliance = self
            .brilliance_hp_b
            .process(self.brilliance_hp_a.process(sample));
        [sub, bass, low_mid, high_mid, presence, brilliance]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct KWeightingFilter {
    shelf: Biquad,
    highpass: Biquad,
}

impl KWeightingFilter {
    pub fn new(sample_rate: SampleRate) -> Self {
        let sr = f64::from(sample_rate.get());
        Self {
            shelf: Biquad::high_shelf_bs1770(sr),
            highpass: Biquad::rlb_highpass_bs1770(sr),
        }
    }

    pub fn process(&mut self, sample: f64) -> f64 {
        self.highpass.process(self.shelf.process(sample))
    }
}

#[derive(Debug, Clone)]
pub(super) struct TruePeakDetector {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl TruePeakDetector {
    pub(super) fn new() -> Self {
        let mut proto = [0.0_f64; TRUE_PEAK_PROTO_LEN];
        let center = (TRUE_PEAK_PROTO_LEN as f64 - 1.0) * 0.5;
        let denom = (TRUE_PEAK_PROTO_LEN - 1) as f64;
        for (k, slot) in proto.iter_mut().enumerate() {
            let x = (k as f64) - center;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let arg = PI * 0.25 * x;
                arg.sin() / arg
            };
            let w = 0.42 - 0.5 * (2.0 * PI * (k as f64) / denom).cos()
                + 0.08 * (4.0 * PI * (k as f64) / denom).cos();
            *slot = sinc * w;
        }

        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for p in 0..TRUE_PEAK_PHASES {
            let mut sum = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                phases[p][j] = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in &mut phases[p] {
                    *coeff /= sum;
                }
            }
        }

        Self {
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    pub(super) fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        self.history_l[self.write_idx] = left;
        self.history_r[self.write_idx] = right;

        let mut peak = left.abs().max(right.abs());
        for p in 0..TRUE_PEAK_PHASES {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                let coeff = self.phases[p][j];
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
            }
            peak = peak.max(acc_l.abs()).max(acc_r.abs());
        }

        self.write_idx += 1;
        if self.write_idx >= TRUE_PEAK_TAPS_PER_PHASE {
            self.write_idx = 0;
        }
        peak
    }
}
