use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::{BusError, Command};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::sampler_mastering::{
    DynamicEqBandSpec, EvaluatedMacroTarget, MacroBankSpec, MacroSlot, MasteringChainSpec,
    MasteringLimiterSpec, MasteringPresetKind, SamplerMasteringCommand,
    SamplerMasteringDiffSummary, SamplerMasteringUndoRecord, SamplerMatrixSpec, SamplerZoneId,
    SamplerZoneSpec, SidechainBinding, SidechainEndpoint, apply_sampler_mastering_command,
    build_empty_macro_bank, build_mastering_preset, compute_sampler_mastering_diff,
    evaluate_macro_bank, store_project_sampler_mastering,
};

use crate::error::McpError;
use crate::sampler_mastering::dsp_bridge::{
    SamplerMasteringAcousticOptions, run_sampler_mastering_acoustic_verification,
};
use crate::service::McpSessionHost;
use crate::tools::ExecutionMode;

#[derive(Debug, Clone)]
pub struct SamplerMasteringReadRequest {
    pub track_id: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SamplerMasteringReadView {
    pub revision: ProjectRevision,
    pub sampler_matrices: Vec<SamplerMatrixSpec>,
    pub mastering_chain: Option<MasteringChainSpec>,
    pub macro_bank: Option<MacroBankSpec>,
    pub evaluated_macro_targets: Vec<EvaluatedMacroTarget>,
    pub rollback_revisions: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct ConfigureSamplerMatrixRequest {
    pub track_id: TrackId,
    pub expected_revision: ProjectRevision,
    pub matrix: Option<SamplerMatrixSpec>,
    pub upsert_zones: Vec<SamplerZoneSpec>,
    pub remove_zone_ids: Vec<SamplerZoneId>,
    pub remove_matrix: bool,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: SamplerMasteringAcousticOptions,
}

#[derive(Debug, Clone)]
pub struct MasteringPresetApplyRequest {
    pub expected_revision: ProjectRevision,
    pub preset: MasteringPresetKind,
    pub sidechain: Option<SidechainBinding>,
    pub dynamic_eq_bands: Option<Vec<DynamicEqBandSpec>>,
    pub limiter: Option<MasteringLimiterSpec>,
    pub saturation_drive_db: Option<f64>,
    pub stereo_width: Option<f64>,
    pub bypass: Option<bool>,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: SamplerMasteringAcousticOptions,
}

#[derive(Debug, Clone)]
pub struct ConfigureMacrosRequest {
    pub expected_revision: ProjectRevision,
    pub initialize_empty: bool,
    pub bank: Option<Box<MacroBankSpec>>,
    pub update_slots: Vec<MacroSlot>,
    pub set_values: Vec<(u8, f64)>,
    pub clear_bank: bool,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: SamplerMasteringAcousticOptions,
}

#[derive(Debug, Clone)]
pub struct RollbackSamplerMasteringRequest {
    pub expected_revision: ProjectRevision,
    pub target_revision: Option<ProjectRevision>,
    pub label: NonEmptyString,
}

fn check_expected_revision(
    host: &McpSessionHost,
    expected_revision: ProjectRevision,
) -> Result<(), McpError> {
    if expected_revision != host.bus().revision() {
        return Err(McpError::Bus(BusError::RevisionConflict(
            host.bus().build_revision_conflict(expected_revision, &[]),
        )));
    }
    Ok(())
}

fn check_tracks_not_frozen(
    project: &Project,
    track_ids: &BTreeSet<TrackId>,
) -> Result<(), McpError> {
    for &track_id in track_ids {
        let Some(track) = project.tracks.get(&track_id) else {
            return Err(McpError::Bus(BusError::TrackNotFound(track_id)));
        };
        if track.freeze_state.is_frozen() {
            return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
                track_id,
            }));
        }
    }
    Ok(())
}

