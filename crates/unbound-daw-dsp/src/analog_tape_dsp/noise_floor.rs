use std::f64::consts::TAU;

use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::config::{TapeHumFrequency, TapeSpeedIps};
use super::error::db_to_linear;

const HISS_SALT_L: u64 = 0x4849_5353_4C45_4654;
const HISS_SALT_R: u64 = 0x4849_5353_5249_4748;
const HUM_SALT: u64 = 0x4855_4D5F_5048_4153;
const PINK_NORM_GAIN: f64 = 0.24;

#[derive(Debug, Clone, Copy, Default)]
struct PinkHissChannel {
    b0: f64,
    b1: f64,
    b2: f64,
    hp_x_prev: f64,
    hp_y_prev: f64,
}

impl PinkHissChannel {
    fn reset(&mut self) {
        self.b0 = 0.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.hp_x_prev = 0.0;
        self.hp_y_prev = 0.0;
    }

    #[inline]
    fn next_sample(&mut self, white: f64) -> f64 {
        self.b0 = flush_denormal(0.99765 * self.b0 + white * 0.099_046_0);
        self.b1 = flush_denormal(0.96300 * self.b1 + white * 0.296_516_4);
        self.b2 = flush_denormal(0.57000 * self.b2 + white * 1.052_691_3);
        let pink = (self.b0 + self.b1 + self.b2 + white * 0.1848) * PINK_NORM_GAIN;
        let air = flush_denormal(pink - self.hp_x_prev + 0.82 * self.hp_y_prev);
        self.hp_x_prev = pink;
        self.hp_y_prev = air;
        flush_denormal(0.65 * pink + 0.35 * air)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TapeNoiseFloor {
    sample_rate_hz: f64,
    seed: RenderSeed,
    rng_l: DeterministicRng,
    rng_r: DeterministicRng,
    hiss_l: PinkHissChannel,
    hiss_r: PinkHissChannel,
    hiss_enabled: bool,
    hiss_gain: f64,
    hum_frequency: TapeHumFrequency,
    hum_gain: f64,
    hum_phase: f64,
}

impl TapeNoiseFloor {
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        speed: TapeSpeedIps,
        hiss_enabled: bool,
        hiss_level_db: f64,
        hum_frequency: TapeHumFrequency,
        hum_level_db: f64,
    ) -> Self {
        let mut floor = Self {
            sample_rate_hz: sample_rate_hz.max(1.0),
            seed,
            rng_l: DeterministicRng::derive(seed, HISS_SALT_L),
            rng_r: DeterministicRng::derive(seed, HISS_SALT_R),
            hiss_l: PinkHissChannel::default(),
            hiss_r: PinkHissChannel::default(),
            hiss_enabled,
            hiss_gain: db_to_linear(hiss_level_db + speed.hiss_speed_offset_db()),
            hum_frequency,
            hum_gain: db_to_linear(hum_level_db),
            hum_phase: 0.0,
        };
        floor.init_hum_phase();
        floor
    }

    pub fn update_params(
        &mut self,
        sample_rate_hz: f64,
        speed: TapeSpeedIps,
        hiss_enabled: bool,
        hiss_level_db: f64,
        hum_frequency: TapeHumFrequency,
        hum_level_db: f64,
    ) {
        self.sample_rate_hz = sample_rate_hz.max(1.0);
        self.hiss_enabled = hiss_enabled;
        self.hiss_gain = db_to_linear(hiss_level_db + speed.hiss_speed_offset_db());
        self.hum_frequency = hum_frequency;
        self.hum_gain = db_to_linear(hum_level_db);
    }

    pub fn reset(&mut self) {
        self.rng_l = DeterministicRng::derive(self.seed, HISS_SALT_L);
        self.rng_r = DeterministicRng::derive(self.seed, HISS_SALT_R);
        self.hiss_l.reset();
        self.hiss_r.reset();
        self.init_hum_phase();
    }

    fn init_hum_phase(&mut self) {
        let mut hum_rng = DeterministicRng::derive(self.seed, HUM_SALT);
        self.hum_phase = hum_rng.next_f64_unit() * TAU;
    }

    #[inline]
    pub fn next_frame(&mut self) -> (f64, f64) {
        let (mut nl, mut nr) = if self.hiss_enabled {
            let wl = self.rng_l.next_f64_bipolar();
            let wr = self.rng_r.next_f64_bipolar();
            (
                self.hiss_l.next_sample(wl) * self.hiss_gain,
                self.hiss_r.next_sample(wr) * self.hiss_gain,
            )
        } else {
            (0.0, 0.0)
        };

        if let Some(freq_hz) = self.hum_frequency.freq_hz() {
            let p = self.hum_phase;
            let hum = (p.sin() + 0.25 * (2.0 * p).sin() + 0.125 * (3.0 * p).sin()) * self.hum_gain;
            let next_p = p + TAU * freq_hz / self.sample_rate_hz;
            self.hum_phase = if next_p >= TAU { next_p - TAU } else { next_p };
            nl += hum;
            nr += hum;
        }

        (flush_denormal(nl), flush_denormal(nr))
    }
}
