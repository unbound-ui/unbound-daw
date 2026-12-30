use std::f64::consts::FRAC_PI_2;

use serde::{Deserialize, Serialize};

use super::smoother::{AsymmetricExpSmoother, DEFAULT_SMOOTHING_TAU_MS, ExpSmoother};
use super::{db_to_linear_f64, safety_clamp_f32, sanitize_f32, sanitize_f64};

pub const CUE_BUS_COUNT: usize = 4;
pub const DEFAULT_CUE_DUCK_DB: f32 = -12.0;
pub const TALKBACK_ATTACK_MS: f64 = 15.0;
pub const TALKBACK_RELEASE_MS: f64 = 120.0;
pub const MIN_CUE_LEVEL_DB: f32 = -60.0;
pub const MAX_CUE_LEVEL_DB: f32 = 6.0;
pub const MIN_CLICK_LEVEL_DB: f32 = -80.0;
pub const MAX_CLICK_LEVEL_DB: f32 = 6.0;
pub const MIN_CUE_DUCK_DB: f32 = -30.0;
pub const MAX_CUE_DUCK_DB: f32 = -3.0;
pub const MIN_TALKBACK_GAIN_DB: f32 = -24.0;
pub const MAX_TALKBACK_GAIN_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CueBusConfig {
    pub enabled: bool,
    pub level_db: f32,
    pub wet_mix: f32,
    pub click_level_db: f32,
    pub receive_talkback: bool,
    pub mute: bool,
    pub solo: bool,
}

impl Default for CueBusConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            level_db: 0.0,
            wet_mix: 0.0,
            click_level_db: MIN_CLICK_LEVEL_DB,
            receive_talkback: true,
            mute: false,
            solo: false,
        }
    }
}

