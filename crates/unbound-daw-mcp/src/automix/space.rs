use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::automix::{AutoMixAdjustmentScope, AutoMixTrackRole};
use unbound_daw_core::id::{BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{
    BusTarget, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB, MIN_TRACK_PAN, Project,
};
use unbound_daw_core::patch::{ParamKey, ParamSpec, ParamValue, PatchGraph};
use unbound_daw_dsp::registry::{
    DspNodeRegistry, NODE_KIND_FX_COMPRESSOR, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_SOFT_LIMITER,
};

use crate::error::McpError;

const EQ_PARAM_KEYS: [&str; 4] = ["low_gain_db", "mid_gain_db", "mid_freq_hz", "high_gain_db"];
const LIMITER_PARAM_KEYS: [&str; 3] = ["threshold_db", "drive_db", "output_gain_db"];
const COMPRESSOR_PARAM_KEYS: [&str; 2] = ["threshold_db", "makeup_gain_db"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutoMixParamTarget {
    TrackGain {
        track_id: TrackId,
    },
    TrackPan {
        track_id: TrackId,
    },
    TrackEqParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        key: ParamKey,
    },
    TrackSendGain {
        track_id: TrackId,
        send_id: SendId,
    },
    BusGain {
        bus_id: BusId,
    },
    BusFxParam {
        bus_id: BusId,
        node_id: PatchNodeId,
        key: ParamKey,
    },
    MasterFxParam {
        node_id: PatchNodeId,
        key: ParamKey,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoMixParam {
    pub target: AutoMixParamTarget,
    pub scope: AutoMixAdjustmentScope,
    pub param_key: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub initial: f64,
    pub affected_tracks: BTreeSet<TrackId>,
}

impl AutoMixParam {
    pub fn to_unit(&self, value: f64) -> f64 {
        if self.max <= self.min || !value.is_finite() {
            return 0.5;
        }
        ((value.clamp(self.min, self.max) - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    pub fn from_unit(&self, unit: f64) -> f64 {
        let u = if unit.is_finite() {
            unit.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let raw = self.min + u * (self.max - self.min);
        let quantized = if self.step > 0.0 && self.step.is_finite() {
            self.min + ((raw - self.min) / self.step).round() * self.step
        } else {
            raw
        };
        quantized.clamp(self.min, self.max)
    }

    pub fn quantize(&self, value: f64) -> f64 {
        self.from_unit(self.to_unit(value))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AutoMixSpaceOptions {
    pub allow_pan_adjust: bool,
    pub allow_eq_adjust: bool,
    pub allow_send_adjust: bool,
    pub allow_master_fx_adjust: bool,
}

impl Default for AutoMixSpaceOptions {
    fn default() -> Self {
        Self {
            allow_pan_adjust: false,
            allow_eq_adjust: true,
            allow_send_adjust: true,
            allow_master_fx_adjust: true,
        }
    }
}

pub fn extract_automix_space(
    project: &Project,
    track_ids: Option<&[TrackId]>,
    locked_track_ids: &[TrackId],
    track_roles: &BTreeMap<TrackId, AutoMixTrackRole>,
    options: AutoMixSpaceOptions,
    registry: &DspNodeRegistry,
) -> Result<(Vec<TrackId>, Vec<AutoMixParam>), McpError> {
    for &tid in locked_track_ids {
        if !project.tracks.contains_key(&tid) {
            return Err(McpError::EntityNotFound(format!(
                "locked track {} not found",
                tid.get()
            )));
        }
    }
    let locked_set: BTreeSet<TrackId> = locked_track_ids.iter().copied().collect();

    let active_tracks: Vec<TrackId> = match track_ids {
        Some(ids) => {
            let mut set = BTreeSet::new();
            for &tid in ids {
                let track = project.tracks.get(&tid).ok_or_else(|| {
                    McpError::EntityNotFound(format!("track {} not found", tid.get()))
                })?;
                if !track.mute {
                    set.insert(tid);
                }
            }
            set.into_iter().collect()
        }
        None => project
            .tracks
            .iter()
            .filter(|(_, t)| !t.mute)
            .map(|(&tid, _)| tid)
            .collect(),
    };

    if active_tracks.is_empty() {
        return Err(McpError::invalid_params(
            "no unmuted active tracks available for auto-mix",
        ));
    }

    let all_active_set: BTreeSet<TrackId> = active_tracks.iter().copied().collect();
    let mut params = Vec::new();
    let mut referenced_buses = BTreeSet::new();

    for &track_id in &active_tracks {
        if locked_set.contains(&track_id) {
            continue;
        }
        let Some(track) = project.tracks.get(&track_id) else {
            continue;
        };
        let role = track_roles.get(&track_id).copied().unwrap_or_default();
        let single_track: BTreeSet<TrackId> = [track_id].into_iter().collect();

        if let BusTarget::Bus(bus_id) = track.output_target {
            referenced_buses.insert(bus_id);
        }

        let init_gain = track.gain_db.get();
        let (min_gain, max_gain) = (
            (init_gain - 18.0).max(MIN_TRACK_GAIN_DB),
            (init_gain + 6.0).min(MAX_TRACK_GAIN_DB),
        );
        if max_gain > min_gain {
            params.push(AutoMixParam {
                target: AutoMixParamTarget::TrackGain { track_id },
                scope: AutoMixAdjustmentScope::TrackGain,
                param_key: "gain_db".to_string(),
                min: min_gain,
                max: max_gain,
                step: 0.25,
                initial: init_gain,
                affected_tracks: single_track.clone(),
            });
        }

        if options.allow_pan_adjust {
            let init_pan = track.pan.get();
            let (min_pan, max_pan) =
                if matches!(role, AutoMixTrackRole::Bass | AutoMixTrackRole::Drums) {
                    (-0.1, 0.1)
                } else {
                    (
                        (init_pan - 0.5).max(MIN_TRACK_PAN),
                        (init_pan + 0.5).min(MAX_TRACK_PAN),
                    )
                };
            if max_pan > min_pan {
                params.push(AutoMixParam {
                    target: AutoMixParamTarget::TrackPan { track_id },
                    scope: AutoMixAdjustmentScope::TrackPan,
                    param_key: "pan".to_string(),
                    min: min_pan,
                    max: max_pan,
                    step: 0.05,
                    initial: init_pan.clamp(min_pan, max_pan),
                    affected_tracks: single_track.clone(),
                });
            }
        }

        if options.allow_eq_adjust {
            push_track_eq_params(track_id, &track.patch, registry, &single_track, &mut params);
        }

        if options.allow_send_adjust {
            for (&send_id, send) in &track.sends {
                if !send.enabled {
                    continue;
                }
                referenced_buses.insert(send.target_bus);
                let init_send = send.gain_db.get();
                let lo = (init_send - 9.0).max(MIN_TRACK_GAIN_DB);
                let hi = (init_send + 3.0).min(MAX_TRACK_GAIN_DB);
                if hi > lo {
                    params.push(AutoMixParam {
                        target: AutoMixParamTarget::TrackSendGain { track_id, send_id },
                        scope: AutoMixAdjustmentScope::TrackSendGain,
                        param_key: "gain_db".to_string(),
                        min: lo,
                        max: hi,
                        step: 0.25,
                        initial: init_send,
                        affected_tracks: single_track.clone(),
                    });
                }
            }
        }
    }

    if options.allow_master_fx_adjust {
        for &bus_id in &referenced_buses {
            let Some(bus) = project.buses.get(&bus_id) else {
                continue;
            };
            if bus.mute {
                continue;
            }
            let bus_tracks: BTreeSet<TrackId> = active_tracks
                .iter()
                .copied()
                .filter(|tid| {
                    project.tracks.get(tid).is_some_and(|t| {
                        t.output_target == BusTarget::Bus(bus_id)
                            || t.sends
                                .values()
                                .any(|s| s.enabled && s.target_bus == bus_id)
                    })
                })
                .collect();
            let init_gain = bus.gain_db.get();
            let (lo, hi) = (
                (init_gain - 6.0).max(MIN_TRACK_GAIN_DB),
                (init_gain + 3.0).min(MAX_TRACK_GAIN_DB),
            );
            if hi > lo {
                params.push(AutoMixParam {
                    target: AutoMixParamTarget::BusGain { bus_id },
                    scope: AutoMixAdjustmentScope::BusGain,
                    param_key: "gain_db".to_string(),
                    min: lo,
                    max: hi,
                    step: 0.25,
                    initial: init_gain,
                    affected_tracks: bus_tracks.clone(),
                });
            }
            push_fx_chain_params(
                &bus.fx_chain,
                registry,
                &bus_tracks,
                |node_id, key| AutoMixParamTarget::BusFxParam {
                    bus_id,
                    node_id,
                    key,
                },
                AutoMixAdjustmentScope::BusFxParam,
                &mut params,
            );
        }

        if let Some(master_fx) = &project.master_fx {
            push_fx_chain_params(
                master_fx,
                registry,
                &all_active_set,
                |node_id, key| AutoMixParamTarget::MasterFxParam { node_id, key },
                AutoMixAdjustmentScope::MasterFxParam,
                &mut params,
            );
        }
    }

    if params.is_empty() {
        return Err(McpError::invalid_params(
            "no adjustable parameters available for auto-mix",
        ));
    }

    Ok((active_tracks, params))
}

fn push_track_eq_params(
    track_id: TrackId,
    graph: &PatchGraph,
    registry: &DspNodeRegistry,
    affected: &BTreeSet<TrackId>,
    out: &mut Vec<AutoMixParam>,
) {
    for (&node_id, node) in &graph.nodes {
        if node.bypass || node.kind.as_str() != NODE_KIND_FX_PARAMETRIC_EQ {
            continue;
        }
        let Some(desc) = registry.descriptor(&node.kind) else {
            continue;
        };
        for meta in &desc.params {
            if !EQ_PARAM_KEYS.contains(&meta.key.as_str()) {
                continue;
            }
            let ParamSpec::Float { min, max, .. } = meta.value_spec else {
                continue;
            };
            let init_val = match node.params.get(&meta.key) {
                Some(ParamValue::Float(v)) => v.get(),
                _ => match meta.default_value {
                    ParamValue::Float(v) => v.get(),
                    _ => continue,
                },
            };
            let (lo, hi) = if meta.key.as_str().ends_with("_gain_db") {
                (
                    (init_val - 6.0).max(min.get()),
                    (init_val + 6.0).min(max.get()),
                )
            } else {
                (min.get(), max.get())
            };
            if hi > lo {
                out.push(AutoMixParam {
                    target: AutoMixParamTarget::TrackEqParam {
                        track_id,
                        node_id,
                        key: meta.key.clone(),
                    },
                    scope: AutoMixAdjustmentScope::TrackEqParam,
                    param_key: meta.key.as_str().to_string(),
                    min: lo,
                    max: hi,
                    step: meta.step.unwrap_or(0.25),
                    initial: init_val.clamp(lo, hi),
                    affected_tracks: affected.clone(),
                });
            }
        }
    }
}

fn push_fx_chain_params<F>(
    graph: &PatchGraph,
    registry: &DspNodeRegistry,
    affected_tracks: &BTreeSet<TrackId>,
    make_target: F,
    scope: AutoMixAdjustmentScope,
    out: &mut Vec<AutoMixParam>,
) where
    F: Fn(PatchNodeId, ParamKey) -> AutoMixParamTarget,
{
    for (&node_id, node) in &graph.nodes {
        if node.bypass {
            continue;
        }
        let allowed_keys: &[&str] = match node.kind.as_str() {
            NODE_KIND_FX_SOFT_LIMITER => &LIMITER_PARAM_KEYS,
            NODE_KIND_FX_COMPRESSOR => &COMPRESSOR_PARAM_KEYS,
            _ => continue,
        };
        let Some(desc) = registry.descriptor(&node.kind) else {
            continue;
        };
        for meta in &desc.params {
            if !allowed_keys.contains(&meta.key.as_str()) {
                continue;
            }
            let ParamSpec::Float { min, max, .. } = meta.value_spec else {
                continue;
            };
            let init_val = match node.params.get(&meta.key) {
                Some(ParamValue::Float(v)) => v.get(),
                _ => match meta.default_value {
                    ParamValue::Float(v) => v.get(),
                    _ => continue,
                },
            };
            if max.get() > min.get() {
                out.push(AutoMixParam {
                    target: make_target(node_id, meta.key.clone()),
                    scope,
                    param_key: meta.key.as_str().to_string(),
                    min: min.get(),
                    max: max.get(),
                    step: meta.step.unwrap_or(0.25),
                    initial: init_val.clamp(min.get(), max.get()),
                    affected_tracks: affected_tracks.clone(),
                });
            }
        }
    }
}
