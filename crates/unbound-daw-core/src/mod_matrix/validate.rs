use std::collections::{BTreeMap, BTreeSet};

use crate::automation::AutomationTarget;
use crate::id::{ModulationRouteId, ModulatorId, PatchNodeId, TrackId};
use crate::model::Project;
use crate::sampler_mastering::MACRO_SLOT_COUNT;

use super::types::{
    MAX_ENV_ATTACK_MS, MAX_ENV_FILTER_HZ, MAX_ENV_RELEASE_MS, MAX_ENV_SENSITIVITY_DB,
    MAX_LFO_RATE_HZ, MAX_MOD_ROUTE_DEPTH, MAX_PHASE_OFFSET, MAX_RANDOM_WALK_RATE_HZ,
    MAX_RANDOM_WALK_SLEW_MS, MAX_SMOOTH_MS, MAX_STEP_MOD_BIPOLAR_VALUE, MAX_STEP_MOD_STEPS_U8,
    MAX_STEP_MOD_SWING, MAX_STEP_MOD_UNIPOLAR_VALUE, MAX_TRACK_MOD_ROUTES, MAX_TRACK_MOD_SOURCES,
    MIN_ENV_ATTACK_MS, MIN_ENV_FILTER_HZ, MIN_ENV_RELEASE_MS, MIN_ENV_SENSITIVITY_DB,
    MIN_LFO_RATE_HZ, MIN_MOD_ROUTE_DEPTH, MIN_PHASE_OFFSET, MIN_RANDOM_WALK_RATE_HZ,
    MIN_RANDOM_WALK_SLEW_MS, MIN_SMOOTH_MS, MIN_STEP_MOD_BIPOLAR_VALUE, MIN_STEP_MOD_STEPS,
    MIN_STEP_MOD_SWING, MIN_STEP_MOD_UNIPOLAR_VALUE, MOD_MATRIX_SCHEMA_VERSION_V1, ModMatrixError,
    ModPolarity, ModScope, ProjectModMatrixState, TrackModMatrixSpec, UniversalModRouteSpec,
    UniversalModSource, UniversalModSourceSpec,
};

pub fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), ModMatrixError> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(ModMatrixError::ParameterOutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn ensure_track_not_frozen(project: &Project, track_id: TrackId) -> Result<(), ModMatrixError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(ModMatrixError::TrackNotFound(track_id))?;
    if track.freeze_state.is_frozen() {
        return Err(ModMatrixError::TrackFrozenWriteProtected { track_id });
    }
    Ok(())
}