impl CueBusConfig {
    #[inline]
    pub fn sanitized(self) -> Self {
        let level_db = if self.level_db.is_finite() {
            self.level_db.clamp(MIN_CUE_LEVEL_DB, MAX_CUE_LEVEL_DB)
        } else {
            0.0
        };
        let wet_mix = if self.wet_mix.is_finite() {
            self.wet_mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let click_level_db = if self.click_level_db.is_finite() {
            self.click_level_db
                .clamp(MIN_CLICK_LEVEL_DB, MAX_CLICK_LEVEL_DB)
        } else {
            MIN_CLICK_LEVEL_DB
        };
        Self {
            enabled: self.enabled,
            level_db,
            wet_mix,
            click_level_db,
            receive_talkback: self.receive_talkback,
            mute: self.mute,
            solo: self.solo,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CueTalkbackConfig {
    pub active: bool,
    pub cue_target_mask: u8,
    pub talkback_gain_db: f32,
    pub cue_duck_db: f32,
}

impl Default for CueTalkbackConfig {
    fn default() -> Self {
        Self {
            active: false,
            cue_target_mask: 0b1111,
            talkback_gain_db: 0.0,
            cue_duck_db: DEFAULT_CUE_DUCK_DB,
        }
    }
}

impl CueTalkbackConfig {
    #[inline]
    pub fn sanitized(self) -> Self {
        let talkback_gain_db = if self.talkback_gain_db.is_finite() {
            self.talkback_gain_db
                .clamp(MIN_TALKBACK_GAIN_DB, MAX_TALKBACK_GAIN_DB)
        } else {
            0.0
        };
        let cue_duck_db = if self.cue_duck_db.is_finite() {
            self.cue_duck_db.clamp(MIN_CUE_DUCK_DB, MAX_CUE_DUCK_DB)
        } else {
            DEFAULT_CUE_DUCK_DB
        };
        Self {
            active: self.active,
            cue_target_mask: self.cue_target_mask & 0b1111,
            talkback_gain_db,
            cue_duck_db,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CueBusChannelState {
    level_gain: ExpSmoother,
    wet_mix: ExpSmoother,
    click_gain: ExpSmoother,
    program_duck: AsymmetricExpSmoother,
    talkback_gate: ExpSmoother,
}

impl CueBusChannelState {
    fn new(sample_rate_hz: f64, initial_level: f64, initial_wet: f64, initial_click: f64) -> Self {
        let down_tau_ms = TALKBACK_ATTACK_MS / 3.0;
        let up_tau_ms = TALKBACK_RELEASE_MS / 3.0;
        Self {
            level_gain: ExpSmoother::new(initial_level, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
            wet_mix: ExpSmoother::new(initial_wet, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
            click_gain: ExpSmoother::new(initial_click, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
            program_duck: AsymmetricExpSmoother::new(1.0, down_tau_ms, up_tau_ms, sample_rate_hz),
            talkback_gate: ExpSmoother::new(0.0, DEFAULT_SMOOTHING_TAU_MS, sample_rate_hz),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueMixerProcessor {
    buses: [CueBusChannelState; CUE_BUS_COUNT],
    configs: [CueBusConfig; CUE_BUS_COUNT],
    talkback: CueTalkbackConfig,
}

impl CueMixerProcessor {
    pub fn new(
        sample_rate_hz: f64,
        configs: [CueBusConfig; CUE_BUS_COUNT],
        talkback: CueTalkbackConfig,
    ) -> Self {
        let sanitized_configs = configs.map(CueBusConfig::sanitized);
        let sanitized_tb = talkback.sanitized();
        let any_solo = sanitized_configs.iter().any(|cfg| cfg.solo);
        let buses = std::array::from_fn(|idx| {
            let cfg = sanitized_configs[idx];
            let active_gain = Self::target_bus_level(cfg, any_solo);
            let click_gain = Self::target_click_level(cfg);
            let mut state = CueBusChannelState::new(
                sample_rate_hz,
                active_gain,
                f64::from(cfg.wet_mix),
                click_gain,
            );
            let tb_routed = Self::is_talkback_routed(idx, cfg, sanitized_tb);
            let duck_target = if tb_routed {
                db_to_linear_f64(f64::from(sanitized_tb.cue_duck_db))
            } else {
                1.0
            };
            let tb_gain = if tb_routed {
                db_to_linear_f64(f64::from(sanitized_tb.talkback_gain_db))
            } else {
                0.0
            };
            state.program_duck.reset(duck_target);
            state.talkback_gate.reset(tb_gain);
            state
        });
        Self {
            buses,
            configs: sanitized_configs,
            talkback: sanitized_tb,
        }
    }

    pub fn apply_config(
        &mut self,
        configs: [CueBusConfig; CUE_BUS_COUNT],
        talkback: CueTalkbackConfig,
    ) {
        self.configs = configs.map(CueBusConfig::sanitized);
        self.talkback = talkback.sanitized();
        let any_solo = self.configs.iter().any(|cfg| cfg.solo);
        for (idx, (state, cfg)) in self.buses.iter_mut().zip(self.configs).enumerate() {
            state
                .level_gain
                .set_target(Self::target_bus_level(cfg, any_solo));
            state.wet_mix.set_target(f64::from(cfg.wet_mix));
            state.click_gain.set_target(Self::target_click_level(cfg));
            let tb_routed = Self::is_talkback_routed(idx, cfg, self.talkback);
            let duck_target = if tb_routed {
                db_to_linear_f64(f64::from(self.talkback.cue_duck_db))
            } else {
                1.0
            };
            let tb_gain = if tb_routed {
                db_to_linear_f64(f64::from(self.talkback.talkback_gain_db))
            } else {
                0.0
            };
            state.program_duck.set_target(duck_target);
            state.talkback_gate.set_target(tb_gain);
        }
    }

    pub fn reset(&mut self) {
        let any_solo = self.configs.iter().any(|cfg| cfg.solo);
        for (idx, (state, cfg)) in self.buses.iter_mut().zip(self.configs).enumerate() {
            state
                .level_gain
                .reset(Self::target_bus_level(cfg, any_solo));
            state.wet_mix.reset(f64::from(cfg.wet_mix));
            state.click_gain.reset(Self::target_click_level(cfg));
            let tb_routed = Self::is_talkback_routed(idx, cfg, self.talkback);
            let duck_target = if tb_routed {
                db_to_linear_f64(f64::from(self.talkback.cue_duck_db))
            } else {
                1.0
            };
            let tb_gain = if tb_routed {
                db_to_linear_f64(f64::from(self.talkback.talkback_gain_db))
            } else {
                0.0
            };
            state.program_duck.reset(duck_target);
            state.talkback_gate.reset(tb_gain);
        }
    }

    #[inline]
    pub fn current_duck_gain(&self, bus_index: usize) -> f64 {
        self.buses
            .get(bus_index)
            .map_or(1.0, |state| state.program_duck.current())
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        master_dry: (f32, f32),
        cue_sends: [(f32, f32); CUE_BUS_COUNT],
        click: (f32, f32),
        talkback_mic: f32,
    ) -> [(f32, f32); CUE_BUS_COUNT] {
        let dry_l = f64::from(sanitize_f32(master_dry.0));
        let dry_r = f64::from(sanitize_f32(master_dry.1));
        let click_l = f64::from(sanitize_f32(click.0));
        let click_r = f64::from(sanitize_f32(click.1));
        let tb_in = f64::from(sanitize_f32(talkback_mic));

        let mut outputs = [(0.0_f32, 0.0_f32); CUE_BUS_COUNT];
        for (idx, state) in self.buses.iter_mut().enumerate() {
            let level = state.level_gain.next_value();
            let wet = state.wet_mix.next_value().clamp(0.0, 1.0);
            let click_gain = state.click_gain.next_value();
            let duck = state.program_duck.next_value();
            let tb_gain = state.talkback_gate.next_value();

            let angle = wet * FRAC_PI_2;
            let dry_gain = angle.cos();
            let wet_gain = angle.sin();

            let send_l = f64::from(sanitize_f32(cue_sends[idx].0));
            let send_r = f64::from(sanitize_f32(cue_sends[idx].1));

            let program_l = (dry_l * dry_gain + send_l * wet_gain) * level + click_l * click_gain;
            let program_r = (dry_r * dry_gain + send_r * wet_gain) * level + click_r * click_gain;

            let mixed_l = sanitize_f64(program_l * duck + tb_in * tb_gain);
            let mixed_r = sanitize_f64(program_r * duck + tb_in * tb_gain);

            outputs[idx] = (
                safety_clamp_f32(mixed_l as f32),
                safety_clamp_f32(mixed_r as f32),
            );
        }
        outputs
    }

    #[inline]
    fn target_bus_level(cfg: CueBusConfig, any_solo: bool) -> f64 {
        if !cfg.enabled || cfg.mute || (any_solo && !cfg.solo) {
            0.0
        } else {
            db_to_linear_f64(f64::from(cfg.level_db))
        }
    }

    #[inline]
    fn target_click_level(cfg: CueBusConfig) -> f64 {
        if !cfg.enabled || cfg.mute || cfg.click_level_db <= MIN_CLICK_LEVEL_DB {
            0.0
        } else {
            db_to_linear_f64(f64::from(cfg.click_level_db))
        }
    }

    #[inline]
    fn is_talkback_routed(idx: usize, cfg: CueBusConfig, tb: CueTalkbackConfig) -> bool {
        tb.active && cfg.enabled && cfg.receive_talkback && ((tb.cue_target_mask & (1 << idx)) != 0)
    }
}
