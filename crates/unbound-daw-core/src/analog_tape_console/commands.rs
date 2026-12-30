use serde::{Deserialize, Serialize};

use crate::id::{ProjectRevision, TrackId};
use crate::model::Project;

use super::console_topology::{ConsoleStripParams, ConsoleTopologyKind};
use super::preset_bank::find_builtin_preset;
use super::state::{
    AnalogTapeConsoleError, CompareSlot, ProjectAnalogTapeConsoleState, SuiteRoutingOrder,
    TrackAnalogSuiteState, load_project_analog_tape_console, store_project_analog_tape_console,
};
use super::tape_formula::{TapeFormulaKind, TapeMachineParams, TapeSpeedIps};
use super::validation::{validate_console_params, validate_tape_params};

pub const DEFAULT_ANALOG_HISTORY_LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuiteTarget {
    Track(TrackId),
    Master,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AnalogTapeConsoleCommand {
    SetTapeParams {
        target: SuiteTarget,
        params: TapeMachineParams,
    },
    SetTapeFormulaAndSpeed {
        target: SuiteTarget,
        formula: TapeFormulaKind,
        speed: TapeSpeedIps,
    },
    SetConsoleParams {
        target: SuiteTarget,
        params: ConsoleStripParams,
    },
    SetConsoleTopology {
        target: SuiteTarget,
        topology: ConsoleTopologyKind,
    },
    SetSuiteRoutingOrder {
        target: SuiteTarget,
        order: SuiteRoutingOrder,
    },
    SetMasterBypass {
        target: SuiteTarget,
        bypass: bool,
    },
    SetAutoLoudnessMatch {
        target: SuiteTarget,
        enabled: bool,
    },
    SwitchCompareSlot {
        target: SuiteTarget,
        slot: CompareSlot,
    },
    CopyActiveSlotToOther {
        target: SuiteTarget,
    },
    ApplyBuiltinPreset {
        target: SuiteTarget,
        preset_id: String,
    },
    ResetTarget {
        target: SuiteTarget,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogTapeConsoleUndoRecord {
    pub command: AnalogTapeConsoleCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectAnalogTapeConsoleState,
    pub after_state: ProjectAnalogTapeConsoleState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalogTapeConsoleHistory {
    pub max_entries: usize,
    pub undo_stack: Vec<AnalogTapeConsoleUndoRecord>,
    pub redo_stack: Vec<AnalogTapeConsoleUndoRecord>,
}

impl Default for AnalogTapeConsoleHistory {
    fn default() -> Self {
        Self::with_limit(DEFAULT_ANALOG_HISTORY_LIMIT)
    }
}

impl AnalogTapeConsoleHistory {
    pub fn with_limit(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn push(&mut self, record: AnalogTapeConsoleUndoRecord) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_entries {
            let overflow = self.undo_stack.len() + 1 - self.max_entries;
            self.undo_stack.drain(0..overflow);
        }
        self.undo_stack.push(record);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<(), AnalogTapeConsoleError> {
        let Some(record) = self.undo_stack.pop() else {
            return Err(AnalogTapeConsoleError::NothingToUndo);
        };
        if let Err(err) = undo_analog_tape_console_record(project, &record) {
            self.undo_stack.push(record);
            return Err(err);
        }
        self.redo_stack.push(record);
        Ok(())
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<(), AnalogTapeConsoleError> {
        let Some(record) = self.redo_stack.pop() else {
            return Err(AnalogTapeConsoleError::NothingToRedo);
        };
        if let Err(err) = redo_analog_tape_console_record(project, &record) {
            self.redo_stack.push(record);
            return Err(err);
        }
        self.undo_stack.push(record);
        Ok(())
    }
}

fn ensure_target_exists(
    project: &Project,
    target: SuiteTarget,
) -> Result<(), AnalogTapeConsoleError> {
    if let SuiteTarget::Track(track_id) = target
        && !project.tracks.contains_key(&track_id)
    {
        return Err(AnalogTapeConsoleError::UnknownTrack { track_id });
    }
    Ok(())
}

fn target_state_mut(
    state: &mut ProjectAnalogTapeConsoleState,
    target: SuiteTarget,
) -> &mut TrackAnalogSuiteState {
    match target {
        SuiteTarget::Master => &mut state.master_suite,
        SuiteTarget::Track(track_id) => state.tracks.entry(track_id).or_default(),
    }
}

fn prune_default_track_if_needed(state: &mut ProjectAnalogTapeConsoleState, target: SuiteTarget) {
    if let SuiteTarget::Track(track_id) = target
        && state
            .tracks
            .get(&track_id)
            .is_some_and(|entry| *entry == TrackAnalogSuiteState::default())
    {
        state.tracks.remove(&track_id);
    }
}

pub fn apply_analog_tape_console_command(
    project: &mut Project,
    command: &AnalogTapeConsoleCommand,
) -> Result<AnalogTapeConsoleUndoRecord, AnalogTapeConsoleError> {
    let before_state = load_project_analog_tape_console(project)?;
    let mut after_state = before_state.clone();

    match command {
        AnalogTapeConsoleCommand::SetTapeParams { target, params } => {
            ensure_target_exists(project, *target)?;
            validate_tape_params(params)?;
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.tape = params.clone();
            snapshot.active_preset_id = None;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetTapeFormulaAndSpeed {
            target,
            formula,
            speed,
        } => {
            ensure_target_exists(project, *target)?;
            let profile =
                super::tape_formula::TapeFormulaProfile::for_combination(*formula, *speed);
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.tape.formula = *formula;
            snapshot.tape.speed = *speed;
            snapshot.tape.eq_standard = speed.recommended_eq_standard();
            snapshot.tape.hiss_level_db = profile.nominal_hiss_dbfs;
            snapshot.active_preset_id = None;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetConsoleParams { target, params } => {
            ensure_target_exists(project, *target)?;
            validate_console_params(params)?;
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.console = params.clone();
            snapshot.active_preset_id = None;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetConsoleTopology { target, topology } => {
            ensure_target_exists(project, *target)?;
            let defaults = ConsoleStripParams::for_topology(*topology);
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.console.topology = *topology;
            snapshot.console.eq_topology = defaults.eq_topology;
            snapshot.console.dynamics.mode = defaults.dynamics.mode;
            snapshot.console.crosstalk_isolation_db = defaults.crosstalk_isolation_db;
            snapshot.active_preset_id = None;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetSuiteRoutingOrder { target, order } => {
            ensure_target_exists(project, *target)?;
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.suite_order = *order;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetMasterBypass { target, bypass } => {
            ensure_target_exists(project, *target)?;
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.master_bypass = *bypass;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SetAutoLoudnessMatch { target, enabled } => {
            ensure_target_exists(project, *target)?;
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            snapshot.auto_loudness_match = *enabled;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::SwitchCompareSlot { target, slot } => {
            ensure_target_exists(project, *target)?;
            let suite = target_state_mut(&mut after_state, *target);
            suite.active_slot = *slot;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::CopyActiveSlotToOther { target } => {
            ensure_target_exists(project, *target)?;
            let suite = target_state_mut(&mut after_state, *target);
            suite.copy_active_to_other_slot();
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::ApplyBuiltinPreset { target, preset_id } => {
            ensure_target_exists(project, *target)?;
            let Some(preset) = find_builtin_preset(preset_id) else {
                return Err(AnalogTapeConsoleError::UnknownPreset {
                    preset_id: preset_id.clone(),
                });
            };
            let snapshot = target_state_mut(&mut after_state, *target).active_snapshot_mut();
            *snapshot = preset.snapshot;
            prune_default_track_if_needed(&mut after_state, *target);
        }
        AnalogTapeConsoleCommand::ResetTarget { target } => {
            ensure_target_exists(project, *target)?;
            match target {
                SuiteTarget::Master => after_state.master_suite = TrackAnalogSuiteState::default(),
                SuiteTarget::Track(track_id) => {
                    after_state.tracks.remove(track_id);
                }
            }
        }
    }

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| AnalogTapeConsoleError::RevisionOverflow)?;

    store_project_analog_tape_console(project, &after_state)?;
    project.revision = next_revision;

    Ok(AnalogTapeConsoleUndoRecord {
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
    })
}

pub fn undo_analog_tape_console_record(
    project: &mut Project,
    record: &AnalogTapeConsoleUndoRecord,
) -> Result<(), AnalogTapeConsoleError> {
    store_project_analog_tape_console(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_analog_tape_console_record(
    project: &mut Project,
    record: &AnalogTapeConsoleUndoRecord,
) -> Result<(), AnalogTapeConsoleError> {
    store_project_analog_tape_console(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}
