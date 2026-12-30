use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::allpass_comp::{AllpassCompConfig, AllpassCompensator};
use super::{
    DEFAULT_SMOOTHING_TAU_MS, HeadphoneCrossfeedError, db_to_linear_f64, exp_smoothing_alpha,
    sanitize_f32, sanitize_f64, validate_sample_rate,
};

pub const ITD_DELAY_RING_CAPACITY: usize = 128;
pub const MIN_ITD_US: f32 = 150.0;
pub const MAX_ITD_US: f32 = 450.0;
pub const DEFAULT_ITD_US: f32 = 280.0;
pub const MIN_SHADOW_HZ: f32 = 650.0;
pub const MAX_SHADOW_HZ: f32 = 900.0;
pub const DEFAULT_SHADOW_HZ: f32 = 700.0;
pub const MIN_FEED_LEVEL_DB: f32 = -18.0;
pub const MAX_FEED_LEVEL_DB: f32 = -3.0;
pub const DEFAULT_FEED_LEVEL_DB: f32 = -6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CrossfeedPreset {
    Off,
    LightNearfield,
    StandardStudio,
    WideNatural,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrossfeedConfig {
    pub enabled: bool,
    pub amount: f32,
    pub itd_us: f32,
    pub shadow_hz: f32,
    pub feed_level_db: f32,
    pub allpass_comp: AllpassCompConfig,
}

impl Default for CrossfeedConfig {
    fn default() -> Self {
        Self::from_preset(CrossfeedPreset::StandardStudio)
    }
}

impl CrossfeedConfig {
    pub fn from_preset(preset: CrossfeedPreset) -> Self {
        match preset {
            CrossfeedPreset::Off => Self {
                enabled: false,
                amount: 0.0,
                itd_us: DEFAULT_ITD_US,
                shadow_hz: DEFAULT_SHADOW_HZ,
                feed_level_db: DEFAULT_FEED_LEVEL_DB,
                allpass_comp: AllpassCompConfig {
                    enabled: false,
                    ..AllpassCompConfig::default()
                },
            },
            CrossfeedPreset::LightNearfield => Self {
                enabled: true,
                amount: 1.0,
                itd_us: 200.0,
                shadow_hz: 750.0,
                feed_level_db: -9.0,
                allpass_comp: AllpassCompConfig {
                    enabled: true,
                    center_hz: 1_650.0,
                    q: 0.58,
                },
            },
            CrossfeedPreset::StandardStudio => Self {
                enabled: true,
                amount: 1.0,
                itd_us: 280.0,
                shadow_hz: 700.0,
                feed_level_db: -6.0,
                allpass_comp: AllpassCompConfig {
                    enabled: true,
                    center_hz: 1_350.0,
                    q: 0.58,
                },
            },
            CrossfeedPreset::WideNatural => Self {
                enabled: true,
                amount: 1.0,
                itd_us: 360.0,
                shadow_hz: 650.0,
                feed_level_db: -4.5,
                allpass_comp: AllpassCompConfig {
                    enabled: true,
                    center_hz: 1_150.0,
                    q: 0.58,
                },
            },
        }
    }

    pub fn sanitized(self) -> Self {
        let amount = if self.amount.is_finite() {
            self.amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let itd_us = if self.itd_us.is_finite() {
            self.itd_us.clamp(MIN_ITD_US, MAX_ITD_US)
        } else {
            DEFAULT_ITD_US
        };
        let shadow_hz = if self.shadow_hz.is_finite() {
            self.shadow_hz.clamp(MIN_SHADOW_HZ, MAX_SHADOW_HZ)
        } else {
            DEFAULT_SHADOW_HZ
        };
        let feed_level_db = if self.feed_level_db.is_finite() {
            self.feed_level_db
                .clamp(MIN_FEED_LEVEL_DB, MAX_FEED_LEVEL_DB)
        } else {
            DEFAULT_FEED_LEVEL_DB
        };
        Self {
            enabled: self.enabled,
            amount,
            itd_us,
            shadow_hz,
            feed_level_db,
            allpass_comp: self.allpass_comp,
        }
    }

    pub fn effective_feed_ratio(self) -> f64 {
        let cfg = self.sanitized();
        if !cfg.enabled || cfg.amount <= 0.0 {
            0.0
        } else {
            f64::from(cfg.amount) * db_to_linear_f64(f64::from(cfg.feed_level_db))
        }
    }
}

#[inline]
pub(crate) fn shadow_one_pole_alpha(shadow_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped_hz = shadow_hz.clamp(
        f64::from(MIN_SHADOW_HZ),
        f64::from(MAX_SHADOW_HZ).min(sample_rate_hz * 0.45),
    );
    (1.0 - (-2.0 * PI * clamped_hz / sample_rate_hz).exp()).clamp(1e-6, 0.999_999)
}

#[inline]
pub(crate) fn thiran_delay_params(itd_us: f64, sample_rate_hz: f64) -> (usize, f64) {
    let max_delay = (ITD_DELAY_RING_CAPACITY - 4) as f64;
    let total_samples = (itd_us * 1e-6 * sample_rate_hz).clamp(0.2, max_delay);
    let int_delay = (total_samples - 0.1).floor().max(0.0) as usize;
    let frac = (total_samples - int_delay as f64).clamp(0.1, 1.1);
    let eta = (1.0 - frac) / (1.0 + frac);
    (int_delay, eta)
}

#[derive(Debug, Clone)]
struct ThiranDelayLine {
    buffer: [f32; ITD_DELAY_RING_CAPACITY],
    write_index: usize,
    prev_in: f64,
    prev_out: f64,
}

impl ThiranDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; ITD_DELAY_RING_CAPACITY],
            write_index: 0,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, int_delay: usize, eta: f64) -> f64 {
        let clean = sanitize_f32(input as f32);
        self.buffer[self.write_index] = clean;
        let read_index =
            (self.write_index + ITD_DELAY_RING_CAPACITY - int_delay) % ITD_DELAY_RING_CAPACITY;
        let delayed = f64::from(self.buffer[read_index]);
        self.write_index = (self.write_index + 1) % ITD_DELAY_RING_CAPACITY;
        let out = sanitize_f64(eta * delayed + self.prev_in - eta * self.prev_out);
        self.prev_in = delayed;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
struct HeadShadowOnePole {
    lp_state: f64,
}

impl HeadShadowOnePole {
    const fn new() -> Self {
        Self { lp_state: 0.0 }
    }

    fn reset(&mut self) {
        self.lp_state = 0.0;
    }

    #[inline]
    fn process_lp_hp(&mut self, input: f64, alpha: f64) -> (f64, f64) {
        let x = sanitize_f64(input);
        self.lp_state = sanitize_f64(self.lp_state + alpha * (x - self.lp_state));
        let lp = self.lp_state;
        let hp = sanitize_f64(x - lp);
        (lp, hp)
    }
}

#[derive(Debug, Clone)]
struct ScalarSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl ScalarSmoother {
    fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe = sanitize_f64(initial);
        Self {
            current: safe,
            target: safe,
            alpha: exp_smoothing_alpha(tau_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64) {
        if target.is_finite() {
            self.target = target;
        }
    }

    fn snap(&mut self, value: f64) {
        let safe = sanitize_f64(value);
        self.current = safe;
        self.target = safe;
    }

    #[inline]
    fn next_value(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() <= 1e-9 {
            self.current = self.target;
        } else {
            self.current = sanitize_f64(self.current + diff * self.alpha);
        }
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct BauerMeierCrossfeed {
    sample_rate_hz: f64,
    config: CrossfeedConfig,
    delay_left: ThiranDelayLine,
    delay_right: ThiranDelayLine,
    shadow_left: HeadShadowOnePole,
    shadow_right: HeadShadowOnePole,
    direct_split_left: HeadShadowOnePole,
    direct_split_right: HeadShadowOnePole,
    allpass_left: AllpassCompensator,
    allpass_right: AllpassCompensator,
    feed_ratio_smoother: ScalarSmoother,
    itd_us_smoother: ScalarSmoother,
    shadow_hz_smoother: ScalarSmoother,
}

impl BauerMeierCrossfeed {
    pub fn new(
        sample_rate_hz: f64,
        config: CrossfeedConfig,
    ) -> Result<Self, HeadphoneCrossfeedError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let cfg = config.sanitized();
        let feed_ratio = cfg.effective_feed_ratio();
        Ok(Self {
            sample_rate_hz: sr,
            config: cfg,
            delay_left: ThiranDelayLine::new(),
            delay_right: ThiranDelayLine::new(),
            shadow_left: HeadShadowOnePole::new(),
            shadow_right: HeadShadowOnePole::new(),
            direct_split_left: HeadShadowOnePole::new(),
            direct_split_right: HeadShadowOnePole::new(),
            allpass_left: AllpassCompensator::new(cfg.allpass_comp, sr),
            allpass_right: AllpassCompensator::new(cfg.allpass_comp, sr),
            feed_ratio_smoother: ScalarSmoother::new(feed_ratio, DEFAULT_SMOOTHING_TAU_MS, sr),
            itd_us_smoother: ScalarSmoother::new(
                f64::from(cfg.itd_us),
                DEFAULT_SMOOTHING_TAU_MS,
                sr,
            ),
            shadow_hz_smoother: ScalarSmoother::new(
                f64::from(cfg.shadow_hz),
                DEFAULT_SMOOTHING_TAU_MS,
                sr,
            ),
        })
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn config(&self) -> CrossfeedConfig {
        self.config
    }

    pub fn set_config(&mut self, config: CrossfeedConfig) {
        let cfg = config.sanitized();
        self.config = cfg;
        self.feed_ratio_smoother
            .set_target(cfg.effective_feed_ratio());
        self.itd_us_smoother.set_target(f64::from(cfg.itd_us));
        self.shadow_hz_smoother.set_target(f64::from(cfg.shadow_hz));
        self.allpass_left
            .update_config(cfg.allpass_comp, self.sample_rate_hz);
        self.allpass_right
            .update_config(cfg.allpass_comp, self.sample_rate_hz);
    }

    pub fn set_preset(&mut self, preset: CrossfeedPreset) {
        self.set_config(CrossfeedConfig::from_preset(preset));
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.shadow_left.reset();
        self.shadow_right.reset();
        self.direct_split_left.reset();
        self.direct_split_right.reset();
        self.allpass_left.reset();
        self.allpass_right.reset();
        self.feed_ratio_smoother
            .snap(self.config.effective_feed_ratio());
        self.itd_us_smoother.snap(f64::from(self.config.itd_us));
        self.shadow_hz_smoother
            .snap(f64::from(self.config.shadow_hz));
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = f64::from(sanitize_f32(left));
        let in_r = f64::from(sanitize_f32(right));

        let g = self.feed_ratio_smoother.next_value();
        let itd_us = self.itd_us_smoother.next_value();
        let shadow_hz = self.shadow_hz_smoother.next_value();

        let (int_delay, eta) = thiran_delay_params(itd_us, self.sample_rate_hz);
        let shadow_alpha = shadow_one_pole_alpha(shadow_hz, self.sample_rate_hz);

        let delayed_l = self.delay_left.process(in_l, int_delay, eta);
        let delayed_r = self.delay_right.process(in_r, int_delay, eta);

        let (cross_l_to_r, _) = self.shadow_left.process_lp_hp(delayed_l, shadow_alpha);
        let (cross_r_to_l, _) = self.shadow_right.process_lp_hp(delayed_r, shadow_alpha);

        let (_, hp_l) = self.direct_split_left.process_lp_hp(in_l, shadow_alpha);
        let (_, hp_r) = self.direct_split_right.process_lp_hp(in_r, shadow_alpha);

        let norm = 1.0 / (1.0 + g);
        let direct_l = norm * (in_l + g * hp_l);
        let direct_r = norm * (in_r + g * hp_r);

        let aligned_l = self.allpass_left.process_sample(direct_l);
        let aligned_r = self.allpass_right.process_sample(direct_r);

        let blend = (g / 0.15).clamp(0.0, 1.0);
        let ipsi_l = direct_l + blend * (aligned_l - direct_l);
        let ipsi_r = direct_r + blend * (aligned_r - direct_r);

        let out_l = ipsi_l + (g * norm) * cross_r_to_l;
        let out_r = ipsi_r + (g * norm) * cross_l_to_r;

        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HeadphoneCrossfeedError> {
        if left.len() != right.len() {
            return Err(HeadphoneCrossfeedError::StereoLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}
