use serde::{Deserialize, Serialize};

use super::band_solo::{BandSoloMode, Lr4BandSoloProcessor};
use super::channel_check::{ChannelCheckMode, ChannelCheckProcessor};
use super::cue_mixer::{
    CUE_BUS_COUNT, CueBusConfig, CueMixerProcessor, CueTalkbackConfig, DEFAULT_CUE_DUCK_DB,
};
use super::k_meter::{ControlRoomMeterSnapshot, KScaleMode, KSystemMeter};
use super::smoother::{DEFAULT_RAMP_MS, DEFAULT_SMOOTHING_TAU_MS, ExpSmoother, RaisedCosineRamp};
use super::{db_to_linear_f64, safety_clamp_f32, sanitize_f32, sanitize_f64, sanitize_sample_rate};

pub const MONITOR_SLOT_COUNT: usize = 4;
pub const MIN_MASTER_LEVEL_DB: f32 = -80.0;
pub const MAX_MASTER_LEVEL_DB: f32 = 12.0;
pub const MIN_TRIM_DB: f32 = -18.0;
pub const MAX_TRIM_DB: f32 = 6.0;
pub const MIN_DIM_DB: f32 = -30.0;
pub const MAX_DIM_DB: f32 = -6.0;
pub const DEFAULT_DIM_DB: f32 = -20.0;
pub const MIN_TALKBACK_DIM_DB: f32 = -40.0;
pub const MAX_TALKBACK_DIM_DB: f32 = -6.0;
pub const DEFAULT_TALKBACK_DIM_DB: f32 = -20.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum MonitorSlotId {
    #[default]
    SpeakerA,
    SpeakerB,
    SpeakerC,
    Headphones,
}

