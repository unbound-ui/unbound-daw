use crate::smoother::flush_denormal;
use crate::tape_console_dsp::hysteresis_ja::{TapeFormula, db_to_linear, sanitize_f64};
use crate::{DeterministicRng, RenderSeed};
use std::f64::consts::PI;

pub const WOW_DELAY_RING_LEN: usize = 1024;
const WOW_DELAY_RING_MASK: usize = WOW_DELAY_RING_LEN - 1;
pub const MIN_HEAD_GAP_UM: f64 = 1.5;
pub const MAX_HEAD_GAP_UM: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TapeSpeedIps {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    pub const fn head_bump_freq_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 55.0,
            Self::Ips15 => 85.0,
            Self::Ips30 => 130.0,
        }
    }

    pub const fn head_bump_base_gain_db(self) -> f64 {
        match self {
            Self::Ips7_5 => 2.8,
            Self::Ips15 => 2.2,
            Self::Ips30 => 1.5,
        }
    }

    pub const fn head_bump_base_q(self) -> f64 {
        match self {
            Self::Ips7_5 => 1.15,
            Self::Ips15 => 1.25,
            Self::Ips30 => 1.35,
        }
    }

    pub const fn head_gap_rolloff_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 13_500.0,
            Self::Ips15 => 17_500.0,
            Self::Ips30 => 21_000.0,
        }
    }

    pub const fn wow_depth_scale(self) -> f64 {
        match self {
            Self::Ips7_5 => 1.35,
            Self::Ips15 => 1.0,
            Self::Ips30 => 0.72,
        }
    }

    pub const fn noise_trim_db(self) -> f64 {
        match self {
            Self::Ips7_5 => -2.0,
            Self::Ips15 => 0.0,
            Self::Ips30 => 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TapeEqStandard {
    Nab,
    Ccir,
    Aes,
}

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

impl BiquadFilter {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    pub fn set_peaking(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let sr = sample_rate_hz.max(8_000.0);
        let f0 = freq_hz.clamp(20.0, sr * 0.45);
        let safe_q = q.clamp(0.25, 12.0);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f0 / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);

        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w0) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    pub fn set_low_pass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let sr = sample_rate_hz.max(8_000.0);
        let f0 = freq_hz.clamp(100.0, sr * 0.46);
        let safe_q = q.clamp(0.35, 4.0);
        let w0 = 2.0 * PI * f0 / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);

        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_high_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64) {
        let sr = sample_rate_hz.max(8_000.0);
        let f0 = freq_hz.clamp(200.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-12.0, 12.0) / 40.0);
        let w0 = 2.0 * PI * f0 / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * 2.0_f64.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.s1;
        self.s1 = flush_denormal(self.b1 * x - self.a1 * y + self.s2);
        self.s2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(y)
    }

    pub fn magnitude_linear(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz.clamp(1.0, sample_rate_hz * 0.499) / sample_rate_hz.max(8_000.0);
        let cw = w.cos();
        let sw = w.sin();
        let c2w = (2.0 * w).cos();
        let s2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cw + self.b2 * c2w;
        let num_im = -(self.b1 * sw + self.b2 * s2w);
        let den_re = 1.0 + self.a1 * cw + self.a2 * c2w;
        let den_im = -(self.a1 * sw + self.a2 * s2w);

        let num_mag2 = num_re * num_re + num_im * num_im;
        let den_mag2 = (den_re * den_re + den_im * den_im).max(1e-18);
        (num_mag2 / den_mag2).sqrt()
    }

    pub fn flush_state(&mut self) {
        self.s1 = flush_denormal(self.s1);
        self.s2 = flush_denormal(self.s2);
    }

    pub fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HeadBumpFilterChain {
    sample_rate_hz: f64,
    bump_filter: BiquadFilter,
    gap_loss_filter: BiquadFilter,
    eq_cal_filter: BiquadFilter,
}

impl HeadBumpFilterChain {
    pub fn new(
        sample_rate_hz: f64,
        speed: TapeSpeedIps,
        formula: TapeFormula,
        eq_standard: TapeEqStandard,
        head_gap_um: f64,
        head_bump_amount: f64,
    ) -> Self {
        let mut chain = Self {
            sample_rate_hz: sample_rate_hz.max(8_000.0),
            bump_filter: BiquadFilter::identity(),
            gap_loss_filter: BiquadFilter::identity(),
            eq_cal_filter: BiquadFilter::identity(),
        };
        chain.configure(speed, formula, eq_standard, head_gap_um, head_bump_amount);
        chain
    }

