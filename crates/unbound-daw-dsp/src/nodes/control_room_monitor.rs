use unbound_daw_core::control_room::{
    BandSoloMode as CoreBandSoloMode, ChannelCheckMode as CoreChannelCheckMode,
    CrossfeedPreset as CoreCrossfeedPreset, KScaleMode as CoreKScaleMode, MonitorControllerState,
    MonitorSlotId as CoreMonitorSlotId, SpeakerSimProfile as CoreSpeakerSimProfile,
};

use crate::BLOCK_FRAMES;
use crate::control_room_matrix::{
    BandSoloMode as DspBandSoloMode, CUE_BUS_COUNT, ChannelCheckMode as DspChannelCheckMode,
    ControlRoomMatrixConfig, ControlRoomMatrixProcessor, ControlRoomMeterSnapshot,
    ControlRoomSampleInput, CueBusConfig as DspCueBusConfig, KScaleMode as DspKScaleMode,
    MONITOR_SLOT_COUNT, MonitorSlotConfig as DspMonitorSlotConfig,
    MonitorSlotId as DspMonitorSlotId, TalkbackMonitorConfig, sanitize_f32, sanitize_sample_rate,
};
use crate::headphone_crossfeed::{
    CrossfeedConfig as DspCrossfeedConfig, CrossfeedPreset as DspCrossfeedPreset,
    HeadphoneCrossfeedProcessor, HeadphoneSuiteConfig as DspHeadphoneSuiteConfig,
    HeadphoneSuiteTelemetry, MonitorSimMode as DspMonitorSimMode,
    SpeakerSimConfig as DspSpeakerSimConfig,
};

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

const HASH_ACTIVE_SLOT: u64 = param_hash("active_slot");
const HASH_MASTER_LEVEL_DB: u64 = param_hash("master_level_db");
const HASH_DIM_ACTIVE: u64 = param_hash("dim_active");
const HASH_DIM_AMOUNT_DB: u64 = param_hash("dim_amount_db");
const HASH_MUTE_ACTIVE: u64 = param_hash("mute_active");
const HASH_CHANNEL_CHECK: u64 = param_hash("channel_check");
const HASH_BAND_SOLO: u64 = param_hash("band_solo");
const HASH_K_SCALE: u64 = param_hash("k_scale");
const HASH_TALKBACK_ACTIVE: u64 = param_hash("talkback_active");
const HASH_CROSSFEED_ENABLED: u64 = param_hash("crossfeed_enabled");
const HASH_CROSSFEED_AMOUNT: u64 = param_hash("crossfeed_amount");
const HASH_SPEAKER_SIM: u64 = param_hash("speaker_sim");
const HASH_OFFLINE_BYPASS: u64 = param_hash("offline_bypass");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlRoomMonitorTelemetrySnapshot {
    pub meter: ControlRoomMeterSnapshot,
    pub headphone: HeadphoneSuiteTelemetry,
    pub active_slot_index: u8,
    pub dim_active: bool,
    pub mute_active: bool,
    pub talkback_active: bool,
    pub offline_bypassed: bool,
}

#[must_use]
pub const fn map_slot_core_to_dsp(slot: CoreMonitorSlotId) -> DspMonitorSlotId {
    match slot {
        CoreMonitorSlotId::SpeakerA => DspMonitorSlotId::SpeakerA,
        CoreMonitorSlotId::SpeakerB => DspMonitorSlotId::SpeakerB,
        CoreMonitorSlotId::SpeakerC => DspMonitorSlotId::SpeakerC,
        CoreMonitorSlotId::Headphones => DspMonitorSlotId::Headphones,
    }
}

#[must_use]
pub const fn map_channel_check_core_to_dsp(mode: CoreChannelCheckMode) -> DspChannelCheckMode {
    match mode {
        CoreChannelCheckMode::Stereo => DspChannelCheckMode::Stereo,
        CoreChannelCheckMode::MonoSum => DspChannelCheckMode::MonoSum,
        CoreChannelCheckMode::LeftOnly => DspChannelCheckMode::LeftOnly,
        CoreChannelCheckMode::RightOnly => DspChannelCheckMode::RightOnly,
        CoreChannelCheckMode::SideDiff => DspChannelCheckMode::SideDiff,
        CoreChannelCheckMode::PolarityInvertLeft => DspChannelCheckMode::PolarityInvertLeft,
        CoreChannelCheckMode::PolarityInvertRight => DspChannelCheckMode::PolarityInvertRight,
        CoreChannelCheckMode::SwapLR => DspChannelCheckMode::SwapLR,
    }
}

