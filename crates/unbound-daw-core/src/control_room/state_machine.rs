use serde::{Deserialize, Serialize};

use crate::id::TrackId;

use super::topology::{ControlRoomTopology, EffectiveMonitorOutput};
use super::types::{
    BandSoloMode, CUE_TARGET_MASK_ALL, ChannelCheckMode, ChannelMapping, ControlRoomError,
    CrossfeedPreset, CueBusId, CueSendRoute, DEFAULT_DIM_AMOUNT_DB, DEFAULT_MASTER_LEVEL_DB,
    HeadphoneSuiteConfig, KScaleMode, MAX_CLICK_LEVEL_DB, MAX_CROSSFEED_AMOUNT,
    MAX_CROSSFEED_ITD_US, MAX_CROSSFEED_SHADOW_HZ, MAX_CUE_LEVEL_DB, MAX_DIM_AMOUNT_DB,
    MAX_MASTER_LEVEL_DB, MAX_OUTPUT_PAIR_INDEX, MAX_SLOT_DELAY_MS, MAX_SLOT_TRIM_DB,
    MAX_TALKBACK_DEBOUNCE_MS, MAX_TALKBACK_DIM_DB, MIN_CLICK_LEVEL_DB, MIN_CROSSFEED_AMOUNT,
    MIN_CROSSFEED_ITD_US, MIN_CROSSFEED_SHADOW_HZ, MIN_CUE_LEVEL_DB, MIN_DIM_AMOUNT_DB,
    MIN_MASTER_LEVEL_DB, MIN_SLOT_DELAY_MS, MIN_SLOT_TRIM_DB, MIN_TALKBACK_DIM_DB,
    MonitorChannelLayout, MonitorSlotId, SpeakerSimProfile, TalkbackConfig, TalkbackMode,
    TalkbackState, clamp_finite, validate_finite_range,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorControllerState {
    pub topology: ControlRoomTopology,
    pub active_slot: MonitorSlotId,
    pub master_level_db: f32,
    pub dim_active: bool,
    pub dim_amount_db: f32,
    pub mute_active: bool,
    pub channel_check: ChannelCheckMode,
    pub band_solo: BandSoloMode,
    pub k_scale: KScaleMode,
    pub headphone_suite: HeadphoneSuiteConfig,
    pub talkback_config: TalkbackConfig,
    pub talkback_state: TalkbackState,
}

impl Default for MonitorControllerState {
    fn default() -> Self {
        Self {
            topology: ControlRoomTopology::default(),
            active_slot: MonitorSlotId::SpeakerA,
            master_level_db: DEFAULT_MASTER_LEVEL_DB,
            dim_active: false,
            dim_amount_db: DEFAULT_DIM_AMOUNT_DB,
            mute_active: false,
            channel_check: ChannelCheckMode::Stereo,
            band_solo: BandSoloMode::FullRange,
            k_scale: KScaleMode::K14,
            headphone_suite: HeadphoneSuiteConfig::default(),
            talkback_config: TalkbackConfig::default(),
            talkback_state: TalkbackState::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ControlRoomAction {
    SelectMonitorSlot(MonitorSlotId),
    SetSlotEnabled {
        slot: MonitorSlotId,
        enabled: bool,
    },
    SetSlotName {
        slot: MonitorSlotId,
        name: String,
    },
    SetSlotTrimDb {
        slot: MonitorSlotId,
        trim_db: f32,
    },
    SetSlotDelayOffsetMs {
        slot: MonitorSlotId,
        delay_offset_ms: f32,
    },
    SetSlotOutputPair {
        slot: MonitorSlotId,
        output_pair: u8,
    },
    SetSlotChannelMapping {
        slot: MonitorSlotId,
        mapping: ChannelMapping,
    },
    SetSlotChannelLayout {
        slot: MonitorSlotId,
        layout: MonitorChannelLayout,
    },
    SetSlotMonoFoldDefault {
        slot: MonitorSlotId,
        enabled: bool,
    },
    SetHeadphoneSuiteLinked(bool),
    SetMasterLevelDb(f32),
    SetDimActive(bool),
    ToggleDim,
    SetDimAmountDb(f32),
    SetMuteActive(bool),
    ToggleMute,
    SetChannelCheck(ChannelCheckMode),
    SetBandSolo(BandSoloMode),
    SetKScale(KScaleMode),
    SetCrossfeedPreset(CrossfeedPreset),
    SetCrossfeedParams {
        amount: f32,
        itd_us: f32,
        shadow_hz: f32,
    },
    SetSpeakerSimProfile(SpeakerSimProfile),
    SetCueEnabled {
        bus: CueBusId,
        enabled: bool,
    },
    SetCueName {
        bus: CueBusId,
        name: String,
    },
    SetCueLevelDb {
        bus: CueBusId,
        level_db: f32,
    },
    SetCueWetMix {
        bus: CueBusId,
        wet_mix: f32,
    },
    SetCueClick {
        bus: CueBusId,
        enabled: bool,
        level_db: f32,
    },
    SetCueReceiveTalkback {
        bus: CueBusId,
        receive: bool,
    },
    SetCueMute {
        bus: CueBusId,
        muted: bool,
    },
    SetCueSolo {
        bus: CueBusId,
        solo: bool,
    },
    UpsertCueSend {
        bus: CueBusId,
        track_id: TrackId,
        route: CueSendRoute,
    },
    RemoveCueSend {
        bus: CueBusId,
        track_id: TrackId,
    },
    SetTalkbackMode(TalkbackMode),
    SetTalkbackDimDb(f32),
    SetTalkbackCueTargetMask(u8),
    SetTalkbackMuteMainSpeakers(bool),
    SetTalkbackDebounceMs(u32),
    TalkbackPress {
        timestamp_ms: u64,
    },
    TalkbackRelease {
        timestamp_ms: u64,
    },
    TransportStateChanged {
        is_playing: bool,
        is_recording: bool,
    },
}

impl MonitorControllerState {
    pub fn validate(&self) -> Result<(), ControlRoomError> {
        self.topology.validate()?;
        if !self.topology.slot(self.active_slot).enabled {
            return Err(ControlRoomError::SlotDisabled {
                slot: self.active_slot,
            });
        }
        validate_finite_range(
            "master_level_db",
            self.master_level_db,
            MIN_MASTER_LEVEL_DB,
            MAX_MASTER_LEVEL_DB,
        )?;
        validate_finite_range(
            "dim_amount_db",
            self.dim_amount_db,
            MIN_DIM_AMOUNT_DB,
            MAX_DIM_AMOUNT_DB,
        )?;
        self.headphone_suite.validate()?;
        self.talkback_config.validate()?;
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let topology = self.topology.sanitized();
        let active_slot = if topology.slot(self.active_slot).enabled {
            self.active_slot
        } else {
            topology
                .first_enabled_slot()
                .unwrap_or(MonitorSlotId::SpeakerA)
        };
        let talkback_config = self.talkback_config.sanitized();
        let talkback_state = self.talkback_state.normalized_for(talkback_config.mode);
        Self {
            topology,
            active_slot,
            master_level_db: clamp_finite(
                self.master_level_db,
                MIN_MASTER_LEVEL_DB,
                MAX_MASTER_LEVEL_DB,
                DEFAULT_MASTER_LEVEL_DB,
            ),
            dim_active: self.dim_active,
            dim_amount_db: clamp_finite(
                self.dim_amount_db,
                MIN_DIM_AMOUNT_DB,
                MAX_DIM_AMOUNT_DB,
                DEFAULT_DIM_AMOUNT_DB,
            ),
            mute_active: self.mute_active,
            channel_check: self.channel_check,
            band_solo: self.band_solo,
            k_scale: self.k_scale,
            headphone_suite: self.headphone_suite.sanitized(),
            talkback_config,
            talkback_state,
        }
    }

    pub fn on_transport_state_changed(&mut self, is_playing: bool, is_recording: bool) {
        self.talkback_state.transport_playing = is_playing;
        self.talkback_state.transport_recording = is_recording;
        if self.talkback_config.mode == TalkbackMode::AutoOnStop {
            self.talkback_state.auto_on_stop_active = !(is_playing || is_recording);
        }
        self.talkback_state.recompute(self.talkback_config.mode);
    }

    #[must_use]
    pub fn effective_dim_db(&self) -> f32 {
        let speaker_talkback_mute = self.talkback_state.effective_active
            && self.talkback_config.mute_main_speakers
            && self.active_slot.is_speaker();
        if self.mute_active || speaker_talkback_mute {
            return f32::NEG_INFINITY;
        }
        let manual_dim = if self.dim_active {
            self.dim_amount_db
        } else {
            0.0
        };
        let talkback_dim = if self.talkback_state.effective_active {
            self.talkback_config.talkback_dim_db
        } else {
            0.0
        };
        manual_dim.min(talkback_dim)
    }

    #[must_use]
    pub fn evaluate_output(&self) -> EffectiveMonitorOutput {
        let slot = self.topology.slot(self.active_slot);
        let effective_dim_db = self.effective_dim_db();
        let is_muted = !effective_dim_db.is_finite() || self.master_level_db <= MIN_MASTER_LEVEL_DB;
        let effective_gain_db = if is_muted {
            f32::NEG_INFINITY
        } else {
            self.master_level_db + effective_dim_db + slot.trim_db
        };
        let effective_channel_check = if self.channel_check == ChannelCheckMode::Stereo
            && (slot.mono_fold_default || slot.channel_layout == MonitorChannelLayout::Mono)
        {
            ChannelCheckMode::MonoSum
        } else {
            self.channel_check
        };
        let headphone_suite_active =
            self.active_slot.is_headphones() && slot.headphone_suite_linked;
        let cue_talkback_targets = self.topology.effective_cue_talkback_targets(
            &self.talkback_config,
            self.talkback_state.effective_active,
        );
        let cue_audible = self.topology.effective_cue_audibility();
        EffectiveMonitorOutput {
            active_slot: self.active_slot,
            channel_layout: slot.channel_layout,
            is_muted,
            effective_dim_db,
            effective_gain_db,
            delay_offset_ms: slot.delay_offset_ms,
            effective_channel_check,
            band_solo: self.band_solo,
            k_scale: self.k_scale,
            headphone_suite_active,
            talkback_active: self.talkback_state.effective_active,
            cue_talkback_targets,
            cue_audible,
        }
    }

    pub fn apply(&mut self, action: ControlRoomAction) -> Result<(), ControlRoomError> {
        match action {
            ControlRoomAction::SelectMonitorSlot(slot) => {
                if !self.topology.slot(slot).enabled {
                    return Err(ControlRoomError::SlotDisabled { slot });
                }
                self.active_slot = slot;
            }
            ControlRoomAction::SetSlotEnabled { slot, enabled } => {
                if !enabled
                    && self.topology.slot(slot).enabled
                    && self.topology.enabled_slot_count() <= 1
                {
                    return Err(ControlRoomError::CannotDisableLastSlot { slot });
                }
                self.topology.slot_mut(slot).enabled = enabled;
                if !enabled
                    && self.active_slot == slot
                    && let Some(next_slot) = self.topology.first_enabled_slot()
                {
                    self.active_slot = next_slot;
                }
            }
            ControlRoomAction::SetSlotName { slot, name } => {
                let normalized = if name.trim().is_empty() {
                    slot.default_label().to_string()
                } else {
                    name
                };
                self.topology.slot_mut(slot).name = normalized;
            }
            ControlRoomAction::SetSlotTrimDb { slot, trim_db } => {
                let valid =
                    validate_finite_range("trim_db", trim_db, MIN_SLOT_TRIM_DB, MAX_SLOT_TRIM_DB)?;
                self.topology.slot_mut(slot).trim_db = valid;
            }
            ControlRoomAction::SetSlotDelayOffsetMs {
                slot,
                delay_offset_ms,
            } => {
                let valid = validate_finite_range(
                    "delay_offset_ms",
                    delay_offset_ms,
                    MIN_SLOT_DELAY_MS,
                    MAX_SLOT_DELAY_MS,
                )?;
                self.topology.slot_mut(slot).delay_offset_ms = valid;
            }
            ControlRoomAction::SetSlotOutputPair { slot, output_pair } => {
                if output_pair > MAX_OUTPUT_PAIR_INDEX {
                    return Err(ControlRoomError::InvalidOutputPair {
                        pair: output_pair,
                        max: MAX_OUTPUT_PAIR_INDEX,
                    });
                }
                let cfg = self.topology.slot_mut(slot);
                cfg.output_pair = output_pair;
                cfg.channel_mapping = ChannelMapping::from_output_pair(output_pair);
            }
            ControlRoomAction::SetSlotChannelMapping { slot, mapping } => {
                mapping.validate()?;
                self.topology.slot_mut(slot).channel_mapping = mapping;
            }
            ControlRoomAction::SetSlotChannelLayout { slot, layout } => {
                self.topology.slot_mut(slot).channel_layout = layout;
            }
            ControlRoomAction::SetSlotMonoFoldDefault { slot, enabled } => {
                self.topology.slot_mut(slot).mono_fold_default = enabled;
            }
            ControlRoomAction::SetHeadphoneSuiteLinked(linked) => {
                self.topology
                    .slot_mut(MonitorSlotId::Headphones)
                    .headphone_suite_linked = linked;
            }
            ControlRoomAction::SetMasterLevelDb(level_db) => {
                self.master_level_db = validate_finite_range(
                    "master_level_db",
                    level_db,
                    MIN_MASTER_LEVEL_DB,
                    MAX_MASTER_LEVEL_DB,
                )?;
            }
            ControlRoomAction::SetDimActive(active) => {
                self.dim_active = active;
            }
            ControlRoomAction::ToggleDim => {
                self.dim_active = !self.dim_active;
            }
            ControlRoomAction::SetDimAmountDb(amount_db) => {
                self.dim_amount_db = validate_finite_range(
                    "dim_amount_db",
                    amount_db,
                    MIN_DIM_AMOUNT_DB,
                    MAX_DIM_AMOUNT_DB,
                )?;
            }
            ControlRoomAction::SetMuteActive(active) => {
                self.mute_active = active;
            }
            ControlRoomAction::ToggleMute => {
                self.mute_active = !self.mute_active;
            }
            ControlRoomAction::SetChannelCheck(mode) => {
                self.channel_check = mode;
            }
            ControlRoomAction::SetBandSolo(mode) => {
                self.band_solo = mode;
            }
            ControlRoomAction::SetKScale(scale) => {
                self.k_scale = scale;
            }
            ControlRoomAction::SetCrossfeedPreset(preset) => {
                self.headphone_suite.apply_preset(preset);
            }
            ControlRoomAction::SetCrossfeedParams {
                amount,
                itd_us,
                shadow_hz,
            } => {
                let amount = validate_finite_range(
                    "crossfeed_amount",
                    amount,
                    MIN_CROSSFEED_AMOUNT,
                    MAX_CROSSFEED_AMOUNT,
                )?;
                let itd_us = validate_finite_range(
                    "itd_us",
                    itd_us,
                    MIN_CROSSFEED_ITD_US,
                    MAX_CROSSFEED_ITD_US,
                )?;
                let shadow_hz = validate_finite_range(
                    "shadow_hz",
                    shadow_hz,
                    MIN_CROSSFEED_SHADOW_HZ,
                    MAX_CROSSFEED_SHADOW_HZ,
                )?;
                self.headphone_suite.crossfeed_preset = CrossfeedPreset::Custom;
                self.headphone_suite.crossfeed_amount = amount;
                self.headphone_suite.itd_us = itd_us;
                self.headphone_suite.shadow_hz = shadow_hz;
            }
            ControlRoomAction::SetSpeakerSimProfile(profile) => {
                self.headphone_suite.speaker_sim = profile;
            }
            ControlRoomAction::SetCueEnabled { bus, enabled } => {
                self.topology.cue_mut(bus)?.enabled = enabled;
            }
            ControlRoomAction::SetCueName { bus, name } => {
                let cue = self.topology.cue_mut(bus)?;
                cue.name = if name.trim().is_empty() {
                    bus.default_label().to_string()
                } else {
                    name
                };
            }
            ControlRoomAction::SetCueLevelDb { bus, level_db } => {
                let valid = validate_finite_range(
                    "cue.level_db",
                    level_db,
                    MIN_CUE_LEVEL_DB,
                    MAX_CUE_LEVEL_DB,
                )?;
                self.topology.cue_mut(bus)?.level_db = valid;
            }
            ControlRoomAction::SetCueWetMix { bus, wet_mix } => {
                let valid = validate_finite_range("cue.wet_mix", wet_mix, 0.0, 1.0)?;
                self.topology.cue_mut(bus)?.wet_mix = valid;
            }
            ControlRoomAction::SetCueClick {
                bus,
                enabled,
                level_db,
            } => {
                let valid = validate_finite_range(
                    "cue.click_level_db",
                    level_db,
                    MIN_CLICK_LEVEL_DB,
                    MAX_CLICK_LEVEL_DB,
                )?;
                let cue = self.topology.cue_mut(bus)?;
                cue.click_enabled = enabled;
                cue.click_level_db = valid;
            }
            ControlRoomAction::SetCueReceiveTalkback { bus, receive } => {
                self.topology.cue_mut(bus)?.receive_talkback = receive;
            }
            ControlRoomAction::SetCueMute { bus, muted } => {
                self.topology.cue_mut(bus)?.muted = muted;
            }
            ControlRoomAction::SetCueSolo { bus, solo } => {
                self.topology.cue_mut(bus)?.solo = solo;
            }
            ControlRoomAction::UpsertCueSend {
                bus,
                track_id,
                route,
            } => {
                self.topology.upsert_cue_send(bus, track_id, route)?;
            }
            ControlRoomAction::RemoveCueSend { bus, track_id } => {
                let _ = self.topology.remove_cue_send(bus, track_id)?;
            }
            ControlRoomAction::SetTalkbackMode(mode) => {
                self.talkback_config.mode = mode;
                self.talkback_state.momentary_held = false;
                self.talkback_state.latched_active = false;
                self.talkback_state.auto_on_stop_active = mode == TalkbackMode::AutoOnStop
                    && !(self.talkback_state.transport_playing
                        || self.talkback_state.transport_recording);
                self.talkback_state.recompute(mode);
            }
            ControlRoomAction::SetTalkbackDimDb(dim_db) => {
                self.talkback_config.talkback_dim_db = validate_finite_range(
                    "talkback_dim_db",
                    dim_db,
                    MIN_TALKBACK_DIM_DB,
                    MAX_TALKBACK_DIM_DB,
                )?;
            }
            ControlRoomAction::SetTalkbackCueTargetMask(mask) => {
                if mask & !CUE_TARGET_MASK_ALL != 0 {
                    return Err(ControlRoomError::InvalidCueTargetMask { mask });
                }
                self.talkback_config.cue_target_mask = mask;
            }
            ControlRoomAction::SetTalkbackMuteMainSpeakers(mute) => {
                self.talkback_config.mute_main_speakers = mute;
            }
            ControlRoomAction::SetTalkbackDebounceMs(debounce_ms) => {
                if debounce_ms > MAX_TALKBACK_DEBOUNCE_MS {
                    return Err(ControlRoomError::InvalidDebounceMs {
                        debounce_ms,
                        max_ms: MAX_TALKBACK_DEBOUNCE_MS,
                    });
                }
                self.talkback_config.debounce_ms = debounce_ms;
            }
            ControlRoomAction::TalkbackPress { timestamp_ms } => {
                self.check_talkback_debounce(timestamp_ms)?;
                match self.talkback_config.mode {
                    TalkbackMode::Momentary => {
                        self.talkback_state.momentary_held = true;
                    }
                    TalkbackMode::Latch => {
                        self.talkback_state.latched_active = !self.talkback_state.latched_active;
                    }
                    TalkbackMode::AutoOnStop => {
                        if !(self.talkback_state.transport_playing
                            || self.talkback_state.transport_recording)
                        {
                            self.talkback_state.auto_on_stop_active =
                                !self.talkback_state.auto_on_stop_active;
                        }
                    }
                }
                self.talkback_state.last_toggle_timestamp_ms = Some(timestamp_ms);
                self.talkback_state.recompute(self.talkback_config.mode);
            }
            ControlRoomAction::TalkbackRelease { timestamp_ms } => {
                if self.talkback_config.mode == TalkbackMode::Momentary {
                    self.talkback_state.momentary_held = false;
                    self.talkback_state.last_toggle_timestamp_ms = Some(timestamp_ms);
                    self.talkback_state.recompute(self.talkback_config.mode);
                }
            }
            ControlRoomAction::TransportStateChanged {
                is_playing,
                is_recording,
            } => {
                self.on_transport_state_changed(is_playing, is_recording);
            }
        }
        Ok(())
    }

    fn check_talkback_debounce(&self, timestamp_ms: u64) -> Result<(), ControlRoomError> {
        let debounce_ms = self.talkback_config.debounce_ms;
        if debounce_ms == 0 {
            return Ok(());
        }
        if let Some(prev) = self.talkback_state.last_toggle_timestamp_ms {
            let elapsed_ms = timestamp_ms.saturating_sub(prev);
            if elapsed_ms < u64::from(debounce_ms) {
                return Err(ControlRoomError::TalkbackDebounceRejected {
                    elapsed_ms,
                    debounce_ms,
                });
            }
        }
        Ok(())
    }
}