impl MonitorSlotId {
    pub const ALL: [Self; MONITOR_SLOT_COUNT] = [
        Self::SpeakerA,
        Self::SpeakerB,
        Self::SpeakerC,
        Self::Headphones,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Self::SpeakerA => 0,
            Self::SpeakerB => 1,
            Self::SpeakerC => 2,
            Self::Headphones => 3,
        }
    }

    #[inline]
    pub const fn is_headphones(self) -> bool {
        matches!(self, Self::Headphones)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MonitorSlotConfig {
    pub trim_db: f32,
    pub output_pair: u8,
    pub mono_default: bool,
}

impl Default for MonitorSlotConfig {
    fn default() -> Self {
        Self {
            trim_db: 0.0,
            output_pair: 0,
            mono_default: false,
        }
    }
}

impl MonitorSlotConfig {
    #[inline]
    pub fn sanitized(self) -> Self {
        let trim_db = if self.trim_db.is_finite() {
            self.trim_db.clamp(MIN_TRIM_DB, MAX_TRIM_DB)
        } else {
            0.0
        };
        Self {
            trim_db,
            output_pair: self.output_pair,
            mono_default: self.mono_default,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TalkbackMonitorConfig {
    pub active: bool,
    pub talkback_dim_db: f32,
    pub mute_main_speakers: bool,
    pub cue_target_mask: u8,
    pub talkback_gain_db: f32,
    pub cue_duck_db: f32,
}

impl Default for TalkbackMonitorConfig {
    fn default() -> Self {
        Self {
            active: false,
            talkback_dim_db: DEFAULT_TALKBACK_DIM_DB,
            mute_main_speakers: false,
            cue_target_mask: 0b1111,
            talkback_gain_db: 0.0,
            cue_duck_db: DEFAULT_CUE_DUCK_DB,
        }
    }
}

impl TalkbackMonitorConfig {
    #[inline]
    pub fn sanitized(self) -> Self {
        let talkback_dim_db = if self.talkback_dim_db.is_finite() {
            self.talkback_dim_db
                .clamp(MIN_TALKBACK_DIM_DB, MAX_TALKBACK_DIM_DB)
        } else {
            DEFAULT_TALKBACK_DIM_DB
        };
        let cue_tb = CueTalkbackConfig {
            active: self.active,
            cue_target_mask: self.cue_target_mask,
            talkback_gain_db: self.talkback_gain_db,
            cue_duck_db: self.cue_duck_db,
        }
        .sanitized();
        Self {
            active: cue_tb.active,
            talkback_dim_db,
            mute_main_speakers: self.mute_main_speakers,
            cue_target_mask: cue_tb.cue_target_mask,
            talkback_gain_db: cue_tb.talkback_gain_db,
            cue_duck_db: cue_tb.cue_duck_db,
        }
    }

    #[inline]
    pub fn as_cue_talkback(self) -> CueTalkbackConfig {
        CueTalkbackConfig {
            active: self.active,
            cue_target_mask: self.cue_target_mask,
            talkback_gain_db: self.talkback_gain_db,
            cue_duck_db: self.cue_duck_db,
        }
        .sanitized()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ControlRoomMatrixConfig {
    pub active_slot: MonitorSlotId,
    pub slots: [MonitorSlotConfig; MONITOR_SLOT_COUNT],
    pub master_level_db: f32,
    pub dim_active: bool,
    pub dim_amount_db: f32,
    pub mute_active: bool,
    pub channel_check: ChannelCheckMode,
    pub band_solo: BandSoloMode,
    pub k_scale: KScaleMode,
    pub cues: [CueBusConfig; CUE_BUS_COUNT],
    pub talkback: TalkbackMonitorConfig,
}

impl Default for ControlRoomMatrixConfig {
    fn default() -> Self {
        Self {
            active_slot: MonitorSlotId::SpeakerA,
            slots: [
                MonitorSlotConfig {
                    trim_db: 0.0,
                    output_pair: 0,
                    mono_default: false,
                },
                MonitorSlotConfig {
                    trim_db: 0.0,
                    output_pair: 1,
                    mono_default: false,
                },
                MonitorSlotConfig {
                    trim_db: 0.0,
                    output_pair: 2,
                    mono_default: false,
                },
                MonitorSlotConfig {
                    trim_db: 0.0,
                    output_pair: 3,
                    mono_default: false,
                },
            ],
            master_level_db: 0.0,
            dim_active: false,
            dim_amount_db: DEFAULT_DIM_DB,
            mute_active: false,
            channel_check: ChannelCheckMode::Stereo,
            band_solo: BandSoloMode::FullRange,
            k_scale: KScaleMode::K14,
            cues: [CueBusConfig::default(); CUE_BUS_COUNT],
            talkback: TalkbackMonitorConfig::default(),
        }
    }
}

impl ControlRoomMatrixConfig {
    #[inline]
    pub fn sanitized(self) -> Self {
        let master_level_db = if self.master_level_db.is_finite() {
            self.master_level_db
                .clamp(MIN_MASTER_LEVEL_DB, MAX_MASTER_LEVEL_DB)
        } else {
            0.0
        };
        let dim_amount_db = if self.dim_amount_db.is_finite() {
            self.dim_amount_db.clamp(MIN_DIM_DB, MAX_DIM_DB)
        } else {
            DEFAULT_DIM_DB
        };
        Self {
            active_slot: self.active_slot,
            slots: self.slots.map(MonitorSlotConfig::sanitized),
            master_level_db,
            dim_active: self.dim_active,
            dim_amount_db,
            mute_active: self.mute_active,
            channel_check: self.channel_check,
            band_solo: self.band_solo,
            k_scale: self.k_scale,
            cues: self.cues.map(CueBusConfig::sanitized),
            talkback: self.talkback.sanitized(),
        }
    }

    #[inline]
    pub fn effective_master_gain_linear(&self) -> f64 {
        let cfg = self.sanitized();
        let tb_mutes_speakers = cfg.talkback.active
            && cfg.talkback.mute_main_speakers
            && !cfg.active_slot.is_headphones();
        if cfg.mute_active || tb_mutes_speakers || cfg.master_level_db <= MIN_MASTER_LEVEL_DB {
            return 0.0;
        }
        let user_dim = if cfg.dim_active {
            f64::from(cfg.dim_amount_db)
        } else {
            0.0
        };
        let tb_dim = if cfg.talkback.active && !cfg.active_slot.is_headphones() {
            f64::from(cfg.talkback.talkback_dim_db)
        } else {
            0.0
        };
        let effective_dim_db = user_dim.min(tb_dim);
        db_to_linear_f64(f64::from(cfg.master_level_db) + effective_dim_db)
    }

    #[inline]
    pub fn effective_channel_check_mode(&self) -> ChannelCheckMode {
        let slot_cfg = self.slots[self.active_slot.index()];
        if matches!(self.channel_check, ChannelCheckMode::Stereo) && slot_cfg.mono_default {
            ChannelCheckMode::MonoSum
        } else {
            self.channel_check
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlRoomSampleInput {
    pub master: (f32, f32),
    pub cue_sends: [(f32, f32); CUE_BUS_COUNT],
    pub click: (f32, f32),
    pub talkback_mic: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ControlRoomSampleOutput {
    pub main_out: (f32, f32),
    pub slot_outs: [(f32, f32); MONITOR_SLOT_COUNT],
    pub cue_outs: [(f32, f32); CUE_BUS_COUNT],
}

pub struct ControlRoomBlockInput<'a> {
    pub master_left: &'a [f32],
    pub master_right: &'a [f32],
    pub cue_send_left: [&'a [f32]; CUE_BUS_COUNT],
    pub cue_send_right: [&'a [f32]; CUE_BUS_COUNT],
    pub click_left: &'a [f32],
    pub click_right: &'a [f32],
    pub talkback_mic: &'a [f32],
}

pub struct ControlRoomBlockOutput<'a> {
    pub main_left: &'a mut [f32],
    pub main_right: &'a mut [f32],
    pub cue_left: [&'a mut [f32]; CUE_BUS_COUNT],
    pub cue_right: [&'a mut [f32]; CUE_BUS_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlRoomMatrixProcessor {
    sample_rate_hz: f64,
    config: ControlRoomMatrixConfig,
    channel_check: ChannelCheckProcessor,
    band_solo: Lr4BandSoloProcessor,
    master_gain: ExpSmoother,
    slot_fades: [RaisedCosineRamp; MONITOR_SLOT_COUNT],
    slot_trims: [ExpSmoother; MONITOR_SLOT_COUNT],
    cue_mixer: CueMixerProcessor,
    k_meter: KSystemMeter,
}

impl ControlRoomMatrixProcessor {
    pub fn new(sample_rate_hz: f64, config: ControlRoomMatrixConfig) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let cfg = config.sanitized();
        let active_idx = cfg.active_slot.index();
        let initial_master = cfg.effective_master_gain_linear();
        let slot_fades = std::array::from_fn(|idx| {
            let init = if idx == active_idx { 1.0 } else { 0.0 };
            RaisedCosineRamp::new(init, DEFAULT_RAMP_MS, sr)
        });
        let slot_trims = std::array::from_fn(|idx| {
            let trim_lin = db_to_linear_f64(f64::from(cfg.slots[idx].trim_db));
            ExpSmoother::new(trim_lin, DEFAULT_SMOOTHING_TAU_MS, sr)
        });
        Self {
            sample_rate_hz: sr,
            config: cfg,
            channel_check: ChannelCheckProcessor::new(sr, cfg.effective_channel_check_mode()),
            band_solo: Lr4BandSoloProcessor::new(sr, cfg.band_solo),
            master_gain: ExpSmoother::new(initial_master, DEFAULT_SMOOTHING_TAU_MS, sr),
            slot_fades,
            slot_trims,
            cue_mixer: CueMixerProcessor::new(sr, cfg.cues, cfg.talkback.as_cue_talkback()),
            k_meter: KSystemMeter::new(sr, cfg.k_scale),
        }
    }

    pub fn apply_config(&mut self, config: ControlRoomMatrixConfig) {
        let cfg = config.sanitized();
        self.config = cfg;
        self.channel_check
            .set_mode(cfg.effective_channel_check_mode());
        self.band_solo.set_mode(cfg.band_solo);
        self.master_gain
            .set_target(cfg.effective_master_gain_linear());
        let active_idx = cfg.active_slot.index();
        for (idx, (fade, trim)) in self
            .slot_fades
            .iter_mut()
            .zip(self.slot_trims.iter_mut())
            .enumerate()
        {
            fade.set_target(if idx == active_idx { 1.0 } else { 0.0 });
            trim.set_target(db_to_linear_f64(f64::from(cfg.slots[idx].trim_db)));
        }
        self.cue_mixer
            .apply_config(cfg.cues, cfg.talkback.as_cue_talkback());
        self.k_meter.set_scale(cfg.k_scale);
    }

    pub fn reset(&mut self) {
        let cfg = self.config;
        self.channel_check.reset(cfg.effective_channel_check_mode());
        self.band_solo.reset(cfg.band_solo);
        self.master_gain.reset(cfg.effective_master_gain_linear());
        let active_idx = cfg.active_slot.index();
        for (idx, (fade, trim)) in self
            .slot_fades
            .iter_mut()
            .zip(self.slot_trims.iter_mut())
            .enumerate()
        {
            fade.reset(if idx == active_idx { 1.0 } else { 0.0 });
            trim.reset(db_to_linear_f64(f64::from(cfg.slots[idx].trim_db)));
        }
        self.cue_mixer.reset();
        self.k_meter.reset();
    }

    #[inline]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[inline]
    pub const fn config(&self) -> ControlRoomMatrixConfig {
        self.config
    }

    #[inline]
    pub fn meter_snapshot(&self) -> ControlRoomMeterSnapshot {
        self.k_meter.snapshot()
    }

    #[inline]
    pub fn current_master_gain(&self) -> f64 {
        self.master_gain.current()
    }

    #[inline]
    pub fn current_cue_duck_gain(&self, bus_index: usize) -> f64 {
        self.cue_mixer.current_duck_gain(bus_index)
    }

    #[inline]
    pub fn process_sample(&mut self, input: ControlRoomSampleInput) -> ControlRoomSampleOutput {
        let in_l = f64::from(sanitize_f32(input.master.0));
        let in_r = f64::from(sanitize_f32(input.master.1));

        let (checked_l, checked_r) = self.channel_check.process_sample(in_l, in_r);
        let (banded_l, banded_r) = self.band_solo.process_sample(checked_l, checked_r);

        self.k_meter.push_sample(banded_l, banded_r);

        let master_g = self.master_gain.next_value();
        let scaled_l = sanitize_f64(banded_l * master_g);
        let scaled_r = sanitize_f64(banded_r * master_g);

        let mut slot_outs = [(0.0_f32, 0.0_f32); MONITOR_SLOT_COUNT];
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;
        for (idx, (fade, trim)) in self
            .slot_fades
            .iter_mut()
            .zip(self.slot_trims.iter_mut())
            .enumerate()
        {
            let slot_gain = fade.next_value() * trim.next_value();
            let s_l = sanitize_f64(scaled_l * slot_gain);
            let s_r = sanitize_f64(scaled_r * slot_gain);
            sum_l = sanitize_f64(sum_l + s_l);
            sum_r = sanitize_f64(sum_r + s_r);
            slot_outs[idx] = (safety_clamp_f32(s_l as f32), safety_clamp_f32(s_r as f32));
        }

        let main_out = (
            safety_clamp_f32(sum_l as f32),
            safety_clamp_f32(sum_r as f32),
        );
        let cue_outs = self.cue_mixer.process_sample(
            input.master,
            input.cue_sends,
            input.click,
            input.talkback_mic,
        );

        ControlRoomSampleOutput {
            main_out,
            slot_outs,
            cue_outs,
        }
    }

    pub fn process_block(
        &mut self,
        input: &ControlRoomBlockInput<'_>,
        output: &mut ControlRoomBlockOutput<'_>,
    ) -> usize {
        let mut frames = input
            .master_left
            .len()
            .min(input.master_right.len())
            .min(output.main_left.len())
            .min(output.main_right.len());

        for idx in 0..CUE_BUS_COUNT {
            frames = frames
                .min(output.cue_left[idx].len())
                .min(output.cue_right[idx].len());
        }

        for frame in 0..frames {
            let mut cue_sends = [(0.0_f32, 0.0_f32); CUE_BUS_COUNT];
            for (idx, send) in cue_sends.iter_mut().enumerate() {
                let s_l = input.cue_send_left[idx].get(frame).copied().unwrap_or(0.0);
                let s_r = input.cue_send_right[idx].get(frame).copied().unwrap_or(0.0);
                *send = (s_l, s_r);
            }
            let click_l = input.click_left.get(frame).copied().unwrap_or(0.0);
            let click_r = input.click_right.get(frame).copied().unwrap_or(0.0);
            let tb = input.talkback_mic.get(frame).copied().unwrap_or(0.0);

            let out = self.process_sample(ControlRoomSampleInput {
                master: (input.master_left[frame], input.master_right[frame]),
                cue_sends,
                click: (click_l, click_r),
                talkback_mic: tb,
            });

            output.main_left[frame] = out.main_out.0;
            output.main_right[frame] = out.main_out.1;
            for idx in 0..CUE_BUS_COUNT {
                output.cue_left[idx][frame] = out.cue_outs[idx].0;
                output.cue_right[idx][frame] = out.cue_outs[idx].1;
            }
        }
        frames
    }
}