pub fn validate_mod_source_spec(
    project: &Project,
    track_id: TrackId,
    spec: &UniversalModSourceSpec,
) -> Result<(), ModMatrixError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(ModMatrixError::TrackNotFound(track_id))?;

    match spec {
        UniversalModSourceSpec::Lfo {
            waveform: _,
            rate_hz,
            sync_bpm: _,
            sync_division: _,
            phase_offset,
            retrigger: _,
            smooth_ms,
            polarity: _,
        } => {
            validate_finite_range("lfo.rate_hz", *rate_hz, MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)?;
            validate_finite_range(
                "lfo.phase_offset",
                *phase_offset,
                MIN_PHASE_OFFSET,
                MAX_PHASE_OFFSET,
            )?;
            validate_finite_range("lfo.smooth_ms", *smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        }
        UniversalModSourceSpec::EnvelopeFollower {
            tap_node_id,
            attack_ms,
            release_ms,
            sensitivity_db,
            low_cut_hz,
            high_cut_hz,
        } => {
            if let Some(node_id) = tap_node_id
                && !track.patch.nodes.contains_key(node_id)
            {
                return Err(ModMatrixError::TrackNodeNotFound {
                    track_id,
                    node_id: *node_id,
                });
            }
            validate_finite_range(
                "envelope_follower.attack_ms",
                *attack_ms,
                MIN_ENV_ATTACK_MS,
                MAX_ENV_ATTACK_MS,
            )?;
            validate_finite_range(
                "envelope_follower.release_ms",
                *release_ms,
                MIN_ENV_RELEASE_MS,
                MAX_ENV_RELEASE_MS,
            )?;
            validate_finite_range(
                "envelope_follower.sensitivity_db",
                *sensitivity_db,
                MIN_ENV_SENSITIVITY_DB,
                MAX_ENV_SENSITIVITY_DB,
            )?;
            validate_finite_range(
                "envelope_follower.low_cut_hz",
                *low_cut_hz,
                MIN_ENV_FILTER_HZ,
                MAX_ENV_FILTER_HZ,
            )?;
            validate_finite_range(
                "envelope_follower.high_cut_hz",
                *high_cut_hz,
                MIN_ENV_FILTER_HZ,
                MAX_ENV_FILTER_HZ,
            )?;
            if *low_cut_hz >= *high_cut_hz {
                return Err(ModMatrixError::InvalidFilterBand {
                    low_cut_hz: *low_cut_hz,
                    high_cut_hz: *high_cut_hz,
                });
            }
        }
        UniversalModSourceSpec::StepModulator {
            step_count,
            steps,
            sync_division: _,
            swing,
            smooth_ms,
            polarity,
        } => {
            if !(MIN_STEP_MOD_STEPS..=MAX_STEP_MOD_STEPS_U8).contains(step_count) {
                return Err(ModMatrixError::InvalidStepCount {
                    step_count: *step_count,
                });
            }
            let expected = usize::from(*step_count);
            if steps.len() != expected {
                return Err(ModMatrixError::StepLengthMismatch {
                    expected,
                    actual: steps.len(),
                });
            }
            let (min_val, max_val) = match polarity {
                ModPolarity::Unipolar => (MIN_STEP_MOD_UNIPOLAR_VALUE, MAX_STEP_MOD_UNIPOLAR_VALUE),
                ModPolarity::Bipolar => (MIN_STEP_MOD_BIPOLAR_VALUE, MAX_STEP_MOD_BIPOLAR_VALUE),
            };
            for (index, &val) in steps.iter().enumerate() {
                if !val.is_finite() || !(min_val..=max_val).contains(&val) {
                    return Err(ModMatrixError::InvalidStepValue {
                        index,
                        value: val,
                        min: min_val,
                        max: max_val,
                    });
                }
            }
            validate_finite_range(
                "step_modulator.swing",
                *swing,
                MIN_STEP_MOD_SWING,
                MAX_STEP_MOD_SWING,
            )?;
            validate_finite_range(
                "step_modulator.smooth_ms",
                *smooth_ms,
                MIN_SMOOTH_MS,
                MAX_SMOOTH_MS,
            )?;
        }
        UniversalModSourceSpec::Mpe {
            axis: _,
            curve: _,
            smooth_ms,
        } => {
            validate_finite_range("mpe.smooth_ms", *smooth_ms, MIN_SMOOTH_MS, MAX_SMOOTH_MS)?;
        }
        UniversalModSourceSpec::Macro { slot_index } => {
            if usize::from(*slot_index) >= MACRO_SLOT_COUNT {
                return Err(ModMatrixError::InvalidMacroSlotIndex {
                    slot_index: *slot_index,
                });
            }
        }
        UniversalModSourceSpec::RandomWalk {
            rate_hz,
            sync_bpm: _,
            slew_ms,
            seed: _,
        } => {
            validate_finite_range(
                "random_walk.rate_hz",
                *rate_hz,
                MIN_RANDOM_WALK_RATE_HZ,
                MAX_RANDOM_WALK_RATE_HZ,
            )?;
            validate_finite_range(
                "random_walk.slew_ms",
                *slew_ms,
                MIN_RANDOM_WALK_SLEW_MS,
                MAX_RANDOM_WALK_SLEW_MS,
            )?;
        }
    }
    Ok(())
}