    pub fn configure(
        &mut self,
        speed: TapeSpeedIps,
        formula: TapeFormula,
        eq_standard: TapeEqStandard,
        head_gap_um: f64,
        head_bump_amount: f64,
    ) {
        let physics = formula.physics();
        let amount = sanitize_f64(head_bump_amount).clamp(0.0, 2.0);
        let gap = sanitize_f64(head_gap_um).clamp(MIN_HEAD_GAP_UM, MAX_HEAD_GAP_UM);

        let bump_freq = speed.head_bump_freq_hz();
        let bump_gain = (speed.head_bump_base_gain_db() + physics.head_bump_gain_trim_db) * amount;
        let bump_q = (speed.head_bump_base_q() + physics.head_bump_q_trim).clamp(0.5, 3.0);
        self.bump_filter
            .set_peaking(self.sample_rate_hz, bump_freq, bump_q, bump_gain);

        let gap_ratio = 3.0 / gap;
        let base_rolloff = speed
            .head_gap_rolloff_hz()
            .min(physics.high_freq_rolloff_hz);
        let effective_rolloff = (base_rolloff * gap_ratio.powf(0.35)).clamp(4_500.0, 23_000.0);
        self.gap_loss_filter
            .set_low_pass(self.sample_rate_hz, effective_rolloff, 0.707);

        let (cal_freq, cal_gain_db) = match eq_standard {
            TapeEqStandard::Nab => (3_180.0, 0.8),
            TapeEqStandard::Ccir => (4_500.0, -0.4),
            TapeEqStandard::Aes => (6_000.0, 0.35),
        };
        self.eq_cal_filter
            .set_high_shelf(self.sample_rate_hz, cal_freq, cal_gain_db);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let s1 = self.bump_filter.process_sample(input);
        let s2 = self.gap_loss_filter.process_sample(s1);
        self.eq_cal_filter.process_sample(s2)
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> f64 {
        let m1 = self
            .bump_filter
            .magnitude_linear(freq_hz, self.sample_rate_hz);
        let m2 = self
            .gap_loss_filter
            .magnitude_linear(freq_hz, self.sample_rate_hz);
        let m3 = self
            .eq_cal_filter
            .magnitude_linear(freq_hz, self.sample_rate_hz);
        let combined = (m1 * m2 * m3).max(1e-6);
        20.0 * combined.log10()
    }

    pub fn flush_state(&mut self) {
        self.bump_filter.flush_state();
        self.gap_loss_filter.flush_state();
        self.eq_cal_filter.flush_state();
    }

    pub fn reset(&mut self) {
        self.bump_filter.reset();
        self.gap_loss_filter.reset();
        self.eq_cal_filter.reset();
    }
}

#[inline]
pub fn hermite4_interpolate(y0: f64, y1: f64, y2: f64, y3: f64, frac: f64) -> f64 {
    let t = frac.clamp(0.0, 1.0);
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[derive(Debug, Clone)]
pub struct DeterministicWowFlutterDelay {
    sample_rate_hz: f64,
    seed: RenderSeed,
    channel_salt: u64,
    rng: DeterministicRng,
    ring: [f64; WOW_DELAY_RING_LEN],
    write_pos: usize,
    wow_phase: f64,
    flutter_phase: f64,
    wow_freq_hz: f64,
    flutter_freq_hz: f64,
    drift_state: f64,
    drift_alpha: f64,
    speed: TapeSpeedIps,
    wow_depth: f64,
    flutter_depth: f64,
}

impl DeterministicWowFlutterDelay {
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        channel_salt: u64,
        speed: TapeSpeedIps,
        wow_depth: f64,
        flutter_depth: f64,
    ) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let mut rng = DeterministicRng::derive(seed, channel_salt ^ 0x574F_5746_4C55_5431);
        let wow_freq_hz = 0.65 + rng.next_f64_unit() * 0.95;
        let flutter_freq_hz = 9.5 + rng.next_f64_unit() * 11.5;
        let wow_phase = rng.next_f64_unit() * 2.0 * PI;
        let flutter_phase = rng.next_f64_unit() * 2.0 * PI;
        let drift_alpha = (1.0 - (-2.0 * PI * 0.35 / sr).exp()).clamp(1e-6, 0.1);

        Self {
            sample_rate_hz: sr,
            seed,
            channel_salt,
            rng,
            ring: [0.0; WOW_DELAY_RING_LEN],
            write_pos: 0,
            wow_phase,
            flutter_phase,
            wow_freq_hz,
            flutter_freq_hz,
            drift_state: 0.0,
            drift_alpha,
            speed,
            wow_depth: sanitize_f64(wow_depth).clamp(0.0, 1.0),
            flutter_depth: sanitize_f64(flutter_depth).clamp(0.0, 1.0),
        }
    }

