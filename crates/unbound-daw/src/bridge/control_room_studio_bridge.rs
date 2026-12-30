use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::control_room::{
    BandSoloMode as CoreBandSoloMode, ChannelCheckMode as CoreChannelCheckMode, ControlRoomError,
    CrossfeedPreset as CoreCrossfeedPreset, KScaleMode as CoreKScaleMode, MonitorControllerState,
    MonitorSlotId as CoreMonitorSlotId, SpeakerSimProfile as CoreSpeakerSimProfile,
    TalkbackMode as CoreTalkbackMode,
};
use unbound_daw_core::control_room_studio_bridge::save_project_control_room_state;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::nodes::control_room_monitor::ControlRoomMonitorTelemetrySnapshot;

use crate::views::control_room_ui::view_model::{
    BandSoloMode as UiBandSoloMode, ChannelCheckMode as UiChannelCheckMode,
    ControlRoomAction as UiControlRoomAction, ControlRoomViewState, KMeterTelemetry,
    KScaleMode as UiKScaleMode, MonitorSlotId as UiMonitorSlotId, TalkbackMode as UiTalkbackMode,
};
use crate::views::headphone_cue_ui::view_model::{
    CrossfeedPreset as UiCrossfeedPreset, HeadphoneCueAction, HeadphoneCueState,
    MonitorSimMode as UiMonitorSimMode,
};

#[must_use]
pub const fn map_slot_core_to_ui(slot: CoreMonitorSlotId) -> UiMonitorSlotId {
    match slot {
        CoreMonitorSlotId::SpeakerA => UiMonitorSlotId::SpeakerA,
        CoreMonitorSlotId::SpeakerB => UiMonitorSlotId::SpeakerB,
        CoreMonitorSlotId::SpeakerC => UiMonitorSlotId::SpeakerC,
        CoreMonitorSlotId::Headphones => UiMonitorSlotId::Headphones,
    }
}

#[must_use]
pub const fn map_slot_ui_to_core(slot: UiMonitorSlotId) -> CoreMonitorSlotId {
    match slot {
        UiMonitorSlotId::SpeakerA => CoreMonitorSlotId::SpeakerA,
        UiMonitorSlotId::SpeakerB => CoreMonitorSlotId::SpeakerB,
        UiMonitorSlotId::SpeakerC => CoreMonitorSlotId::SpeakerC,
        UiMonitorSlotId::Headphones => CoreMonitorSlotId::Headphones,
    }
}

#[must_use]
pub const fn map_channel_check_core_to_ui(mode: CoreChannelCheckMode) -> UiChannelCheckMode {
    match mode {
        CoreChannelCheckMode::Stereo => UiChannelCheckMode::Stereo,
        CoreChannelCheckMode::MonoSum => UiChannelCheckMode::MonoSum,
        CoreChannelCheckMode::LeftOnly | CoreChannelCheckMode::RightOnly => {
            UiChannelCheckMode::MonoSum
        }
        CoreChannelCheckMode::SideDiff => UiChannelCheckMode::SideDiff,
        CoreChannelCheckMode::PolarityInvertLeft | CoreChannelCheckMode::PolarityInvertRight => {
            UiChannelCheckMode::PolarityInvertLeft
        }
        CoreChannelCheckMode::SwapLR => UiChannelCheckMode::SwapLR,
    }
}

#[must_use]
pub const fn map_channel_check_ui_to_core(mode: UiChannelCheckMode) -> CoreChannelCheckMode {
    match mode {
        UiChannelCheckMode::Stereo => CoreChannelCheckMode::Stereo,
        UiChannelCheckMode::MonoSum => CoreChannelCheckMode::MonoSum,
        UiChannelCheckMode::SideDiff => CoreChannelCheckMode::SideDiff,
        UiChannelCheckMode::PolarityInvertLeft => CoreChannelCheckMode::PolarityInvertLeft,
        UiChannelCheckMode::SwapLR => CoreChannelCheckMode::SwapLR,
    }
}

#[must_use]
pub const fn map_band_solo_core_to_ui(mode: CoreBandSoloMode) -> UiBandSoloMode {
    match mode {
        CoreBandSoloMode::FullRange => UiBandSoloMode::FullRange,
        CoreBandSoloMode::Sub => UiBandSoloMode::Sub,
        CoreBandSoloMode::LowMid => UiBandSoloMode::LowMid,
        CoreBandSoloMode::HighMid => UiBandSoloMode::HighMid,
        CoreBandSoloMode::Air => UiBandSoloMode::Air,
    }
}