pub fn validate_automation_target_exists(
    project: &Project,
    target: &AutomationTarget,
) -> Result<(), ModMatrixError> {
    match target {
        AutomationTarget::TrackGainDb { track_id } | AutomationTarget::TrackPan { track_id } => {
            if !project.tracks.contains_key(track_id) {
                return Err(ModMatrixError::TrackNotFound(*track_id));
            }
        }
        AutomationTarget::TrackSendGainDb { track_id, send_id } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ModMatrixError::TrackNotFound(*track_id))?;
            if !track.sends.contains_key(send_id) {
                return Err(ModMatrixError::SendNotFound {
                    track_id: *track_id,
                    send_id: *send_id,
                });
            }
        }
        AutomationTarget::TrackNodeParam {
            track_id,
            node_id,
            param_key: _,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(ModMatrixError::TrackNotFound(*track_id))?;
            if !track.patch.nodes.contains_key(node_id) {
                return Err(ModMatrixError::TrackNodeNotFound {
                    track_id: *track_id,
                    node_id: *node_id,
                });
            }
        }
        AutomationTarget::BusGainDb { bus_id } | AutomationTarget::BusPan { bus_id } => {
            if !project.buses.contains_key(bus_id) {
                return Err(ModMatrixError::BusNotFound(*bus_id));
            }
        }
        AutomationTarget::BusNodeParam {
            bus_id,
            node_id,
            param_key: _,
        } => {
            let bus = project
                .buses
                .get(bus_id)
                .ok_or(ModMatrixError::BusNotFound(*bus_id))?;
            if !bus.fx_chain.nodes.contains_key(node_id) {
                return Err(ModMatrixError::BusNodeNotFound {
                    bus_id: *bus_id,
                    node_id: *node_id,
                });
            }
        }
        AutomationTarget::MasterNodeParam {
            node_id,
            param_key: _,
        } => {
            let master = project
                .master_fx
                .as_ref()
                .ok_or(ModMatrixError::MasterFxMissing)?;
            if !master.nodes.contains_key(node_id) {
                return Err(ModMatrixError::MasterNodeNotFound { node_id: *node_id });
            }
        }
    }
    Ok(())
}

pub fn validate_mod_route(
    project: &Project,
    track_id: TrackId,
    sources: &BTreeMap<ModulatorId, UniversalModSource>,
    route: &UniversalModRouteSpec,
) -> Result<(), ModMatrixError> {
    if !sources.contains_key(&route.source_id) {
        return Err(ModMatrixError::SourceNotFound {
            track_id,
            source_id: route.source_id,
        });
    }
    if let Some(via_id) = route.via_source_id {
        if via_id == route.source_id {
            return Err(ModMatrixError::SelfViaModulation {
                route_id: route.id,
                source_id: route.source_id,
            });
        }
        if !sources.contains_key(&via_id) {
            return Err(ModMatrixError::ViaSourceNotFound {
                track_id,
                route_id: route.id,
                via_source_id: via_id,
            });
        }
    }
    validate_finite_range(
        "route.depth",
        route.depth,
        MIN_MOD_ROUTE_DEPTH,
        MAX_MOD_ROUTE_DEPTH,
    )?;
    validate_automation_target_exists(project, &route.target)?;
    if route.scope == ModScope::PolyPerVoice {
        let valid_poly_target = matches!(
            route.target,
            AutomationTarget::TrackNodeParam {
                track_id: target_track_id,
                ..
            } if target_track_id == track_id
        );
        if !valid_poly_target {
            return Err(ModMatrixError::InvalidPolyPerVoiceTarget {
                track_id,
                route_id: route.id,
            });
        }
    }
    Ok(())
}

pub fn validate_track_mod_matrix_acyclic(
    project: &Project,
    matrix: &TrackModMatrixSpec,
) -> Result<(), ModMatrixError> {
    let track = project
        .tracks
        .get(&matrix.track_id)
        .ok_or(ModMatrixError::TrackNotFound(matrix.track_id))?;

    let mut adjacency: BTreeMap<PatchNodeId, BTreeSet<PatchNodeId>> = BTreeMap::new();
    for &node_id in track.patch.nodes.keys() {
        adjacency.entry(node_id).or_default();
    }
    for edge in track.patch.edges.values() {
        adjacency
            .entry(edge.from.node_id)
            .or_default()
            .insert(edge.to.node_id);
    }

    for route in matrix.routes.values() {
        let AutomationTarget::TrackNodeParam {
            track_id: target_track_id,
            node_id: target_node_id,
            ..
        } = &route.target
        else {
            continue;
        };
        if *target_track_id != matrix.track_id {
            continue;
        }
        for source_id in std::iter::once(route.source_id).chain(route.via_source_id) {
            if let Some(source) = matrix.sources.get(&source_id)
                && let UniversalModSourceSpec::EnvelopeFollower {
                    tap_node_id: Some(tap_node),
                    ..
                } = source.spec
            {
                adjacency
                    .entry(tap_node)
                    .or_default()
                    .insert(*target_node_id);
            }
        }
    }

    let mut color: BTreeMap<PatchNodeId, u8> = BTreeMap::new();
    let mut stack: Vec<PatchNodeId> = Vec::new();
    let nodes: Vec<PatchNodeId> = adjacency.keys().copied().collect();

    for start in nodes {
        if color.get(&start).copied().unwrap_or(0) != 0 {
            continue;
        }
        if let Some(cycle) = dfs_find_cycle(start, &adjacency, &mut color, &mut stack) {
            return Err(ModMatrixError::ModulationCycleDetected {
                track_id: matrix.track_id,
                cycle_nodes: cycle,
            });
        }
    }
    Ok(())
}