fn collect_sidechain_tracks(sidechain: Option<SidechainBinding>, out: &mut BTreeSet<TrackId>) {
    if let Some(binding) = sidechain {
        if let SidechainEndpoint::Track { track_id } = binding.target {
            out.insert(track_id);
        }
        if let SidechainEndpoint::Track { track_id } = binding.source {
            out.insert(track_id);
        }
    }
}

fn execute_atomic_commands(
    host: &mut McpSessionHost,
    expected_revision: ProjectRevision,
    affected_tracks: &BTreeSet<TrackId>,
    label: NonEmptyString,
    commands: &[SamplerMasteringCommand],
    verify_acoustics: bool,
    acoustic_options: &SamplerMasteringAcousticOptions,
) -> Result<Value, McpError> {
    if commands.is_empty() {
        return Err(McpError::invalid_params(
            "at least one sampler/mastering command is required",
        ));
    }

    check_expected_revision(host, expected_revision)?;
    let base_snapshot = host.bus().snapshot();
    check_tracks_not_frozen(&base_snapshot, affected_tracks)?;

    let before_state = host.sampler_mastering_store.current_state().clone();
    let mut staged_project = (*base_snapshot).clone();
    store_project_sampler_mastering(&mut staged_project, &before_state)?;

    let mut last_record: Option<SamplerMasteringUndoRecord> = None;
    for cmd in commands {
        let rec = apply_sampler_mastering_command(&mut staged_project, cmd)?;
        last_record = Some(rec);
    }

    let after_state =
        unbound_daw_core::sampler_mastering::load_project_sampler_mastering(&staged_project)?;
    let diff = compute_sampler_mastering_diff(&before_state, &after_state);

    let previous_revision = host.bus().revision();
    let _bus_result = host.execute_commands(
        label,
        vec![Command::RenameProject {
            name: base_snapshot.name.clone(),
        }],
        Some(expected_revision),
        ExecutionMode::Commit,
    )?;
    let next_revision = host.bus().revision();

    let combined_record = SamplerMasteringUndoRecord {
        command: last_record
            .map(|r| r.command)
            .unwrap_or_else(|| commands[0].clone()),
        previous_revision,
        next_revision,
        before_state,
        after_state: after_state.clone(),
        diff: diff.clone(),
    };
    host.sampler_mastering_store
        .record_commit(next_revision, after_state.clone(), combined_record);

    let evaluated_macros = after_state
        .macro_bank
        .as_ref()
        .map(evaluate_macro_bank)
        .transpose()?
        .unwrap_or_default();

    let acoustic_verification = if verify_acoustics {
        Some(run_sampler_mastering_acoustic_verification(
            &after_state,
            acoustic_options,
        )?)
    } else {
        None
    };

    let mut payload = json!({
        "previous_revision": previous_revision,
        "revision": next_revision,
        "rollback_target_revision": previous_revision,
        "diff": diff,
        "state": after_state,
        "evaluated_macro_targets": evaluated_macros,
    });
    if let Some(verif) = acoustic_verification
        && let Some(obj) = payload.as_object_mut()
    {
        obj.insert("acoustic_verification".to_string(), json!(verif));
    }
    Ok(payload)
}

pub fn execute_read_sampler_mastering(
    host: &McpSessionHost,
    req: SamplerMasteringReadRequest,
) -> Result<SamplerMasteringReadView, McpError> {
    let state = host.sampler_mastering_store.current_state();
    let sampler_matrices = match req.track_id {
        Some(tid) => {
            if !host.bus().snapshot().tracks.contains_key(&tid) {
                return Err(McpError::Bus(BusError::TrackNotFound(tid)));
            }
            state
                .sampler_matrices
                .get(&tid)
                .cloned()
                .into_iter()
                .collect()
        }
        None => state.sampler_matrices.values().cloned().collect(),
    };
    let evaluated_macro_targets = state
        .macro_bank
        .as_ref()
        .map(evaluate_macro_bank)
        .transpose()?
        .unwrap_or_default();

    Ok(SamplerMasteringReadView {
        revision: host.bus().revision(),
        sampler_matrices,
        mastering_chain: state.mastering_chain.clone(),
        macro_bank: state.macro_bank.clone(),
        evaluated_macro_targets,
        rollback_revisions: host.sampler_mastering_store.recorded_revisions(),
    })
}

