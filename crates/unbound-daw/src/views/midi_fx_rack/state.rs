use std::collections::BTreeSet;

use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::midi_fx::{
    ArpMode, ChordPreset, MAX_ARP_OCTAVES, MAX_CHORD_INVERSION, MAX_GATE_RATIO, MAX_MIDI_FX_SLOTS,
    MAX_NOTE_REPEATS, MAX_STRUM_FRAMES, MAX_SWING_AMOUNT, MAX_VELOCITY_DECAY, MAX_VELOCITY_VALUE,
    MIN_ARP_OCTAVES, MIN_CHORD_INVERSION, MIN_GATE_RATIO, MIN_SWING_AMOUNT, MIN_VELOCITY_VALUE,
    MidiFxError, MidiFxKind, MidiFxParams, MidiFxSlot, MidiFxSlotId, PitchClass, ScaleSnapMode,
    ScaleType, StrumDirection, SyncRate, TrackMidiFxRack, VelocityCurveMode, track_midi_fx_rack,
    validate_midi_fx_params,
};
use unbound_daw_core::model::Project;
use unbound_ui::theme::ThemeKind;

use crate::views::midi_fx_rack::copy::{COPY_STATUS_READY, effect_kind_label};
use crate::views::midi_fx_rack::types::MidiFxRackAction;

#[derive(Debug, Clone)]
pub struct MidiFxRackViewState {
    pub track_id: TrackId,
    pub track_name: String,
    pub rack: TrackMidiFxRack,
    pub selected_slot_id: Option<MidiFxSlotId>,
    pub collapsed_slots: BTreeSet<MidiFxSlotId>,
    pub next_slot_id: u64,
    pub theme: ThemeKind,
    pub status_message: String,
}

impl Default for MidiFxRackViewState {
    fn default() -> Self {
        Self::new(TrackId::new(1), "主合成器")
    }
}