#[must_use]
pub const fn map_band_solo_ui_to_core(mode: UiBandSoloMode) -> CoreBandSoloMode {
    match mode {
        UiBandSoloMode::FullRange => CoreBandSoloMode::FullRange,
        UiBandSoloMode::Sub => CoreBandSoloMode::Sub,
        UiBandSoloMode::LowMid => CoreBandSoloMode::LowMid,
        UiBandSoloMode::HighMid => CoreBandSoloMode::HighMid,
        UiBandSoloMode::Air => CoreBandSoloMode::Air,
    }
}

#[must_use]
pub const fn map_k_scale_core_to_ui(scale: CoreKScaleMode) -> UiKScaleMode {
    match scale {
        CoreKScaleMode::K12 => UiKScaleMode::K12,
        CoreKScaleMode::K14 => UiKScaleMode::K14,
        CoreKScaleMode::K20 => UiKScaleMode::K20,
    }
}

#[must_use]
pub const fn map_k_scale_ui_to_core(scale: UiKScaleMode) -> CoreKScaleMode {
    match scale {
        UiKScaleMode::K12 => CoreKScaleMode::K12,
        UiKScaleMode::K14 => CoreKScaleMode::K14,
        UiKScaleMode::K20 => CoreKScaleMode::K20,
    }
}

#[must_use]
pub const fn map_talkback_mode_core_to_ui(mode: CoreTalkbackMode) -> UiTalkbackMode {
    match mode {
        CoreTalkbackMode::Momentary => UiTalkbackMode::Momentary,
        CoreTalkbackMode::Latch => UiTalkbackMode::Latch,
        CoreTalkbackMode::AutoOnStop => UiTalkbackMode::AutoOnStop,
    }
}

#[must_use]
pub const fn map_talkback_mode_ui_to_core(mode: UiTalkbackMode) -> CoreTalkbackMode {
    match mode {
        UiTalkbackMode::Momentary => CoreTalkbackMode::Momentary,
        UiTalkbackMode::Latch => CoreTalkbackMode::Latch,
        UiTalkbackMode::AutoOnStop => CoreTalkbackMode::AutoOnStop,
    }
}

#[must_use]
pub const fn map_crossfeed_preset_core_to_ui(preset: CoreCrossfeedPreset) -> UiCrossfeedPreset {
    match preset {
        CoreCrossfeedPreset::Off => UiCrossfeedPreset::Off,
        CoreCrossfeedPreset::LightNearfield => UiCrossfeedPreset::LightNearfield,
        CoreCrossfeedPreset::StandardStudio | CoreCrossfeedPreset::Custom => {
            UiCrossfeedPreset::StandardStudio
        }
        CoreCrossfeedPreset::WideNatural => UiCrossfeedPreset::WideNatural,
    }
}

#[must_use]
pub const fn map_crossfeed_preset_ui_to_core(preset: UiCrossfeedPreset) -> CoreCrossfeedPreset {
    match preset {
        UiCrossfeedPreset::Off => CoreCrossfeedPreset::Off,
        UiCrossfeedPreset::LightNearfield => CoreCrossfeedPreset::LightNearfield,
        UiCrossfeedPreset::StandardStudio => CoreCrossfeedPreset::StandardStudio,
        UiCrossfeedPreset::WideNatural => CoreCrossfeedPreset::WideNatural,
    }
}

#[must_use]
pub const fn map_speaker_sim_core_to_ui(profile: CoreSpeakerSimProfile) -> UiMonitorSimMode {
    match profile {
        CoreSpeakerSimProfile::Bypass | CoreSpeakerSimProfile::NearfieldStudio => {
            UiMonitorSimMode::Nearfield
        }
        CoreSpeakerSimProfile::CarCabin => UiMonitorSimMode::MainConsole,
        CoreSpeakerSimProfile::Smartphone => UiMonitorSimMode::MonoCube,
        CoreSpeakerSimProfile::ClubPa => UiMonitorSimMode::ConsumerDevice,
    }
}