pub fn execute_configure_sampler_matrix(
    host: &mut McpSessionHost,
    req: ConfigureSamplerMatrixRequest,
) -> Result<Value, McpError> {
    let mut affected_tracks = BTreeSet::new();
    affected_tracks.insert(req.track_id);

    let mut commands = Vec::new();
    if req.remove_matrix {
        commands.push(SamplerMasteringCommand::RemoveSamplerMatrix {
            track_id: req.track_id,
        });
    } else {
        if let Some(mut matrix) = req.matrix {
            if matrix.track_id != req.track_id {
                return Err(McpError::invalid_field(
                    "matrix.track_id",
                    format!(
                        "matrix.track_id {} does not match track_id {}",
                        matrix.track_id.get(),
                        req.track_id.get()
                    ),
                ));
            }
            matrix.zones.sort_by_key(|z| z.zone_id);
            commands.push(SamplerMasteringCommand::UpsertSamplerMatrix { matrix });
        }
        for zone in req.upsert_zones {
            commands.push(SamplerMasteringCommand::UpsertSamplerZone {
                track_id: req.track_id,
                zone,
            });
        }
        for zone_id in req.remove_zone_ids {
            commands.push(SamplerMasteringCommand::RemoveSamplerZone {
                track_id: req.track_id,
                zone_id,
            });
        }
    }

    let mut acoustic_options = req.acoustic_options;
    if acoustic_options.track_id.is_none() {
        acoustic_options.track_id = Some(req.track_id);
    }

    execute_atomic_commands(
        host,
        req.expected_revision,
        &affected_tracks,
        req.label,
        &commands,
        req.verify_acoustics,
        &acoustic_options,
    )
}

pub fn execute_apply_mastering_preset(
    host: &mut McpSessionHost,
    req: MasteringPresetApplyRequest,
) -> Result<Value, McpError> {
    let mut affected_tracks = BTreeSet::new();
    collect_sidechain_tracks(req.sidechain, &mut affected_tracks);

    let has_overrides = req.dynamic_eq_bands.is_some()
        || req.limiter.is_some()
        || req.saturation_drive_db.is_some()
        || req.stereo_width.is_some()
        || req.bypass.is_some();

    let commands = if has_overrides {
        let mut chain = build_mastering_preset(req.preset, req.sidechain)?;
        if let Some(bands) = req.dynamic_eq_bands {
            chain.dynamic_eq_bands = bands;
        }
        if let Some(limiter) = req.limiter {
            chain.limiter = limiter;
        }
        if let Some(drive) = req.saturation_drive_db {
            chain.saturation_drive_db = drive;
        }
        if let Some(width) = req.stereo_width {
            chain.stereo_width = width;
        }
        if let Some(bypass) = req.bypass {
            chain.bypass = bypass;
        }
        vec![SamplerMasteringCommand::SetMasteringChain { chain }]
    } else {
        vec![SamplerMasteringCommand::ApplyMasteringPreset {
            preset: req.preset,
            sidechain: req.sidechain,
        }]
    };

    execute_atomic_commands(
        host,
        req.expected_revision,
        &affected_tracks,
        req.label,
        &commands,
        req.verify_acoustics,
        &req.acoustic_options,
    )
}

