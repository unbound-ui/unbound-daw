use std::collections::{BTreeMap, BTreeSet};

use crate::automation::{AutomationTarget, ModSourceSpec, Modulator};
use crate::id::BusId;
use crate::patch::{NodeRegistry, ParamSpec, PatchGraph};

use super::error::ModelError;
use super::types::{
    BusTarget, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, MixerBus,
    Project,
};

impl Project {
    pub(super) fn resolve_automation_target_bounds(
        &self,
        target: &AutomationTarget,
        registry: &dyn NodeRegistry,
    ) -> Result<(f64, f64), ModelError> {
        match target {
            AutomationTarget::TrackGainDb { track_id } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::TrackPan { track_id } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    });
                }
                Ok((MIN_TRACK_PAN, MAX_TRACK_PAN))
            }
            AutomationTarget::TrackSendGainDb { track_id, send_id } => {
                let track = self.tracks.get(track_id).ok_or_else(|| {
                    ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    }
                })?;
                if !track.sends.contains_key(send_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!(
                            "send {} does not exist on track {}",
                            send_id.get(),
                            track_id.get()
                        ),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::TrackNodeParam {
                track_id,
                node_id,
                param_key,
            } => {
                let track = self.tracks.get(track_id).ok_or_else(|| {
                    ModelError::InvalidAutomationTarget {
                        reason: format!("track {} does not exist", track_id.get()),
                    }
                })?;
                resolve_patch_float_param_bounds(&track.patch, *node_id, param_key, registry)
            }
            AutomationTarget::BusGainDb { bus_id } => {
                if !self.buses.contains_key(bus_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("bus {} does not exist", bus_id.get()),
                    });
                }
                Ok((MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB))
            }
            AutomationTarget::BusPan { bus_id } => {
                if !self.buses.contains_key(bus_id) {
                    return Err(ModelError::InvalidAutomationTarget {
                        reason: format!("bus {} does not exist", bus_id.get()),
                    });
                }
                Ok((MIN_TRACK_PAN, MAX_TRACK_PAN))
            }
            AutomationTarget::BusNodeParam {
                bus_id,
                node_id,
                param_key,
            } => {
                let bus =
                    self.buses
                        .get(bus_id)
                        .ok_or_else(|| ModelError::InvalidAutomationTarget {
                            reason: format!("bus {} does not exist", bus_id.get()),
                        })?;
                resolve_patch_float_param_bounds(&bus.fx_chain, *node_id, param_key, registry)
            }
            AutomationTarget::MasterNodeParam { node_id, param_key } => {
                let master_fx =
                    self.master_fx
                        .as_ref()
                        .ok_or_else(|| ModelError::InvalidAutomationTarget {
                            reason: "master_fx is not configured".to_string(),
                        })?;
                resolve_patch_float_param_bounds(master_fx, *node_id, param_key, registry)
            }
        }
    }

    pub(super) fn validate_modulator_source(
        &self,
        modulator: &Modulator,
    ) -> Result<(), ModelError> {
        match &modulator.source {
            ModSourceSpec::Lfo {
                rate_hz,
                phase_offset,
                sync_bpm,
                sync_beats,
                ..
            } => {
                if rate_hz.get() <= 0.0 {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo rate_hz must be strictly positive".to_string(),
                    });
                }
                if !(0.0..=1.0).contains(&phase_offset.get()) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo phase_offset must be within 0.0..=1.0".to_string(),
                    });
                }
                if *sync_bpm {
                    match sync_beats {
                        Some(beats) if beats.get() > 0.0 => {}
                        _ => {
                            return Err(ModelError::InvalidModulatorSource {
                                modulator_id: modulator.id,
                                reason: "lfo sync_beats must be present and positive when sync_bpm is true".to_string(),
                            });
                        }
                    }
                } else if let Some(beats) = sync_beats
                    && beats.get() <= 0.0
                {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "lfo sync_beats must be strictly positive".to_string(),
                    });
                }
            }
            ModSourceSpec::EnvelopeFollower {
                source_track_id,
                attack_ms,
                release_ms,
                gain,
            } => {
                if !self.tracks.contains_key(source_track_id) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: format!(
                            "envelope follower source track {} does not exist",
                            source_track_id.get()
                        ),
                    });
                }
                if attack_ms.get() < 0.0 || release_ms.get() < 0.0 || gain.get() < 0.0 {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason:
                            "envelope follower attack_ms, release_ms, and gain must be non-negative"
                                .to_string(),
                    });
                }
            }
            ModSourceSpec::AdsrMod {
                track_id,
                attack_ms,
                decay_ms,
                sustain,
                release_ms,
            } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: format!("adsr_mod track {} does not exist", track_id.get()),
                    });
                }
                if attack_ms.get() < 0.0
                    || decay_ms.get() < 0.0
                    || release_ms.get() < 0.0
                    || !(0.0..=1.0).contains(&sustain.get())
                {
                    return Err(ModelError::InvalidModulatorSource {
                        modulator_id: modulator.id,
                        reason: "adsr_mod times must be non-negative and sustain must be within 0.0..=1.0".to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

fn resolve_patch_float_param_bounds(
    patch: &PatchGraph,
    node_id: crate::id::PatchNodeId,
    param_key: &crate::patch::ParamKey,
    registry: &dyn NodeRegistry,
) -> Result<(f64, f64), ModelError> {
    let node = patch
        .nodes
        .get(&node_id)
        .ok_or_else(|| ModelError::InvalidAutomationTarget {
            reason: format!("patch node {} does not exist", node_id.get()),
        })?;
    let spec = registry
        .lookup(&node.kind)
        .ok_or_else(|| ModelError::InvalidAutomationTarget {
            reason: format!("unknown node kind '{}'", node.kind.as_str()),
        })?;
    match spec.params.get(param_key) {
        Some(ParamSpec::Float { min, max, .. }) => Ok((min.get(), max.get())),
        Some(_) => Err(ModelError::InvalidAutomationTarget {
            reason: format!(
                "parameter '{}' on node {} is not a float parameter",
                param_key.as_str(),
                node_id.get()
            ),
        }),
        None => Err(ModelError::InvalidAutomationTarget {
            reason: format!(
                "unknown parameter '{}' on node {}",
                param_key.as_str(),
                node_id.get()
            ),
        }),
    }
}

pub(super) fn validate_bus_routing_acyclic(
    buses: &BTreeMap<BusId, MixerBus>,
) -> Result<(), ModelError> {
    if buses.is_empty() {
        return Ok(());
    }

    let mut indegree: BTreeMap<BusId, usize> = buses.keys().map(|&id| (id, 0)).collect();
    let mut adjacency: BTreeMap<BusId, Vec<BusId>> =
        buses.keys().map(|&id| (id, Vec::new())).collect();

    for (&bus_id, bus) in buses {
        if let BusTarget::Bus(target_id) = bus.output_target {
            if let Some(neighbors) = adjacency.get_mut(&bus_id) {
                neighbors.push(target_id);
            }
            if let Some(deg) = indegree.get_mut(&target_id) {
                *deg += 1;
            }
        }
    }

    let mut ready: BTreeSet<BusId> = indegree
        .iter()
        .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
        .collect();
    let mut visited = 0usize;

    while let Some(bus_id) = ready.pop_first() {
        visited += 1;
        if let Some(neighbors) = adjacency.get(&bus_id) {
            for &next in neighbors {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
    }

    if visited != buses.len() {
        return Err(ModelError::BusRoutingCycle);
    }

    Ok(())
}
