use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;

use super::types::{
    BandSoloMode, CUE_BUS_COUNT, ChannelCheckMode, ControlRoomError, CueBusConfig, CueBusId,
    CueSendRoute, KScaleMode, MONITOR_SLOT_COUNT, MonitorChannelLayout, MonitorSlotConfig,
    MonitorSlotId, TalkbackConfig,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlRoomTopology {
    pub slots: [MonitorSlotConfig; MONITOR_SLOT_COUNT],
    pub cues: [CueBusConfig; CUE_BUS_COUNT],
}

impl Default for ControlRoomTopology {
    fn default() -> Self {
        Self {
            slots: [
                MonitorSlotConfig::default_for(MonitorSlotId::SpeakerA),
                MonitorSlotConfig::default_for(MonitorSlotId::SpeakerB),
                MonitorSlotConfig::default_for(MonitorSlotId::SpeakerC),
                MonitorSlotConfig::default_for(MonitorSlotId::Headphones),
            ],
            cues: [
                CueBusConfig::default_for(CueBusId::CUE_1),
                CueBusConfig::default_for(CueBusId::CUE_2),
                CueBusConfig::default_for(CueBusId::CUE_3),
                CueBusConfig::default_for(CueBusId::CUE_4),
            ],
        }
    }
}

impl ControlRoomTopology {
    #[must_use]
    pub const fn slot(&self, id: MonitorSlotId) -> &MonitorSlotConfig {
        &self.slots[id.index()]
    }

    pub const fn slot_mut(&mut self, id: MonitorSlotId) -> &mut MonitorSlotConfig {
        &mut self.slots[id.index()]
    }

    pub fn cue(&self, id: CueBusId) -> Result<&CueBusConfig, ControlRoomError> {
        let valid = CueBusId::new(id.0)?;
        Ok(&self.cues[valid.index()])
    }

    pub fn cue_mut(&mut self, id: CueBusId) -> Result<&mut CueBusConfig, ControlRoomError> {
        let valid = CueBusId::new(id.0)?;
        Ok(&mut self.cues[valid.index()])
    }

    #[must_use]
    pub fn enabled_slot_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.enabled).count()
    }

    #[must_use]
    pub fn first_enabled_slot(&self) -> Option<MonitorSlotId> {
        self.slots
            .iter()
            .find(|slot| slot.enabled)
            .map(|slot| slot.slot_id)
    }

    pub fn upsert_cue_send(
        &mut self,
        bus_id: CueBusId,
        track_id: TrackId,
        route: CueSendRoute,
    ) -> Result<(), ControlRoomError> {
        route.validate()?;
        let cue = self.cue_mut(bus_id)?;
        cue.sends.insert(track_id, route);
        Ok(())
    }

    pub fn remove_cue_send(
        &mut self,
        bus_id: CueBusId,
        track_id: TrackId,
    ) -> Result<Option<CueSendRoute>, ControlRoomError> {
        let cue = self.cue_mut(bus_id)?;
        Ok(cue.sends.remove(&track_id))
    }

    #[must_use]
    pub fn routed_track_ids(&self) -> BTreeSet<TrackId> {
        let mut tracks = BTreeSet::new();
        for cue in &self.cues {
            for track_id in cue.sends.keys() {
                tracks.insert(*track_id);
            }
        }
        tracks
    }

    #[must_use]
    pub fn any_cue_solo(&self) -> bool {
        self.cues.iter().any(|cue| cue.enabled && cue.solo)
    }

    pub fn is_cue_effectively_audible(&self, bus_id: CueBusId) -> Result<bool, ControlRoomError> {
        let cue = self.cue(bus_id)?;
        if !cue.enabled || cue.muted {
            return Ok(false);
        }
        if self.any_cue_solo() {
            return Ok(cue.solo);
        }
        Ok(true)
    }

    pub fn is_cue_send_effectively_audible(
        &self,
        bus_id: CueBusId,
        track_id: TrackId,
    ) -> Result<bool, ControlRoomError> {
        if !self.is_cue_effectively_audible(bus_id)? {
            return Ok(false);
        }
        let cue = self.cue(bus_id)?;
        let Some(route) = cue.sends.get(&track_id) else {
            return Ok(false);
        };
        if !route.enabled || route.muted {
            return Ok(false);
        }
        let any_send_solo = cue
            .sends
            .values()
            .any(|candidate| candidate.enabled && candidate.solo);
        if any_send_solo {
            return Ok(route.solo);
        }
        Ok(true)
    }

    #[must_use]
    pub fn effective_cue_audibility(&self) -> [bool; CUE_BUS_COUNT] {
        let any_solo = self.any_cue_solo();
        let mut out = [false; CUE_BUS_COUNT];
        for (idx, cue) in self.cues.iter().enumerate() {
            out[idx] = cue.enabled && !cue.muted && (!any_solo || cue.solo);
        }
        out
    }

    #[must_use]
    pub fn effective_cue_talkback_targets(
        &self,
        config: &TalkbackConfig,
        talkback_active: bool,
    ) -> [bool; CUE_BUS_COUNT] {
        let mut targets = [false; CUE_BUS_COUNT];
        if !talkback_active {
            return targets;
        }
        for (idx, cue) in self.cues.iter().enumerate() {
            let bus_id = CueBusId::ALL[idx];
            targets[idx] = cue.enabled && cue.receive_talkback && config.targets_cue(bus_id);
        }
        targets
    }

    pub fn validate(&self) -> Result<(), ControlRoomError> {
        if self.enabled_slot_count() == 0 {
            return Err(ControlRoomError::CannotDisableLastSlot {
                slot: MonitorSlotId::SpeakerA,
            });
        }
        for (idx, slot) in self.slots.iter().enumerate() {
            let expected = MonitorSlotId::from_index(idx)?;
            if slot.slot_id != expected {
                return Err(ControlRoomError::InvalidMonitorSlot { index: idx });
            }
            slot.validate()?;
        }
        for (idx, cue) in self.cues.iter().enumerate() {
            let expected = CueBusId::ALL[idx];
            if cue.bus_id != expected {
                return Err(ControlRoomError::InvalidCueBusId { raw: cue.bus_id.0 });
            }
            cue.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut slots = [
            self.slots[0].sanitized(MonitorSlotId::SpeakerA),
            self.slots[1].sanitized(MonitorSlotId::SpeakerB),
            self.slots[2].sanitized(MonitorSlotId::SpeakerC),
            self.slots[3].sanitized(MonitorSlotId::Headphones),
        ];
        if !slots.iter().any(|slot| slot.enabled) {
            slots[0].enabled = true;
        }
        let cues = [
            self.cues[0].sanitized(CueBusId::CUE_1),
            self.cues[1].sanitized(CueBusId::CUE_2),
            self.cues[2].sanitized(CueBusId::CUE_3),
            self.cues[3].sanitized(CueBusId::CUE_4),
        ];
        Self { slots, cues }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveMonitorOutput {
    pub active_slot: MonitorSlotId,
    pub channel_layout: MonitorChannelLayout,
    pub is_muted: bool,
    pub effective_dim_db: f32,
    pub effective_gain_db: f32,
    pub delay_offset_ms: f32,
    pub effective_channel_check: ChannelCheckMode,
    pub band_solo: BandSoloMode,
    pub k_scale: KScaleMode,
    pub headphone_suite_active: bool,
    pub talkback_active: bool,
    pub cue_talkback_targets: [bool; CUE_BUS_COUNT],
    pub cue_audible: [bool; CUE_BUS_COUNT],
}