pub fn execute_configure_macros(
    host: &mut McpSessionHost,
    req: ConfigureMacrosRequest,
) -> Result<Value, McpError> {
    let affected_tracks = BTreeSet::new();
    let mut commands = Vec::new();

    if req.clear_bank {
        commands.push(SamplerMasteringCommand::ClearMacroBank);
    } else {
        if let Some(bank) = req.bank {
            commands.push(SamplerMasteringCommand::SetMacroBank { bank });
        } else if req.initialize_empty
            || (host
                .sampler_mastering_store
                .current_state()
                .macro_bank
                .is_none()
                && (!req.update_slots.is_empty() || !req.set_values.is_empty()))
        {
            let empty_bank = build_empty_macro_bank()?;
            commands.push(SamplerMasteringCommand::SetMacroBank {
                bank: Box::new(empty_bank),
            });
        }
        for slot in req.update_slots {
            commands.push(SamplerMasteringCommand::UpdateMacroSlot { slot });
        }
        for (slot_index, value) in req.set_values {
            commands.push(SamplerMasteringCommand::SetMacroValue { slot_index, value });
        }
    }

    execute_atomic_commands(
        host,
        req.expected_revision,
        &affected_tracks,
        req.label,
        &commands,
        req.verify_acoustics,
        &req.acoustic_options,
    )
}

pub fn execute_verify_sampler_mastering_acoustics(
    host: &McpSessionHost,
    options: &SamplerMasteringAcousticOptions,
) -> Result<Value, McpError> {
    if let Some(tid) = options.track_id
        && !host.bus().snapshot().tracks.contains_key(&tid)
    {
        return Err(McpError::Bus(BusError::TrackNotFound(tid)));
    }
    let state = host.sampler_mastering_store.current_state();
    let report = run_sampler_mastering_acoustic_verification(state, options)?;
    serde_json::to_value(report).map_err(McpError::Serde)
}

pub fn execute_rollback_sampler_mastering(
    host: &mut McpSessionHost,
    req: RollbackSamplerMasteringRequest,
) -> Result<Value, McpError> {
    check_expected_revision(host, req.expected_revision)?;

    let target_rev = match req.target_revision {
        Some(rev) => rev,
        None => host
            .sampler_mastering_store
            .last_previous_revision()
            .ok_or_else(|| {
                McpError::EntityNotFound(
                    "no previous sampler/mastering revision to rollback".to_string(),
                )
            })?,
    };

    let target_state = host
        .sampler_mastering_store
        .state_at_revision(target_rev)
        .cloned()
        .ok_or(McpError::Bus(BusError::RevisionNotFound(target_rev)))?;

    let base_snapshot = host.bus().snapshot();
    let before_state = host.sampler_mastering_store.current_state().clone();

    let mut affected_tracks = BTreeSet::new();
    for &tid in before_state.sampler_matrices.keys() {
        affected_tracks.insert(tid);
    }
    for &tid in target_state.sampler_matrices.keys() {
        affected_tracks.insert(tid);
    }
    if let Some(chain) = &before_state.mastering_chain {
        collect_sidechain_tracks(chain.sidechain, &mut affected_tracks);
    }
    if let Some(chain) = &target_state.mastering_chain {
        collect_sidechain_tracks(chain.sidechain, &mut affected_tracks);
    }
    check_tracks_not_frozen(&base_snapshot, &affected_tracks)?;

    let mut staged_project = (*base_snapshot).clone();
    store_project_sampler_mastering(&mut staged_project, &target_state)?;

    let diff: SamplerMasteringDiffSummary =
        compute_sampler_mastering_diff(&before_state, &target_state);
    let previous_revision = host.bus().revision();
    let _bus_result = host.execute_commands(
        req.label,
        vec![Command::RenameProject {
            name: base_snapshot.name.clone(),
        }],
        Some(req.expected_revision),
        ExecutionMode::Commit,
    )?;
    let next_revision = host.bus().revision();
    host.sampler_mastering_store
        .record_rollback(next_revision, target_state.clone());

    let evaluated_macros = target_state
        .macro_bank
        .as_ref()
        .map(evaluate_macro_bank)
        .transpose()?
        .unwrap_or_default();

    Ok(json!({
        "restored_from_revision": target_rev,
        "previous_revision": previous_revision,
        "revision": next_revision,
        "diff": diff,
        "state": target_state,
        "evaluated_macro_targets": evaluated_macros,
    }))
}