impl MidiFxRackViewState {
    pub fn new(track_id: TrackId, track_name: impl Into<String>) -> Self {
        Self {
            track_id,
            track_name: track_name.into(),
            rack: TrackMidiFxRack::default(),
            selected_slot_id: None,
            collapsed_slots: BTreeSet::new(),
            next_slot_id: 1,
            theme: ThemeKind::Dark,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    pub fn with_default_chain(mut self) -> Self {
        for kind in MidiFxKind::ALL {
            let _ = self.apply_action(MidiFxRackAction::AddEffect(kind));
        }
        self.status_message = COPY_STATUS_READY.to_string();
        self
    }

    pub fn sync_from_project(&mut self, project: &Project) -> Result<(), MidiFxError> {
        self.rack = track_midi_fx_rack(project, self.track_id)?;
        let max_id = self
            .rack
            .slots
            .iter()
            .map(|s| s.id.get())
            .max()
            .unwrap_or(0);
        self.next_slot_id = self.next_slot_id.max(max_id.saturating_add(1));
        if let Some(sel) = self.selected_slot_id
            && !self.rack.slots.iter().any(|s| s.id == sel)
        {
            self.selected_slot_id = self.rack.slots.first().map(|s| s.id);
        }
        Ok(())
    }

    pub fn active_slot_count(&self) -> usize {
        if self.rack.bypass {
            0
        } else {
            self.rack.slots.iter().filter(|s| !s.bypass).count()
        }
    }

    pub fn is_slot_collapsed(&self, slot_id: MidiFxSlotId) -> bool {
        self.collapsed_slots.contains(&slot_id)
    }

    pub fn apply_action(&mut self, action: MidiFxRackAction) -> Result<bool, MidiFxError> {
        match action {
            MidiFxRackAction::ToggleRackBypass => {
                self.rack.bypass = !self.rack.bypass;
                self.status_message = if self.rack.bypass {
                    "已旁通整条 MIDI 效果器机架".to_string()
                } else {
                    "已恢复启用 MIDI 效果器机架".to_string()
                };
                Ok(true)
            }
            MidiFxRackAction::PrintToMidiClip => {
                self.status_message = "已请求烘焙效果链为 MIDI 片段".to_string();
                Ok(true)
            }
            MidiFxRackAction::ClearRack => {
                if self.rack.slots.is_empty() && !self.rack.bypass {
                    return Ok(false);
                }
                self.rack = TrackMidiFxRack::default();
                self.selected_slot_id = None;
                self.collapsed_slots.clear();
                self.status_message = "已清空当前轨道的 MIDI 效果器".to_string();
                Ok(true)
            }
            MidiFxRackAction::AddEffect(kind) => {
                if self.rack.slots.len() >= MAX_MIDI_FX_SLOTS {
                    self.status_message = format!("已达槽位上限（{MAX_MIDI_FX_SLOTS} 个）");
                    return Err(MidiFxError::RackCapacityExceeded {
                        track_id: self.track_id,
                        count: self.rack.slots.len() + 1,
                        max: MAX_MIDI_FX_SLOTS,
                    });
                }
                let id = MidiFxSlotId::new(self.next_slot_id);
                self.next_slot_id = self.next_slot_id.saturating_add(1);
                let slot = MidiFxSlot::new(id, MidiFxParams::default_for(kind));
                self.rack.slots.push(slot);
                self.selected_slot_id = Some(id);
                self.status_message = format!("已添加效果器：{}", effect_kind_label(kind));
                Ok(true)
            }
            MidiFxRackAction::RemoveSlot(slot_id) => {
                let Some(pos) = self.rack.slots.iter().position(|s| s.id == slot_id) else {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                };
                let removed = self.rack.slots.remove(pos);
                self.collapsed_slots.remove(&slot_id);
                if self.selected_slot_id == Some(slot_id) {
                    self.selected_slot_id = self.rack.slots.first().map(|s| s.id);
                }
                self.status_message =
                    format!("已移除效果器：{}", effect_kind_label(removed.kind()));
                Ok(true)
            }
            MidiFxRackAction::MoveSlotUp(slot_id) => {
                let Some(pos) = self.rack.slots.iter().position(|s| s.id == slot_id) else {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                };
                if pos == 0 {
                    return Ok(false);
                }
                self.rack.slots.swap(pos, pos - 1);
                self.status_message = "已上移效果器槽位".to_string();
                Ok(true)
            }
            MidiFxRackAction::MoveSlotDown(slot_id) => {
                let Some(pos) = self.rack.slots.iter().position(|s| s.id == slot_id) else {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                };
                if pos + 1 >= self.rack.slots.len() {
                    return Ok(false);
                }
                self.rack.slots.swap(pos, pos + 1);
                self.status_message = "已下移效果器槽位".to_string();
                Ok(true)
            }
            MidiFxRackAction::ToggleSlotBypass(slot_id) => {
                let Some(slot) = self.rack.slots.iter_mut().find(|s| s.id == slot_id) else {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                };
                slot.bypass = !slot.bypass;
                self.status_message = if slot.bypass {
                    format!("已旁通：{}", effect_kind_label(slot.kind()))
                } else {
                    format!("已启用：{}", effect_kind_label(slot.kind()))
                };
                Ok(true)
            }
            MidiFxRackAction::ToggleSlotCollapsed(slot_id) => {
                if !self.rack.slots.iter().any(|s| s.id == slot_id) {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                }
                if !self.collapsed_slots.insert(slot_id) {
                    self.collapsed_slots.remove(&slot_id);
                }
                Ok(true)
            }
            MidiFxRackAction::SelectSlot(slot_id) => {
                if !self.rack.slots.iter().any(|s| s.id == slot_id) {
                    return Err(MidiFxError::SlotNotFound {
                        track_id: self.track_id,
                        slot_id,
                    });
                }
                self.selected_slot_id = Some(slot_id);
                Ok(true)
            }
            other => self.apply_param_action(other),
        }
    }

    fn apply_param_action(&mut self, action: MidiFxRackAction) -> Result<bool, MidiFxError> {
        let slot_id = match action {
            MidiFxRackAction::CycleArpMode(id)
            | MidiFxRackAction::StepArpOctaves { slot_id: id, .. }
            | MidiFxRackAction::CycleArpRate(id)
            | MidiFxRackAction::StepArpGate { slot_id: id, .. }
            | MidiFxRackAction::ToggleArpHold(id)
            | MidiFxRackAction::StepArpSwing { slot_id: id, .. }
            | MidiFxRackAction::CycleChordPreset(id)
            | MidiFxRackAction::StepChordInversion { slot_id: id, .. }
            | MidiFxRackAction::StepChordStrum { slot_id: id, .. }
            | MidiFxRackAction::CycleChordStrumDir(id)
            | MidiFxRackAction::StepChordDecay { slot_id: id, .. }
            | MidiFxRackAction::CycleScaleRoot(id)
            | MidiFxRackAction::CycleScaleType(id)
            | MidiFxRackAction::CycleScaleSnapMode(id)
            | MidiFxRackAction::CycleRepeatRate(id)
            | MidiFxRackAction::ToggleRepeatTriplet(id)
            | MidiFxRackAction::StepRepeatGate { slot_id: id, .. }
            | MidiFxRackAction::StepRepeatSlope { slot_id: id, .. }
            | MidiFxRackAction::StepRepeatMax { slot_id: id, .. }
            | MidiFxRackAction::CycleVelocityMode(id)
            | MidiFxRackAction::StepVelocityCurve { slot_id: id, .. }
            | MidiFxRackAction::StepVelocityFixed { slot_id: id, .. }
            | MidiFxRackAction::StepVelocityOutMin { slot_id: id, .. }
            | MidiFxRackAction::StepVelocityOutMax { slot_id: id, .. }
            | MidiFxRackAction::StepVelocityRandom { slot_id: id, .. } => id,
            _ => return Ok(false),
        };

        let Some(slot) = self.rack.slots.iter_mut().find(|s| s.id == slot_id) else {
            return Err(MidiFxError::SlotNotFound {
                track_id: self.track_id,
                slot_id,
            });
        };

        let mut next = slot.params.clone();
        match (&mut next, action) {
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::CycleArpMode(_)) => {
                p.mode = cycle_item(&ArpMode::ALL, p.mode);
            }
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::StepArpOctaves { delta, .. }) => {
                p.octaves = (i16::from(p.octaves) + i16::from(delta))
                    .clamp(i16::from(MIN_ARP_OCTAVES), i16::from(MAX_ARP_OCTAVES))
                    as u8;
            }
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::CycleArpRate(_)) => {
                p.rate = cycle_item(&SyncRate::ALL, p.rate);
            }
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::StepArpGate { delta, .. }) => {
                p.gate = (p.gate + delta).clamp(MIN_GATE_RATIO, MAX_GATE_RATIO);
            }
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::ToggleArpHold(_)) => {
                p.hold = !p.hold;
            }
            (MidiFxParams::Arpeggiator(p), MidiFxRackAction::StepArpSwing { delta, .. }) => {
                p.swing = (p.swing + delta).clamp(MIN_SWING_AMOUNT, MAX_SWING_AMOUNT);
            }
            (MidiFxParams::ChordTrigger(p), MidiFxRackAction::CycleChordPreset(_)) => {
                p.preset = cycle_item(&ChordPreset::ALL, p.preset);
            }
            (MidiFxParams::ChordTrigger(p), MidiFxRackAction::StepChordInversion { delta, .. }) => {
                p.inversion = (i16::from(p.inversion) + i16::from(delta)).clamp(
                    i16::from(MIN_CHORD_INVERSION),
                    i16::from(MAX_CHORD_INVERSION),
                ) as i8;
            }
            (MidiFxParams::ChordTrigger(p), MidiFxRackAction::StepChordStrum { delta, .. }) => {
                p.strum_frames = (i64::from(p.strum_frames) + i64::from(delta))
                    .clamp(0, i64::from(MAX_STRUM_FRAMES)) as u32;
            }
            (MidiFxParams::ChordTrigger(p), MidiFxRackAction::CycleChordStrumDir(_)) => {
                p.strum_direction = cycle_item(&StrumDirection::ALL, p.strum_direction);
            }
            (MidiFxParams::ChordTrigger(p), MidiFxRackAction::StepChordDecay { delta, .. }) => {
                p.velocity_decay = (p.velocity_decay + delta).clamp(0.0, MAX_VELOCITY_DECAY);
            }
            (MidiFxParams::ScaleQuantizer(p), MidiFxRackAction::CycleScaleRoot(_)) => {
                p.root = cycle_item(&PitchClass::ALL, p.root);
            }
            (MidiFxParams::ScaleQuantizer(p), MidiFxRackAction::CycleScaleType(_)) => {
                p.scale = cycle_item(&ScaleType::ALL, p.scale);
            }
            (MidiFxParams::ScaleQuantizer(p), MidiFxRackAction::CycleScaleSnapMode(_)) => {
                p.snap_mode = cycle_item(&ScaleSnapMode::ALL, p.snap_mode);
            }
            (MidiFxParams::NoteRepeat(p), MidiFxRackAction::CycleRepeatRate(_)) => {
                p.rate = cycle_item(&SyncRate::ALL, p.rate);
            }
            (MidiFxParams::NoteRepeat(p), MidiFxRackAction::ToggleRepeatTriplet(_)) => {
                p.triplet = !p.triplet;
            }
            (MidiFxParams::NoteRepeat(p), MidiFxRackAction::StepRepeatGate { delta, .. }) => {
                p.gate = (p.gate + delta).clamp(MIN_GATE_RATIO, MAX_GATE_RATIO);
            }
            (MidiFxParams::NoteRepeat(p), MidiFxRackAction::StepRepeatSlope { delta, .. }) => {
                p.velocity_slope = (p.velocity_slope + delta).clamp(-1.0, 1.0);
            }
            (MidiFxParams::NoteRepeat(p), MidiFxRackAction::StepRepeatMax { delta, .. }) => {
                p.max_repeats = (i16::from(p.max_repeats) + i16::from(delta))
                    .clamp(0, i16::from(MAX_NOTE_REPEATS)) as u8;
            }
            (MidiFxParams::VelocityCurve(p), MidiFxRackAction::CycleVelocityMode(_)) => {
                p.mode = cycle_item(&VelocityCurveMode::ALL, p.mode);
            }
            (MidiFxParams::VelocityCurve(p), MidiFxRackAction::StepVelocityCurve { delta, .. }) => {
                p.curve_amount = (p.curve_amount + delta).clamp(-1.0, 1.0);
            }
            (MidiFxParams::VelocityCurve(p), MidiFxRackAction::StepVelocityFixed { delta, .. }) => {
                p.fixed_velocity = (i16::from(p.fixed_velocity) + i16::from(delta))
                    .clamp(i16::from(MIN_VELOCITY_VALUE), i16::from(MAX_VELOCITY_VALUE))
                    as u8;
            }
            (
                MidiFxParams::VelocityCurve(p),
                MidiFxRackAction::StepVelocityOutMin { delta, .. },
            ) => {
                let next_min = (i16::from(p.out_min) + i16::from(delta))
                    .clamp(i16::from(MIN_VELOCITY_VALUE), i16::from(p.out_max))
                    as u8;
                p.out_min = next_min;
            }
            (
                MidiFxParams::VelocityCurve(p),
                MidiFxRackAction::StepVelocityOutMax { delta, .. },
            ) => {
                let next_max = (i16::from(p.out_max) + i16::from(delta))
                    .clamp(i16::from(p.out_min), i16::from(MAX_VELOCITY_VALUE))
                    as u8;
                p.out_max = next_max;
            }
            (
                MidiFxParams::VelocityCurve(p),
                MidiFxRackAction::StepVelocityRandom { delta, .. },
            ) => {
                p.randomize_amount = (p.randomize_amount + delta).clamp(0.0, 1.0);
            }
            _ => return Ok(false),
        }

        validate_midi_fx_params(&next)?;
        slot.params = next;
        self.status_message = format!("已更新参数：{}", effect_kind_label(slot.kind()));
        Ok(true)
    }
}

fn cycle_item<T: Copy + PartialEq>(all: &[T], current: T) -> T {
    let pos = all.iter().position(|&item| item == current).unwrap_or(0);
    all[(pos + 1) % all.len()]
}

pub fn apply_midi_fx_rack_action<A: Application>(
    state: &mut MidiFxRackViewState,
    runtime: &mut AppRuntime<A>,
    action: MidiFxRackAction,
) -> Result<bool, MidiFxError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true) | Err(_)) {
        runtime.invalidate();
    }
    result
}