fn dfs_find_cycle(
    node: PatchNodeId,
    adjacency: &BTreeMap<PatchNodeId, BTreeSet<PatchNodeId>>,
    color: &mut BTreeMap<PatchNodeId, u8>,
    stack: &mut Vec<PatchNodeId>,
) -> Option<Vec<PatchNodeId>> {
    color.insert(node, 1);
    stack.push(node);

    if let Some(neighbors) = adjacency.get(&node) {
        for &next in neighbors {
            match color.get(&next).copied().unwrap_or(0) {
                1 => {
                    let start_pos = stack.iter().position(|&n| n == next).unwrap_or(0);
                    let mut cycle = stack[start_pos..].to_vec();
                    cycle.push(next);
                    return Some(cycle);
                }
                0 => {
                    if let Some(cycle) = dfs_find_cycle(next, adjacency, color, stack) {
                        return Some(cycle);
                    }
                }
                _ => {}
            }
        }
    }

    stack.pop();
    color.insert(node, 2);
    None
}

pub fn validate_track_mod_matrix(
    project: &Project,
    matrix: &TrackModMatrixSpec,
) -> Result<(), ModMatrixError> {
    if !project.tracks.contains_key(&matrix.track_id) {
        return Err(ModMatrixError::TrackNotFound(matrix.track_id));
    }
    if matrix.sources.len() > MAX_TRACK_MOD_SOURCES {
        return Err(ModMatrixError::SourceLimitExceeded {
            track_id: matrix.track_id,
            count: matrix.sources.len(),
            max: MAX_TRACK_MOD_SOURCES,
        });
    }
    if matrix.routes.len() > MAX_TRACK_MOD_ROUTES {
        return Err(ModMatrixError::RouteLimitExceeded {
            track_id: matrix.track_id,
            count: matrix.routes.len(),
            max: MAX_TRACK_MOD_ROUTES,
        });
    }

    for (&key, source) in &matrix.sources {
        if key != source.id {
            return Err(ModMatrixError::SourceIdMismatch {
                key,
                source_id: source.id,
            });
        }
        validate_mod_source_spec(project, matrix.track_id, &source.spec)?;
    }

    for (&key, route) in &matrix.routes {
        if key != route.id {
            return Err(ModMatrixError::RouteIdMismatch {
                key,
                route_id: route.id,
            });
        }
        validate_mod_route(project, matrix.track_id, &matrix.sources, route)?;
    }

    validate_track_mod_matrix_acyclic(project, matrix)?;
    Ok(())
}

pub fn validate_project_mod_matrix(
    project: &Project,
    state: &ProjectModMatrixState,
) -> Result<(), ModMatrixError> {
    if state.schema_version != MOD_MATRIX_SCHEMA_VERSION_V1 {
        return Err(ModMatrixError::UnsupportedSchemaVersion {
            found: state.schema_version,
            expected: MOD_MATRIX_SCHEMA_VERSION_V1,
        });
    }
    for (&key, matrix) in &state.tracks {
        if key != matrix.track_id {
            return Err(ModMatrixError::TrackIdMismatch {
                key,
                track_id: matrix.track_id,
            });
        }
        validate_track_mod_matrix(project, matrix)?;
    }
    Ok(())
}

pub fn find_referencing_routes(
    matrix: &TrackModMatrixSpec,
    source_id: ModulatorId,
) -> Vec<ModulationRouteId> {
    matrix
        .routes
        .values()
        .filter(|route| route.source_id == source_id || route.via_source_id == Some(source_id))
        .map(|route| route.id)
        .collect()
}