#[must_use]
pub const fn map_band_solo_core_to_dsp(mode: CoreBandSoloMode) -> DspBandSoloMode {
    match mode {
        CoreBandSoloMode::FullRange => DspBandSoloMode::FullRange,
        CoreBandSoloMode::Sub => DspBandSoloMode::Sub,
        CoreBandSoloMode::LowMid => DspBandSoloMode::LowMid,
        CoreBandSoloMode::HighMid => DspBandSoloMode::HighMid,
        CoreBandSoloMode::Air => DspBandSoloMode::Air,
    }
}

#[must_use]
pub const fn map_k_scale_core_to_dsp(scale: CoreKScaleMode) -> DspKScaleMode {
    match scale {
        CoreKScaleMode::K12 => DspKScaleMode::K12,
        CoreKScaleMode::K14 => DspKScaleMode::K14,
        CoreKScaleMode::K20 => DspKScaleMode::K20,
    }
}

#[must_use]
pub const fn map_speaker_sim_core_to_dsp(profile: CoreSpeakerSimProfile) -> DspMonitorSimMode {
    match profile {
        CoreSpeakerSimProfile::Bypass => DspMonitorSimMode::Bypass,
        CoreSpeakerSimProfile::NearfieldStudio => DspMonitorSimMode::Nearfield,
        CoreSpeakerSimProfile::CarCabin => DspMonitorSimMode::MainStudio,
        CoreSpeakerSimProfile::Smartphone => DspMonitorSimMode::MonoCube,
        CoreSpeakerSimProfile::ClubPa => DspMonitorSimMode::Consumer,
    }
}

#[must_use]
pub fn matrix_config_from_core_state(state: &MonitorControllerState) -> ControlRoomMatrixConfig {
    let clean = state.sanitized();
    let slots = std::array::from_fn(|idx| {
        let s = &clean.topology.slots[idx];
        DspMonitorSlotConfig {
            trim_db: s.trim_db,
            output_pair: s.output_pair,
            mono_default: s.mono_fold_default,
        }
    });
    let cues = std::array::from_fn(|idx| {
        let c = &clean.topology.cues[idx];
        DspCueBusConfig {
            enabled: c.enabled,
            level_db: c.level_db,
            wet_mix: c.wet_mix,
            click_level_db: c.click_level_db,
            receive_talkback: c.receive_talkback,
            mute: c.muted,
            solo: c.solo,
        }
    });
    ControlRoomMatrixConfig {
        active_slot: map_slot_core_to_dsp(clean.active_slot),
        slots,
        master_level_db: clean.master_level_db,
        dim_active: clean.dim_active,
        dim_amount_db: clean.dim_amount_db,
        mute_active: clean.mute_active,
        channel_check: map_channel_check_core_to_dsp(clean.channel_check),
        band_solo: map_band_solo_core_to_dsp(clean.band_solo),
        k_scale: map_k_scale_core_to_dsp(clean.k_scale),
        cues,
        talkback: TalkbackMonitorConfig {
            active: clean.talkback_state.effective_active,
            talkback_dim_db: clean.talkback_config.talkback_dim_db,
            mute_main_speakers: clean.talkback_config.mute_main_speakers,
            cue_target_mask: clean.talkback_config.cue_target_mask,
            talkback_gain_db: 0.0,
            cue_duck_db: -12.0,
        },
    }
    .sanitized()
}

#[must_use]
pub fn headphone_config_from_core_state(state: &MonitorControllerState) -> DspHeadphoneSuiteConfig {
    let clean = state.sanitized();
    let hp = &clean.headphone_suite;
    let enabled = hp.crossfeed_preset != CoreCrossfeedPreset::Off && hp.crossfeed_amount > 0.001;
    let mut cf = DspCrossfeedConfig::from_preset(match hp.crossfeed_preset {
        CoreCrossfeedPreset::Off => DspCrossfeedPreset::Off,
        CoreCrossfeedPreset::LightNearfield => DspCrossfeedPreset::LightNearfield,
        CoreCrossfeedPreset::StandardStudio | CoreCrossfeedPreset::Custom => {
            DspCrossfeedPreset::StandardStudio
        }
        CoreCrossfeedPreset::WideNatural => DspCrossfeedPreset::WideNatural,
    });
    cf.enabled = enabled;
    cf.amount = hp.crossfeed_amount.clamp(0.0, 1.0);
    cf.itd_us = hp.itd_us;
    cf.shadow_hz = hp.shadow_hz;
    DspHeadphoneSuiteConfig {
        crossfeed: cf,
        speaker_sim: DspSpeakerSimConfig {
            mode: map_speaker_sim_core_to_dsp(hp.speaker_sim),
            room_reflection_mix: 0.0,
        },
    }
    .sanitized()
}

