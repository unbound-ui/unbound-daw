use std::f64::consts::PI;

use crate::binaural_hrtf_dsp::error::{BinauralHrtfError, sanitize_sample, validate_sample_rate};
use crate::smoother::flush_denormal;

pub const DEFAULT_HEAD_RADIUS_M: f64 = 0.0875;
pub const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const ITD_DELAY_CAPACITY: usize = 256;
const ITD_DELAY_MASK: usize = ITD_DELAY_CAPACITY - 1;
const BASE_DELAY_SAMPLES: f64 = 4.0;
const SHADOW_ALPHA_MIN: f64 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalyticHrtfConfig {
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub pinna_strength: f64,
    pub externalization: f64,
    pub room_absorption: f64,
    pub smoothing_tau_ms: f64,
}

impl Default for AnalyticHrtfConfig {
    fn default() -> Self {
        Self {
            head_radius_m: DEFAULT_HEAD_RADIUS_M,
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            pinna_strength: 1.0,
            externalization: 0.35,
            room_absorption: 0.55,
            smoothing_tau_ms: 10.0,
        }
    }
}

impl AnalyticHrtfConfig {
    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        if !self.head_radius_m.is_finite() || !(0.05..=0.14).contains(&self.head_radius_m) {
            return Err(BinauralHrtfError::InvalidHeadRadius {
                value: self.head_radius_m,
            });
        }
        if !self.speed_of_sound_mps.is_finite()
            || !(300.0..=380.0).contains(&self.speed_of_sound_mps)
        {
            return Err(BinauralHrtfError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if !self.pinna_strength.is_finite() || !(0.0..=1.5).contains(&self.pinna_strength) {
            return Err(BinauralHrtfError::InvalidPinnaStrength {
                value: self.pinna_strength,
            });
        }
        if !self.externalization.is_finite() || !(0.0..=1.0).contains(&self.externalization) {
            return Err(BinauralHrtfError::InvalidExternalization {
                value: self.externalization,
            });
        }
        if !self.room_absorption.is_finite() || !(0.1..=0.95).contains(&self.room_absorption) {
            return Err(BinauralHrtfError::InvalidRoomAbsorption {
                value: self.room_absorption,
            });
        }
        if !self.smoothing_tau_ms.is_finite() || !(0.1..=250.0).contains(&self.smoothing_tau_ms) {
            return Err(BinauralHrtfError::InvalidSmoothingTauMs {
                value: self.smoothing_tau_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl Default for SpatialDirection {
    fn default() -> Self {
        Self {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_m: 2.0,
        }
    }
}

impl SpatialDirection {
    pub const fn new(azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            distance_m,
        }
    }

    pub fn validate(&self) -> Result<(), BinauralHrtfError> {
        if !self.azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&self.azimuth_deg) {
            return Err(BinauralHrtfError::InvalidAzimuthDeg {
                value: self.azimuth_deg,
            });
        }
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(BinauralHrtfError::InvalidElevationDeg {
                value: self.elevation_deg,
            });
        }
        if !self.distance_m.is_finite() || !(0.25..=30.0).contains(&self.distance_m) {
            return Err(BinauralHrtfError::InvalidDistanceM {
                value: self.distance_m,
            });
        }
        Ok(())
    }

    pub fn distance_gain(&self) -> f64 {
        let d = self.distance_m.clamp(0.25, 30.0);
        (1.0 / (0.5 + 0.5 * d)).clamp(0.1, 1.2)
    }
}

#[inline]
pub fn woodworth_itd_seconds(direction: SpatialDirection, config: &AnalyticHrtfConfig) -> f64 {
    let theta = direction.azimuth_deg.to_radians();
    let phi = direction.elevation_deg.to_radians();
    let sin_alpha = (phi.cos() * theta.sin()).clamp(-1.0, 1.0);
    let alpha = sin_alpha.asin();
    (config.head_radius_m / config.speed_of_sound_mps) * (sin_alpha + alpha)
}

#[inline]
pub fn woodworth_itd_us(direction: SpatialDirection, config: &AnalyticHrtfConfig) -> f64 {
    woodworth_itd_seconds(direction, config) * 1_000_000.0
}

#[inline]
pub fn pinna_notch_n1_hz(elevation_deg: f64, sample_rate_hz: f64) -> f64 {
    let phi = elevation_deg.clamp(-45.0, 90.0);
    let freq = 6_200.0 + 2_400.0 * ((phi + 45.0) / 135.0);
    freq.clamp(4_000.0, (sample_rate_hz * 0.45).max(4_100.0))
}

#[derive(Debug, Clone)]
pub struct LagrangeDelayLine {
    buffer: [f64; ITD_DELAY_CAPACITY],
    write_pos: usize,
}

impl Default for LagrangeDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl LagrangeDelayLine {
    pub const fn new() -> Self {
        Self {
            buffer: [0.0; ITD_DELAY_CAPACITY],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub fn push_and_read(&mut self, input: f64, delay_samples: f64) -> f64 {
        let x = flush_denormal(sanitize_sample(input));
        self.buffer[self.write_pos] = x;

        let max_delay = (ITD_DELAY_CAPACITY - 4) as f64;
        let clamped = delay_samples.clamp(1.0, max_delay);
        let d_int = clamped.floor() as usize;
        let u = clamped - clamped.floor();

        let i_m1 = self.write_pos.wrapping_sub(d_int.saturating_sub(1)) & ITD_DELAY_MASK;
        let i_0 = self.write_pos.wrapping_sub(d_int) & ITD_DELAY_MASK;
        let i_1 = self.write_pos.wrapping_sub(d_int + 1) & ITD_DELAY_MASK;
        let i_2 = self.write_pos.wrapping_sub(d_int + 2) & ITD_DELAY_MASK;

        let c_m1 = -u * (u - 1.0) * (u - 2.0) * (1.0 / 6.0);
        let c_0 = (u + 1.0) * (u - 1.0) * (u - 2.0) * 0.5;
        let c_1 = -(u + 1.0) * u * (u - 2.0) * 0.5;
        let c_2 = (u + 1.0) * u * (u - 1.0) * (1.0 / 6.0);

        let y = c_m1 * self.buffer[i_m1]
            + c_0 * self.buffer[i_0]
            + c_1 * self.buffer[i_1]
            + c_2 * self.buffer[i_2];

        self.write_pos = (self.write_pos + 1) & ITD_DELAY_MASK;
        flush_denormal(sanitize_sample(y))
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleShadowFilter {
    b0: f64,
    b1: f64,
    a1: f64,
    x1: f64,
    y1: f64,
}

impl OnePoleShadowFilter {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn update(&mut self, cos_ear_angle: f64, sample_rate_hz: f64, config: &AnalyticHrtfConfig) {
        let omega_0 = config.speed_of_sound_mps / config.head_radius_m;
        let alpha_ear = (1.0 + SHADOW_ALPHA_MIN * 0.5)
            + (1.0 - SHADOW_ALPHA_MIN * 0.5) * cos_ear_angle.clamp(-1.0, 1.0);
        let k = (2.0 * sample_rate_hz) / omega_0;
        let inv_den = 1.0 / (k + 1.0);
        self.b0 = (alpha_ear * k + 1.0) * inv_den;
        self.b1 = (1.0 - alpha_ear * k) * inv_den;
        self.a1 = (1.0 - k) * inv_den;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = self.b0 * x + self.b1 * self.x1 - self.a1 * self.y1;
        self.x1 = flush_denormal(x);
        self.y1 = flush_denormal(sanitize_sample(y));
        self.y1
    }

    fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let num_re = self.b0 + self.b1 * c1;
        let num_im = self.b1 * s1;
        let den_re = 1.0 + self.a1 * c1;
        let den_im = self.a1 * s1;
        let denom = den_re * den_re + den_im * den_im;
        if denom <= 1e-24 {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / denom,
            (num_im * den_re - num_re * den_im) / denom,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct PinnaBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl PinnaBiquad {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_peaking(&mut self, freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) {
        let fc = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.25);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(sanitize_sample(y))
    }

    fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let denom = den_re * den_re + den_im * den_im;
        if denom <= 1e-24 {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / denom,
            (num_im * den_re - num_re * den_im) / denom,
        )
    }
}

#[inline]
fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[derive(Debug, Clone)]
pub struct AnalyticHrtfChannel {
    sample_rate_hz: f64,
    config: AnalyticHrtfConfig,
    direction: SpatialDirection,
    delay_l: LagrangeDelayLine,
    delay_r: LagrangeDelayLine,
    delay_samples_l: f64,
    delay_samples_r: f64,
    shadow_l: OnePoleShadowFilter,
    shadow_r: OnePoleShadowFilter,
    pinna_l: [PinnaBiquad; 3],
    pinna_r: [PinnaBiquad; 3],
    distance_gain: f64,
}

impl AnalyticHrtfChannel {
    pub fn new(
        sample_rate_hz: f64,
        config: AnalyticHrtfConfig,
        direction: SpatialDirection,
    ) -> Result<Self, BinauralHrtfError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        direction.validate()?;
        let mut ch = Self {
            sample_rate_hz: sr,
            config,
            direction,
            delay_l: LagrangeDelayLine::new(),
            delay_r: LagrangeDelayLine::new(),
            delay_samples_l: BASE_DELAY_SAMPLES,
            delay_samples_r: BASE_DELAY_SAMPLES,
            shadow_l: OnePoleShadowFilter::identity(),
            shadow_r: OnePoleShadowFilter::identity(),
            pinna_l: [PinnaBiquad::identity(); 3],
            pinna_r: [PinnaBiquad::identity(); 3],
            distance_gain: 1.0,
        };
        ch.recompute_filters();
        Ok(ch)
    }

    pub fn set_direction(&mut self, direction: SpatialDirection) -> Result<(), BinauralHrtfError> {
        direction.validate()?;
        if self.direction != direction {
            self.direction = direction;
            self.recompute_filters();
        }
        Ok(())
    }

    pub fn set_config(&mut self, config: AnalyticHrtfConfig) -> Result<(), BinauralHrtfError> {
        config.validate()?;
        self.config = config;
        self.recompute_filters();
        Ok(())
    }

    pub fn direction(&self) -> SpatialDirection {
        self.direction
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.shadow_l.reset();
        self.shadow_r.reset();
        for bq in &mut self.pinna_l {
            bq.reset();
        }
        for bq in &mut self.pinna_r {
            bq.reset();
        }
    }

    fn recompute_filters(&mut self) {
        let itd_sec = woodworth_itd_seconds(self.direction, &self.config);
        let itd_samples = itd_sec * self.sample_rate_hz;
        if itd_samples >= 0.0 {
            self.delay_samples_l = BASE_DELAY_SAMPLES;
            self.delay_samples_r = BASE_DELAY_SAMPLES + itd_samples;
        } else {
            self.delay_samples_l = BASE_DELAY_SAMPLES - itd_samples;
            self.delay_samples_r = BASE_DELAY_SAMPLES;
        }

        let theta = self.direction.azimuth_deg.to_radians();
        let phi = self.direction.elevation_deg.to_radians();
        let lateral = phi.cos() * theta.sin();

        self.shadow_l
            .update(lateral, self.sample_rate_hz, &self.config);
        self.shadow_r
            .update(-lateral, self.sample_rate_hz, &self.config);

        let strength = self.config.pinna_strength;
        let concha_freq = 4_000.0_f64.min(self.sample_rate_hz * 0.45);
        let n1_freq = pinna_notch_n1_hz(self.direction.elevation_deg, self.sample_rate_hz);
        let n2_freq = 8_500.0_f64.min(self.sample_rate_hz * 0.45);
        let rear_weight = (-theta.cos()).max(0.0);

        let concha_db = 3.5 * strength;
        let n1_db = -8.5 * strength;
        let n2_db = -5.5 * rear_weight * strength;

        for bq_pair in [&mut self.pinna_l, &mut self.pinna_r] {
            bq_pair[0].set_peaking(concha_freq, 2.2, concha_db, self.sample_rate_hz);
            bq_pair[1].set_peaking(n1_freq, 4.0, n1_db, self.sample_rate_hz);
            bq_pair[2].set_peaking(n2_freq, 3.5, n2_db, self.sample_rate_hz);
        }

        self.distance_gain = self.direction.distance_gain();
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let x = sanitize_sample(input) * self.distance_gain;
        let dl = self.delay_l.push_and_read(x, self.delay_samples_l);
        let dr = self.delay_r.push_and_read(x, self.delay_samples_r);

        let mut l = self.shadow_l.process(dl);
        let mut r = self.shadow_r.process(dr);

        for bq in &mut self.pinna_l {
            l = bq.process(l);
        }
        for bq in &mut self.pinna_r {
            r = bq.process(r);
        }

        (flush_denormal(l), flush_denormal(r))
    }

    pub fn ear_magnitude_db(&self, freq_hz: f64, is_left: bool) -> f64 {
        let shadow = if is_left {
            &self.shadow_l
        } else {
            &self.shadow_r
        };
        let pinna = if is_left {
            &self.pinna_l
        } else {
            &self.pinna_r
        };
        let mut h = shadow.complex_response(freq_hz, self.sample_rate_hz);
        for bq in pinna {
            h = complex_mul(h, bq.complex_response(freq_hz, self.sample_rate_hz));
        }
        let mag = (h.0 * h.0 + h.1 * h.1).sqrt().max(1e-12);
        20.0 * mag.log10()
    }

    pub fn ild_db_at(&self, freq_hz: f64) -> f64 {
        self.ear_magnitude_db(freq_hz, true) - self.ear_magnitude_db(freq_hz, false)
    }

    pub fn current_itd_us(&self) -> f64 {
        woodworth_itd_us(self.direction, &self.config)
    }

    pub fn current_pinna_notch_hz(&self) -> f64 {
        pinna_notch_n1_hz(self.direction.elevation_deg, self.sample_rate_hz)
    }
}
