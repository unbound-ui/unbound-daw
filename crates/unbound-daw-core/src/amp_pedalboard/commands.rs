use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::model::Project;

use super::model::{
    AmpHeadSpec, AmpPedalboardError, AmpPedalboardProjectState, AmpTopology, CabRigSpec,
    DualMicSpec, MAX_NORM_PARAM, MAX_PEDAL_SLOTS, MIN_NORM_PARAM, PedalKind, PedalSlotId,
    PedalSlotSpec, PedalZone, validate_amp_head, validate_cab_rig, validate_dual_mic,
    validate_finite_in_range, validate_project_amp_pedalboard,
};
use super::presets::{
    find_factory_amp_preset, load_project_amp_pedalboard, store_project_amp_pedalboard,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AmpPedalboardCommand {
    SetRigEnabled {
        track_id: TrackId,
        enabled: bool,
    },
    SetAmpTopology {
        track_id: TrackId,
        topology: AmpTopology,
        reset_to_topology_defaults: bool,
    },
    UpdateAmpHead {
        track_id: TrackId,
        amp_head: AmpHeadSpec,
    },
    SetAmpHeadBypass {
        track_id: TrackId,
        bypassed: bool,
    },
    UpdateCabRig {
        track_id: TrackId,
        cab_rig: CabRigSpec,
    },
    UpdateDualMic {
        track_id: TrackId,
        dual_mic: DualMicSpec,
    },
    SetCabBypass {
        track_id: TrackId,
        bypassed: bool,
    },
    SetOutputMixAndGain {
        track_id: TrackId,
        dry_wet_mix: f64,
        output_gain_db: f64,
    },
    AddPedal {
        track_id: TrackId,
        kind: PedalKind,
        zone: PedalZone,
        insert_index: Option<usize>,
    },
    RemovePedal {
        track_id: TrackId,
        slot_id: PedalSlotId,
    },
    ReorderPedal {
        track_id: TrackId,
        from_index: usize,
        to_index: usize,
    },
    MovePedalZone {
        track_id: TrackId,
        slot_id: PedalSlotId,
        zone: PedalZone,
    },
    SetPedalBypass {
        track_id: TrackId,
        slot_id: PedalSlotId,
        bypassed: bool,
    },
    SetPedalParam {
        track_id: TrackId,
        slot_id: PedalSlotId,
        key: String,
        value: f64,
    },
    LoadFactoryPreset {
        track_id: TrackId,
        preset_id: String,
    },
    ClearTrackRig {
        track_id: TrackId,
    },
}

impl AmpPedalboardCommand {
    pub const fn track_id(&self) -> TrackId {
        match self {
            Self::SetRigEnabled { track_id, .. }
            | Self::SetAmpTopology { track_id, .. }
            | Self::UpdateAmpHead { track_id, .. }
            | Self::SetAmpHeadBypass { track_id, .. }
            | Self::UpdateCabRig { track_id, .. }
            | Self::UpdateDualMic { track_id, .. }
            | Self::SetCabBypass { track_id, .. }
            | Self::SetOutputMixAndGain { track_id, .. }
            | Self::AddPedal { track_id, .. }
            | Self::RemovePedal { track_id, .. }
            | Self::ReorderPedal { track_id, .. }
            | Self::MovePedalZone { track_id, .. }
            | Self::SetPedalBypass { track_id, .. }
            | Self::SetPedalParam { track_id, .. }
            | Self::LoadFactoryPreset { track_id, .. }
            | Self::ClearTrackRig { track_id } => *track_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmpPedalboardUndoRecord {
    pub track_id: TrackId,
    pub command: AmpPedalboardCommand,
    pub before: AmpPedalboardProjectState,
    pub after: AmpPedalboardProjectState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmpPedalboardHistory {
    undo_stack: Vec<AmpPedalboardUndoRecord>,
    redo_stack: Vec<AmpPedalboardUndoRecord>,
    max_entries: usize,
}

impl AmpPedalboardHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &AmpPedalboardCommand,
    ) -> Result<AmpPedalboardUndoRecord, AmpPedalboardError> {
        let record = apply_amp_pedalboard_command(project, command)?;
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record.clone());
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AmpPedalboardUndoRecord>, AmpPedalboardError> {
        let Some(record) = self.undo_stack.pop() else {
            return Ok(None);
        };
        if let Err(err) = undo_amp_pedalboard_record(project, &record) {
            self.undo_stack.push(record);
            return Err(err);
        }
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<AmpPedalboardUndoRecord>, AmpPedalboardError> {
        let Some(record) = self.redo_stack.pop() else {
            return Ok(None);
        };
        if let Err(err) = redo_amp_pedalboard_record(project, &record) {
            self.redo_stack.push(record);
            return Err(err);
        }
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

pub fn apply_amp_pedalboard_command(
    project: &mut Project,
    command: &AmpPedalboardCommand,
) -> Result<AmpPedalboardUndoRecord, AmpPedalboardError> {
    let track_id = command.track_id();
    if !project.tracks.contains_key(&track_id) {
        return Err(AmpPedalboardError::TrackNotFound(track_id));
    }

    let before = load_project_amp_pedalboard(project)?;
    let mut after = before.clone();

    match command {
        AmpPedalboardCommand::SetRigEnabled { track_id, enabled } => {
            let rig = after.rigs.entry(*track_id).or_default();
            rig.enabled = *enabled;
        }
        AmpPedalboardCommand::SetAmpTopology {
            track_id,
            topology,
            reset_to_topology_defaults,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            if *reset_to_topology_defaults {
                rig.amp_head = AmpHeadSpec::for_topology(*topology);
            } else {
                rig.amp_head.topology = *topology;
            }
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::UpdateAmpHead { track_id, amp_head } => {
            validate_amp_head(amp_head)?;
            let rig = after.rigs.entry(*track_id).or_default();
            rig.amp_head = amp_head.clone();
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::SetAmpHeadBypass { track_id, bypassed } => {
            let rig = after.rigs.entry(*track_id).or_default();
            rig.amp_head.bypassed = *bypassed;
        }
        AmpPedalboardCommand::UpdateCabRig { track_id, cab_rig } => {
            validate_cab_rig(cab_rig)?;
            let rig = after.rigs.entry(*track_id).or_default();
            rig.cab_rig = cab_rig.clone();
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::UpdateDualMic { track_id, dual_mic } => {
            validate_dual_mic(dual_mic)?;
            let rig = after.rigs.entry(*track_id).or_default();
            rig.cab_rig.dual_mic = dual_mic.clone();
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::SetCabBypass { track_id, bypassed } => {
            let rig = after.rigs.entry(*track_id).or_default();
            rig.cab_rig.bypassed = *bypassed;
        }
        AmpPedalboardCommand::SetOutputMixAndGain {
            track_id,
            dry_wet_mix,
            output_gain_db,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            rig.dry_wet_mix = *dry_wet_mix;
            rig.output_gain_db = *output_gain_db;
        }
        AmpPedalboardCommand::AddPedal {
            track_id,
            kind,
            zone,
            insert_index,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            if rig.pedalboard.slots.len() >= MAX_PEDAL_SLOTS {
                return Err(AmpPedalboardError::PedalSlotLimitExceeded {
                    max_slots: MAX_PEDAL_SLOTS,
                });
            }
            let len = rig.pedalboard.slots.len();
            let target_idx = match insert_index {
                Some(idx) if *idx <= len => *idx,
                Some(idx) => {
                    return Err(AmpPedalboardError::PedalSlotOutOfBounds { index: *idx, len });
                }
                None => len,
            };
            let slot_id = rig.pedalboard.allocate_slot_id()?;
            let slot = PedalSlotSpec::with_defaults(slot_id, *kind, *zone);
            rig.pedalboard.slots.insert(target_idx, slot);
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::RemovePedal { track_id, slot_id } => {
            let rig = after.rigs.entry(*track_id).or_default();
            let Some(idx) = rig.pedalboard.find_slot_index(*slot_id) else {
                return Err(AmpPedalboardError::PedalSlotNotFound { slot_id: *slot_id });
            };
            rig.pedalboard.slots.remove(idx);
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::ReorderPedal {
            track_id,
            from_index,
            to_index,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            let len = rig.pedalboard.slots.len();
            if *from_index >= len {
                return Err(AmpPedalboardError::PedalSlotOutOfBounds {
                    index: *from_index,
                    len,
                });
            }
            if *to_index >= len {
                return Err(AmpPedalboardError::PedalSlotOutOfBounds {
                    index: *to_index,
                    len,
                });
            }
            if from_index != to_index {
                let item = rig.pedalboard.slots.remove(*from_index);
                rig.pedalboard.slots.insert(*to_index, item);
                rig.active_preset_id = None;
            }
        }
        AmpPedalboardCommand::MovePedalZone {
            track_id,
            slot_id,
            zone,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            let Some(idx) = rig.pedalboard.find_slot_index(*slot_id) else {
                return Err(AmpPedalboardError::PedalSlotNotFound { slot_id: *slot_id });
            };
            rig.pedalboard.slots[idx].zone = *zone;
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::SetPedalBypass {
            track_id,
            slot_id,
            bypassed,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            let Some(idx) = rig.pedalboard.find_slot_index(*slot_id) else {
                return Err(AmpPedalboardError::PedalSlotNotFound { slot_id: *slot_id });
            };
            rig.pedalboard.slots[idx].bypassed = *bypassed;
        }
        AmpPedalboardCommand::SetPedalParam {
            track_id,
            slot_id,
            key,
            value,
        } => {
            let rig = after.rigs.entry(*track_id).or_default();
            let Some(idx) = rig.pedalboard.find_slot_index(*slot_id) else {
                return Err(AmpPedalboardError::PedalSlotNotFound { slot_id: *slot_id });
            };
            let kind = rig.pedalboard.slots[idx].kind;
            if !kind.allowed_param_keys().contains(&key.as_str()) {
                return Err(AmpPedalboardError::InvalidPedalParamKey {
                    pedal_kind: kind,
                    key: key.clone(),
                });
            }
            validate_finite_in_range(
                &format!("pedal.{kind:?}.{key}"),
                *value,
                MIN_NORM_PARAM,
                MAX_NORM_PARAM,
            )?;
            rig.pedalboard.slots[idx].params.insert(key.clone(), *value);
            rig.active_preset_id = None;
        }
        AmpPedalboardCommand::LoadFactoryPreset {
            track_id,
            preset_id,
        } => {
            let Some(preset) = find_factory_amp_preset(preset_id) else {
                return Err(AmpPedalboardError::PresetNotFound {
                    preset_id: preset_id.clone(),
                });
            };
            after.rigs.insert(*track_id, preset.rig);
        }
        AmpPedalboardCommand::ClearTrackRig { track_id } => {
            after.rigs.remove(track_id);
        }
    }

    validate_project_amp_pedalboard(project, &after)?;
    store_project_amp_pedalboard(project, &after)?;

    Ok(AmpPedalboardUndoRecord {
        track_id,
        command: command.clone(),
        before,
        after,
    })
}

pub fn undo_amp_pedalboard_record(
    project: &mut Project,
    record: &AmpPedalboardUndoRecord,
) -> Result<(), AmpPedalboardError> {
    store_project_amp_pedalboard(project, &record.before)
}

pub fn redo_amp_pedalboard_record(
    project: &mut Project,
    record: &AmpPedalboardUndoRecord,
) -> Result<(), AmpPedalboardError> {
    store_project_amp_pedalboard(project, &record.after)
}