#[derive(Debug, Clone)]
pub struct ControlRoomMonitorProcessor {
    sample_rate_hz: f64,
    matrix: ControlRoomMatrixProcessor,
    headphone: Option<HeadphoneCrossfeedProcessor>,
    matrix_cfg: ControlRoomMatrixConfig,
    headphone_cfg: DspHeadphoneSuiteConfig,
    offline_bypass: bool,
    scratch_l: [f32; BLOCK_FRAMES],
    scratch_r: [f32; BLOCK_FRAMES],
}

impl ControlRoomMonitorProcessor {
    #[must_use]
    pub fn new(sample_rate_hz: f64) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate_hz);
        let matrix_cfg = ControlRoomMatrixConfig::default();
        let headphone_cfg = DspHeadphoneSuiteConfig::default();
        let matrix = ControlRoomMatrixProcessor::new(safe_sr, matrix_cfg);
        let headphone = HeadphoneCrossfeedProcessor::new(safe_sr, headphone_cfg).ok();
        Self {
            sample_rate_hz: safe_sr,
            matrix,
            headphone,
            matrix_cfg,
            headphone_cfg,
            offline_bypass: false,
            scratch_l: [0.0; BLOCK_FRAMES],
            scratch_r: [0.0; BLOCK_FRAMES],
        }
    }

    #[inline(never)]
    #[must_use]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    #[must_use]
    #[inline(never)]
    pub fn new_boxed(sample_rate_hz: f64) -> Box<Self> {
        Box::new(Self::new(sample_rate_hz))
    }

    #[must_use]
    pub fn from_core_state(sample_rate_hz: f64, state: &MonitorControllerState) -> Self {
        let mut proc = Self::new(sample_rate_hz);
        proc.apply_core_state(state);
        proc
    }

    pub fn apply_core_state(&mut self, state: &MonitorControllerState) {
        self.matrix_cfg = matrix_config_from_core_state(state);
        self.headphone_cfg = headphone_config_from_core_state(state);
        self.matrix.apply_config(self.matrix_cfg);
        if let Some(hp) = &mut self.headphone {
            hp.set_config(self.headphone_cfg);
        }
    }

    pub fn set_offline_bypass(&mut self, bypass: bool) {
        self.offline_bypass = bypass;
    }

    #[must_use]
    pub const fn is_offline_bypassed(&self) -> bool {
        self.offline_bypass
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn reset(&mut self) {
        self.matrix.reset();
        if let Some(hp) = &mut self.headphone {
            hp.reset();
        }
    }

    #[must_use]
    pub fn telemetry_snapshot(&self) -> ControlRoomMonitorTelemetrySnapshot {
        let headphone_tel = self.headphone.as_ref().map_or_else(
            HeadphoneSuiteTelemetry::default,
            HeadphoneCrossfeedProcessor::telemetry,
        );
        ControlRoomMonitorTelemetrySnapshot {
            meter: self.matrix.meter_snapshot(),
            headphone: headphone_tel,
            active_slot_index: self.matrix_cfg.active_slot.index() as u8,
            dim_active: self.matrix_cfg.dim_active,
            mute_active: self.matrix_cfg.mute_active,
            talkback_active: self.matrix_cfg.talkback.active,
            offline_bypassed: self.offline_bypass,
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_MASTER_LEVEL_DB => {
                self.matrix_cfg.master_level_db = (value as f32).clamp(-80.0, 12.0);
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_DIM_ACTIVE => {
                self.matrix_cfg.dim_active = value >= 0.5;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_DIM_AMOUNT_DB => {
                self.matrix_cfg.dim_amount_db = (value as f32).clamp(-30.0, -6.0);
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_MUTE_ACTIVE => {
                self.matrix_cfg.mute_active = value >= 0.5;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_TALKBACK_ACTIVE => {
                self.matrix_cfg.talkback.active = value >= 0.5;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_CROSSFEED_ENABLED => {
                self.headphone_cfg.crossfeed.enabled = value >= 0.5;
                if let Some(hp) = &mut self.headphone {
                    hp.set_config(self.headphone_cfg);
                }
                true
            }
            HASH_CROSSFEED_AMOUNT => {
                self.headphone_cfg.crossfeed.amount = (value as f32).clamp(0.0, 1.0);
                if let Some(hp) = &mut self.headphone {
                    hp.set_config(self.headphone_cfg);
                }
                true
            }
            HASH_OFFLINE_BYPASS => {
                self.offline_bypass = value >= 0.5;
                true
            }
            _ => false,
        }
    }

    pub fn set_enum_index_by_hash(&mut self, param_hash: u64, index: u16) -> bool {
        match param_hash {
            HASH_ACTIVE_SLOT => {
                if usize::from(index) < MONITOR_SLOT_COUNT {
                    self.matrix_cfg.active_slot = DspMonitorSlotId::ALL[usize::from(index)];
                    self.matrix.apply_config(self.matrix_cfg);
                    true
                } else {
                    false
                }
            }
            HASH_CHANNEL_CHECK => {
                let mode = match index {
                    0 => DspChannelCheckMode::Stereo,
                    1 => DspChannelCheckMode::MonoSum,
                    2 => DspChannelCheckMode::LeftOnly,
                    3 => DspChannelCheckMode::RightOnly,
                    4 => DspChannelCheckMode::SideDiff,
                    5 => DspChannelCheckMode::PolarityInvertLeft,
                    6 => DspChannelCheckMode::PolarityInvertRight,
                    7 => DspChannelCheckMode::SwapLR,
                    _ => return false,
                };
                self.matrix_cfg.channel_check = mode;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_BAND_SOLO => {
                let mode = match index {
                    0 => DspBandSoloMode::FullRange,
                    1 => DspBandSoloMode::Sub,
                    2 => DspBandSoloMode::LowMid,
                    3 => DspBandSoloMode::HighMid,
                    4 => DspBandSoloMode::Air,
                    _ => return false,
                };
                self.matrix_cfg.band_solo = mode;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_K_SCALE => {
                let scale = match index {
                    0 => DspKScaleMode::K12,
                    1 => DspKScaleMode::K14,
                    2 => DspKScaleMode::K20,
                    _ => return false,
                };
                self.matrix_cfg.k_scale = scale;
                self.matrix.apply_config(self.matrix_cfg);
                true
            }
            HASH_SPEAKER_SIM => {
                let mode = match index {
                    0 => DspMonitorSimMode::Bypass,
                    1 => DspMonitorSimMode::Nearfield,
                    2 => DspMonitorSimMode::MainStudio,
                    3 => DspMonitorSimMode::MonoCube,
                    4 => DspMonitorSimMode::Consumer,
                    _ => return false,
                };
                self.headphone_cfg.speaker_sim.mode = mode;
                if let Some(hp) = &mut self.headphone {
                    hp.set_config(self.headphone_cfg);
                }
                true
            }
            _ => false,
        }
    }

    fn process_scratch_chunk(&mut self, chunk: usize) {
        let zero_cues = [(0.0_f32, 0.0_f32); CUE_BUS_COUNT];
        let route_headphones = self.matrix_cfg.active_slot.is_headphones();
        for i in 0..chunk {
            let out = self.matrix.process_sample(ControlRoomSampleInput {
                master: (self.scratch_l[i], self.scratch_r[i]),
                cue_sends: zero_cues,
                click: (0.0, 0.0),
                talkback_mic: 0.0,
            });
            self.scratch_l[i] = sanitize_f32(out.main_out.0);
            self.scratch_r[i] = sanitize_f32(out.main_out.1);
        }
        if route_headphones && let Some(hp) = &mut self.headphone {
            let _ = hp.process_block(&mut self.scratch_l[..chunk], &mut self.scratch_r[..chunk]);
        }
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }
        if self.offline_bypass {
            out_l[start..safe_end].copy_from_slice(&in_l[start..safe_end]);
            out_r[start..safe_end].copy_from_slice(&in_r[start..safe_end]);
            return;
        }
        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                self.scratch_l[i] = sanitize_f32(in_l[offset + i] as f32);
                self.scratch_r[i] = sanitize_f32(in_r[offset + i] as f32);
            }
            self.process_scratch_chunk(chunk);
            for i in 0..chunk {
                out_l[offset + i] = f64::from(sanitize_f32(self.scratch_l[i]));
                out_r[offset + i] = f64::from(sanitize_f32(self.scratch_r[i]));
            }
            offset += chunk;
        }
    }

    pub fn process_range_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        start: usize,
        end: usize,
    ) {
        let limit = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let safe_end = end.min(limit);
        if start >= safe_end {
            return;
        }
        if self.offline_bypass {
            out_l[start..safe_end].copy_from_slice(&in_l[start..safe_end]);
            out_r[start..safe_end].copy_from_slice(&in_r[start..safe_end]);
            return;
        }
        let mut offset = start;
        while offset < safe_end {
            let chunk = (safe_end - offset).min(BLOCK_FRAMES);
            for i in 0..chunk {
                self.scratch_l[i] = sanitize_f32(in_l[offset + i]);
                self.scratch_r[i] = sanitize_f32(in_r[offset + i]);
            }
            self.process_scratch_chunk(chunk);
            for i in 0..chunk {
                out_l[offset + i] = sanitize_f32(self.scratch_l[i]);
                out_r[offset + i] = sanitize_f32(self.scratch_r[i]);
            }
            offset += chunk;
        }
    }

    pub fn process_offline_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
    }
}