#[must_use]
pub const fn map_speaker_sim_ui_to_core(mode: UiMonitorSimMode) -> CoreSpeakerSimProfile {
    match mode {
        UiMonitorSimMode::Nearfield => CoreSpeakerSimProfile::NearfieldStudio,
        UiMonitorSimMode::MainConsole => CoreSpeakerSimProfile::CarCabin,
        UiMonitorSimMode::MonoCube => CoreSpeakerSimProfile::Smartphone,
        UiMonitorSimMode::ConsumerDevice => CoreSpeakerSimProfile::ClubPa,
    }
}

fn sanitize_range(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

pub struct ControlRoomLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    rms_left_bits: AtomicU32,
    rms_right_bits: AtomicU32,
    peak_left_bits: AtomicU32,
    peak_right_bits: AtomicU32,
    correlation_bits: AtomicU32,
    flags: AtomicU8,
}

impl Default for ControlRoomLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ControlRoomLockFreeBridge {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            rms_left_bits: AtomicU32::new((-96.0_f32).to_bits()),
            rms_right_bits: AtomicU32::new((-96.0_f32).to_bits()),
            peak_left_bits: AtomicU32::new((-96.0_f32).to_bits()),
            peak_right_bits: AtomicU32::new((-96.0_f32).to_bits()),
            correlation_bits: AtomicU32::new((1.0_f32).to_bits()),
            flags: AtomicU8::new(0),
        }
    }

    pub fn notify_param_change(&self) -> u64 {
        self.param_revision.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    pub fn publish_telemetry_rt(&self, snapshot: &ControlRoomMonitorTelemetrySnapshot) {
        self.rms_left_bits
            .store(snapshot.meter.left_rms_dbfs.to_bits(), Ordering::Relaxed);
        self.rms_right_bits
            .store(snapshot.meter.right_rms_dbfs.to_bits(), Ordering::Relaxed);
        self.peak_left_bits
            .store(snapshot.meter.left_peak_dbfs.to_bits(), Ordering::Relaxed);
        self.peak_right_bits
            .store(snapshot.meter.right_peak_dbfs.to_bits(), Ordering::Relaxed);
        self.correlation_bits
            .store(snapshot.meter.correlation.to_bits(), Ordering::Relaxed);
        let mut f = 0u8;
        if snapshot.dim_active {
            f |= 1;
        }
        if snapshot.mute_active {
            f |= 2;
        }
        if snapshot.talkback_active {
            f |= 4;
        }
        self.flags.store(f, Ordering::Relaxed);
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn apply_atomic_telemetry_to_views(
        &self,
        matrix: &mut ControlRoomViewState,
        cue: &mut HeadphoneCueState,
    ) {
        let _seq = self.telemetry_sequence.load(Ordering::Acquire);
        let rms_l = sanitize_range(
            f32::from_bits(self.rms_left_bits.load(Ordering::Relaxed)),
            -96.0,
            6.0,
            -96.0,
        );
        let rms_r = sanitize_range(
            f32::from_bits(self.rms_right_bits.load(Ordering::Relaxed)),
            -96.0,
            6.0,
            -96.0,
        );
        let peak_l = sanitize_range(
            f32::from_bits(self.peak_left_bits.load(Ordering::Relaxed)),
            -96.0,
            6.0,
            -96.0,
        );
        let peak_r = sanitize_range(
            f32::from_bits(self.peak_right_bits.load(Ordering::Relaxed)),
            -96.0,
            6.0,
            -96.0,
        );
        let corr = sanitize_range(
            f32::from_bits(self.correlation_bits.load(Ordering::Relaxed)),
            -1.0,
            1.0,
            0.0,
        );
        let flags = self.flags.load(Ordering::Relaxed);
        matrix.apply_action(UiControlRoomAction::UpdateMeterTelemetry(KMeterTelemetry {
            rms_left_dbfs: rms_l,
            rms_right_dbfs: rms_r,
            peak_left_dbfs: peak_l,
            peak_right_dbfs: peak_r,
            peak_hold_left_dbfs: peak_l.max(matrix.meter.peak_hold_left_dbfs),
            peak_hold_right_dbfs: peak_r.max(matrix.meter.peak_hold_right_dbfs),
            correlation: corr,
            clip_left: peak_l >= -0.05,
            clip_right: peak_r >= -0.05,
        }));
        cue.global_talkback_live = (flags & 4) != 0;
        cue.crossfeed.left_energy = ((rms_l + 60.0) / 60.0).clamp(0.0, 1.0);
        cue.crossfeed.right_energy = ((rms_r + 60.0) / 60.0).clamp(0.0, 1.0);
        cue.crossfeed.correlation = corr;
    }
}

pub fn sync_views_from_core_state(
    core: &MonitorControllerState,
    matrix: &mut ControlRoomViewState,
    cue: &mut HeadphoneCueState,
) {
    let clean = core.sanitized();
    matrix.active_slot = map_slot_core_to_ui(clean.active_slot);
    for idx in 0..matrix.slots.len() {
        matrix.slots[idx].trim_db = clean.topology.slots[idx].trim_db;
    }
    matrix.master_level_db = clean.master_level_db;
    matrix.dim_active = clean.dim_active;
    matrix.dim_amount_db = clean.dim_amount_db;
    matrix.mute_active = clean.mute_active;
    matrix.channel_check = map_channel_check_core_to_ui(clean.channel_check);
    matrix.band_solo = map_band_solo_core_to_ui(clean.band_solo);
    matrix.k_scale = map_k_scale_core_to_ui(clean.k_scale);
    matrix.talkback.mode = map_talkback_mode_core_to_ui(clean.talkback_config.mode);
    matrix.talkback.active = clean.talkback_state.effective_active;
    matrix.talkback.talkback_dim_db = clean.talkback_config.talkback_dim_db;
    matrix.talkback.cue_target_mask = clean.talkback_config.cue_target_mask;

    cue.global_talkback_live = clean.talkback_state.effective_active;
    for idx in 0..cue.cues.len() {
        let src = &clean.topology.cues[idx];
        cue.cues[idx].enabled = src.enabled;
        cue.cues[idx].send_level_db = src.level_db;
        cue.cues[idx].wet_mix = src.wet_mix;
        cue.cues[idx].click_enabled = src.click_enabled;
        cue.cues[idx].click_level_db = src.click_level_db;
        cue.cues[idx].receive_talkback = src.receive_talkback;
        cue.cues[idx].mute = src.muted;
        cue.cues[idx].solo = src.solo;
    }
    let hp = &clean.headphone_suite;
    cue.crossfeed.preset = map_crossfeed_preset_core_to_ui(hp.crossfeed_preset);
    cue.crossfeed.enabled =
        hp.crossfeed_preset != CoreCrossfeedPreset::Off && hp.crossfeed_amount > 0.001;
    cue.crossfeed.feed_amount = hp.crossfeed_amount.clamp(0.0, 1.0);
    cue.crossfeed.binaural_delay_us = hp.itd_us.clamp(150.0, 450.0);
    cue.crossfeed.cutoff_hz = hp.shadow_hz.clamp(650.0, 900.0);
    cue.monitor_sim_enabled = hp.speaker_sim != CoreSpeakerSimProfile::Bypass;
    cue.monitor_sim_mode = map_speaker_sim_core_to_ui(hp.speaker_sim);
}

pub fn feed_telemetry_snapshot_to_views(
    snapshot: &ControlRoomMonitorTelemetrySnapshot,
    matrix: &mut ControlRoomViewState,
    cue: &mut HeadphoneCueState,
) {
    let rms_l = sanitize_range(snapshot.meter.left_rms_dbfs, -96.0, 6.0, -96.0);
    let rms_r = sanitize_range(snapshot.meter.right_rms_dbfs, -96.0, 6.0, -96.0);
    let peak_l = sanitize_range(snapshot.meter.left_peak_dbfs, -96.0, 6.0, -96.0);
    let peak_r = sanitize_range(snapshot.meter.right_peak_dbfs, -96.0, 6.0, -96.0);
    let corr = sanitize_range(snapshot.meter.correlation, -1.0, 1.0, 0.0);
    matrix.apply_action(UiControlRoomAction::UpdateMeterTelemetry(KMeterTelemetry {
        rms_left_dbfs: rms_l,
        rms_right_dbfs: rms_r,
        peak_left_dbfs: peak_l,
        peak_right_dbfs: peak_r,
        peak_hold_left_dbfs: peak_l.max(matrix.meter.peak_hold_left_dbfs),
        peak_hold_right_dbfs: peak_r.max(matrix.meter.peak_hold_right_dbfs),
        correlation: corr,
        clip_left: peak_l >= -0.05,
        clip_right: peak_r >= -0.05,
    }));
    cue.global_talkback_live = snapshot.talkback_active;
    cue.crossfeed.left_energy = snapshot.headphone.peak_left.clamp(0.0, 1.0);
    cue.crossfeed.right_energy = snapshot.headphone.peak_right.clamp(0.0, 1.0);
    cue.crossfeed.correlation = sanitize_range(snapshot.headphone.correlation, -1.0, 1.0, corr);
}

pub fn apply_control_room_action_to_core(
    core: &mut MonitorControllerState,
    matrix: &mut ControlRoomViewState,
    action: UiControlRoomAction,
) {
    matrix.apply_action(action);
    core.active_slot = map_slot_ui_to_core(matrix.active_slot);
    for idx in 0..matrix.slots.len() {
        core.topology.slots[idx].trim_db = matrix.slots[idx].trim_db;
    }
    core.master_level_db = matrix.master_level_db;
    core.dim_active = matrix.dim_active;
    core.dim_amount_db = matrix.dim_amount_db;
    core.mute_active = matrix.mute_active;
    core.channel_check = map_channel_check_ui_to_core(matrix.channel_check);
    core.band_solo = map_band_solo_ui_to_core(matrix.band_solo);
    core.k_scale = map_k_scale_ui_to_core(matrix.k_scale);
    core.talkback_config.mode = map_talkback_mode_ui_to_core(matrix.talkback.mode);
    core.talkback_config.talkback_dim_db = matrix.talkback.talkback_dim_db;
    core.talkback_config.cue_target_mask = matrix.talkback.cue_target_mask;
    core.talkback_state.effective_active = matrix.talkback.is_effectively_active();
    *core = core.sanitized();
}

pub fn apply_headphone_cue_action_to_core(
    core: &mut MonitorControllerState,
    cue: &mut HeadphoneCueState,
    action: HeadphoneCueAction,
) {
    cue.apply_action(action);
    for idx in 0..cue.cues.len() {
        let src = &cue.cues[idx];
        let dst = &mut core.topology.cues[idx];
        dst.enabled = src.enabled;
        dst.level_db = src.send_level_db;
        dst.wet_mix = src.wet_mix;
        dst.click_enabled = src.click_enabled;
        dst.click_level_db = src.click_level_db;
        dst.receive_talkback = src.receive_talkback;
        dst.muted = src.mute;
        dst.solo = src.solo;
    }
    core.headphone_suite.crossfeed_preset = if cue.crossfeed.enabled {
        map_crossfeed_preset_ui_to_core(cue.crossfeed.preset)
    } else {
        CoreCrossfeedPreset::Off
    };
    core.headphone_suite.crossfeed_amount = cue.crossfeed.feed_amount;
    core.headphone_suite.itd_us = cue.crossfeed.binaural_delay_us;
    core.headphone_suite.shadow_hz = cue.crossfeed.cutoff_hz;
    core.headphone_suite.speaker_sim = if cue.monitor_sim_enabled {
        map_speaker_sim_ui_to_core(cue.monitor_sim_mode)
    } else {
        CoreSpeakerSimProfile::Bypass
    };
    core.talkback_state.effective_active = cue.global_talkback_live;
    *core = core.sanitized();
}

pub fn dispatch_control_room_action_bridged(
    project: &mut Project,
    core: &mut MonitorControllerState,
    matrix: &mut ControlRoomViewState,
    cue: &mut HeadphoneCueState,
    bridge: &ControlRoomLockFreeBridge,
    action: UiControlRoomAction,
) -> Result<u64, ControlRoomError> {
    apply_control_room_action_to_core(core, matrix, action);
    sync_views_from_core_state(core, matrix, cue);
    let checksum = save_project_control_room_state(project, core)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}

pub fn dispatch_headphone_cue_action_bridged(
    project: &mut Project,
    core: &mut MonitorControllerState,
    matrix: &mut ControlRoomViewState,
    cue: &mut HeadphoneCueState,
    bridge: &ControlRoomLockFreeBridge,
    action: HeadphoneCueAction,
) -> Result<u64, ControlRoomError> {
    apply_headphone_cue_action_to_core(core, cue, action);
    sync_views_from_core_state(core, matrix, cue);
    let checksum = save_project_control_room_state(project, core)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}
