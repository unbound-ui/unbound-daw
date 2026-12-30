use core::f64::consts::FRAC_1_SQRT_2;

use crate::foh_speaker_mgmt_rt_dsp::crossover_lr4::Biquad;
use crate::foh_speaker_mgmt_rt_dsp::params::{
    FOH_PEQ_BANDS_PER_WAY, FohPeqBandConfig, PeqFilterKind,
};

#[derive(Debug, Clone, Copy)]
pub struct PeqAllpassChain {
    bands: [Biquad; FOH_PEQ_BANDS_PER_WAY],
    active: [bool; FOH_PEQ_BANDS_PER_WAY],
    air_shelf: Biquad,
    air_active: bool,
}

impl Default for PeqAllpassChain {
    fn default() -> Self {
        Self {
            bands: [Biquad::identity(); FOH_PEQ_BANDS_PER_WAY],
            active: [false; FOH_PEQ_BANDS_PER_WAY],
            air_shelf: Biquad::identity(),
            air_active: false,
        }
    }
}

impl PeqAllpassChain {
    pub fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset();
        }
        self.air_shelf.reset();
    }

    pub fn configure(
        &mut self,
        sample_rate_hz: u32,
        configs: &[FohPeqBandConfig; FOH_PEQ_BANDS_PER_WAY],
        air_absorption_shelf_db: f32,
    ) {
        let sr = sample_rate_hz as f64;
        for (idx, cfg) in configs.iter().enumerate() {
            match cfg.kind {
                PeqFilterKind::Bypass => {
                    self.active[idx] = false;
                    self.bands[idx].set_identity();
                }
                PeqFilterKind::Bell => {
                    self.active[idx] = cfg.gain_db.abs() > 1.0e-5;
                    if self.active[idx] {
                        self.bands[idx].set_peaking(
                            sr,
                            cfg.freq_hz as f64,
                            cfg.gain_db as f64,
                            cfg.q as f64,
                        );
                    } else {
                        self.bands[idx].set_identity();
                    }
                }
                PeqFilterKind::LowShelf => {
                    self.active[idx] = cfg.gain_db.abs() > 1.0e-5;
                    if self.active[idx] {
                        self.bands[idx].set_low_shelf(
                            sr,
                            cfg.freq_hz as f64,
                            cfg.gain_db as f64,
                            cfg.q as f64,
                        );
                    } else {
                        self.bands[idx].set_identity();
                    }
                }
                PeqFilterKind::HighShelf => {
                    self.active[idx] = cfg.gain_db.abs() > 1.0e-5;
                    if self.active[idx] {
                        self.bands[idx].set_high_shelf(
                            sr,
                            cfg.freq_hz as f64,
                            cfg.gain_db as f64,
                            cfg.q as f64,
                        );
                    } else {
                        self.bands[idx].set_identity();
                    }
                }
                PeqFilterKind::AllPassSecondOrder => {
                    self.active[idx] = true;
                    self.bands[idx].set_allpass(sr, cfg.freq_hz as f64, cfg.q as f64);
                }
            }
        }

        self.air_active = air_absorption_shelf_db.abs() > 1.0e-5;
        if self.air_active {
            self.air_shelf.set_high_shelf(
                sr,
                4_000.0,
                air_absorption_shelf_db as f64,
                FRAC_1_SQRT_2,
            );
        } else {
            self.air_shelf.set_identity();
        }
    }

    #[inline]
    pub fn process(&mut self, mut sample: f64) -> f64 {
        for idx in 0..FOH_PEQ_BANDS_PER_WAY {
            if self.active[idx] {
                sample = self.bands[idx].process(sample);
            }
        }
        if self.air_active {
            sample = self.air_shelf.process(sample);
        }
        sample
    }
}