    pub fn set_params(&mut self, speed: TapeSpeedIps, wow_depth: f64, flutter_depth: f64) {
        self.speed = speed;
        self.wow_depth = sanitize_f64(wow_depth).clamp(0.0, 1.0);
        self.flutter_depth = sanitize_f64(flutter_depth).clamp(0.0, 1.0);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        self.ring[self.write_pos] = x;

        let wow_inc = 2.0 * PI * self.wow_freq_hz / self.sample_rate_hz;
        let flutter_inc = 2.0 * PI * self.flutter_freq_hz / self.sample_rate_hz;
        self.wow_phase += wow_inc;
        if self.wow_phase >= 2.0 * PI {
            self.wow_phase -= 2.0 * PI;
        }
        self.flutter_phase += flutter_inc;
        if self.flutter_phase >= 2.0 * PI {
            self.flutter_phase -= 2.0 * PI;
        }

        let white = self.rng.next_f64_bipolar();
        self.drift_state =
            flush_denormal(self.drift_state + self.drift_alpha * (white - self.drift_state));

        let scale = self.speed.wow_depth_scale();
        let wow_ms =
            2.4 * self.wow_depth * scale * (self.wow_phase.sin() + 0.35 * self.drift_state);
        let flutter_ms = 0.28 * self.flutter_depth * scale * self.flutter_phase.sin();
        let base_delay_ms = 4.5;
        let delay_samples = ((base_delay_ms + wow_ms + flutter_ms) * 0.001 * self.sample_rate_hz)
            .clamp(2.0, (WOW_DELAY_RING_LEN - 4) as f64);

        let int_delay = delay_samples.floor() as usize;
        let frac = delay_samples - (int_delay as f64);

        let idx1 = self.write_pos.wrapping_sub(int_delay) & WOW_DELAY_RING_MASK;
        let idx0 = idx1.wrapping_add(1) & WOW_DELAY_RING_MASK;
        let idx2 = idx1.wrapping_sub(1) & WOW_DELAY_RING_MASK;
        let idx3 = idx1.wrapping_sub(2) & WOW_DELAY_RING_MASK;

        let out = hermite4_interpolate(
            self.ring[idx0],
            self.ring[idx1],
            self.ring[idx2],
            self.ring[idx3],
            frac,
        );

        self.write_pos = (self.write_pos + 1) & WOW_DELAY_RING_MASK;
        flush_denormal(out)
    }

    pub fn flush_state(&mut self) {
        self.drift_state = flush_denormal(self.drift_state);
        for v in &mut self.ring {
            *v = flush_denormal(*v);
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new(
            self.sample_rate_hz,
            self.seed,
            self.channel_salt,
            self.speed,
            self.wow_depth,
            self.flutter_depth,
        );
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TapeNoiseGenerator {
    seed: RenderSeed,
    channel_salt: u64,
    rng: DeterministicRng,
    pink_state: f64,
    pink_alpha: f64,
    base_level_linear: f64,
}

impl TapeNoiseGenerator {
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        channel_salt: u64,
        formula: TapeFormula,
        speed: TapeSpeedIps,
    ) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let rng = DeterministicRng::derive(seed, channel_salt ^ 0x4E4F_4953_455F_3732);
        let mut noise_gen = Self {
            seed,
            channel_salt,
            rng,
            pink_state: 0.0,
            pink_alpha: (1.0 - (-2.0 * PI * 3_500.0 / sr).exp()).clamp(1e-4, 0.99),
            base_level_linear: 0.0,
        };
        noise_gen.configure(formula, speed);
        noise_gen
    }

    pub fn configure(&mut self, formula: TapeFormula, speed: TapeSpeedIps) {
        let db = formula.physics().noise_floor_dbfs + speed.noise_trim_db();
        self.base_level_linear = db_to_linear(db);
    }

    #[inline]
    pub fn next_sample(&mut self, amount: f64) -> f64 {
        let white = self.rng.next_f64_bipolar();
        self.pink_state =
            flush_denormal(self.pink_state + self.pink_alpha * (white - self.pink_state));
        let shaped = 0.65 * self.pink_state + 0.35 * white;
        let gain = self.base_level_linear * sanitize_f64(amount).clamp(0.0, 1.0);
        flush_denormal(shaped * gain)
    }

    pub fn flush_state(&mut self) {
        self.pink_state = flush_denormal(self.pink_state);
    }

    pub fn reset(&mut self) {
        self.rng = DeterministicRng::derive(self.seed, self.channel_salt ^ 0x4E4F_4953_455F_3732);
        self.pink_state = 0.0;
    }
}
