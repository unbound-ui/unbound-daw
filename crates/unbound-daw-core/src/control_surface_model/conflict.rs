use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::ControlSurfaceError;
use super::mapping::{MAX_MIDI_CHANNEL, MappingSource, ParameterBinding, TakeoverMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    DuplicateSource,
    DuplicateTarget,
    MidiCc14OverlapWithCc7,
    OscAddressOverlap,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ConflictResolution {
    ReplaceExisting {
        keep_binding_id: String,
        remove_binding_id: String,
    },
    KeepExisting {
        keep_binding_id: String,
        disable_binding_id: String,
    },
    SwitchToRelativeMode {
        binding_id: String,
        recommended_mode: TakeoverMode,
    },
    ReassignMidiChannel {
        binding_id: String,
        suggested_channel: u8,
    },
    SplitOscArgIndex {
        binding_id: String,
        suggested_arg_index: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BindingConflict {
    pub kind: ConflictKind,
    pub primary_binding_id: String,
    pub secondary_binding_id: String,
    pub resolutions: Vec<ConflictResolution>,
}

#[must_use]
pub fn detect_binding_conflicts(bindings: &[ParameterBinding]) -> Vec<BindingConflict> {
    let mut active_by_id: BTreeMap<&str, &ParameterBinding> = BTreeMap::new();
    for binding in bindings {
        if binding.enabled {
            active_by_id.insert(binding.id.as_str(), binding);
        }
    }
    detect_conflicts_from_sorted_map(&active_by_id)
}

#[must_use]
pub fn detect_binding_map_conflicts(
    bindings: &BTreeMap<String, ParameterBinding>,
) -> Vec<BindingConflict> {
    let mut active_by_id: BTreeMap<&str, &ParameterBinding> = BTreeMap::new();
    for (id, binding) in bindings {
        if binding.enabled {
            active_by_id.insert(id.as_str(), binding);
        }
    }
    detect_conflicts_from_sorted_map(&active_by_id)
}

fn detect_conflicts_from_sorted_map(
    active_by_id: &BTreeMap<&str, &ParameterBinding>,
) -> Vec<BindingConflict> {
    let ordered: Vec<(&str, &ParameterBinding)> =
        active_by_id.iter().map(|(k, v)| (*k, *v)).collect();

    let used_channels: BTreeSet<u8> = ordered
        .iter()
        .filter_map(|(_, binding)| binding.source.midi_channel())
        .collect();

    let mut conflicts: BTreeSet<BindingConflict> = BTreeSet::new();

    for (idx_a, (id_a, binding_a)) in ordered.iter().enumerate() {
        for (id_b, binding_b) in ordered.iter().skip(idx_a + 1) {
            if binding_a.source == binding_b.source {
                conflicts.insert(build_conflict(
                    ConflictKind::DuplicateSource,
                    id_a,
                    id_b,
                    binding_a,
                    binding_b,
                    &used_channels,
                ));
            } else if is_cc14_overlap(&binding_a.source, &binding_b.source) {
                conflicts.insert(build_conflict(
                    ConflictKind::MidiCc14OverlapWithCc7,
                    id_a,
                    id_b,
                    binding_a,
                    binding_b,
                    &used_channels,
                ));
            } else if is_osc_overlap(&binding_a.source, &binding_b.source) {
                conflicts.insert(build_conflict(
                    ConflictKind::OscAddressOverlap,
                    id_a,
                    id_b,
                    binding_a,
                    binding_b,
                    &used_channels,
                ));
            }

            if binding_a.target == binding_b.target {
                conflicts.insert(build_conflict(
                    ConflictKind::DuplicateTarget,
                    id_a,
                    id_b,
                    binding_a,
                    binding_b,
                    &used_channels,
                ));
            }
        }
    }

    conflicts.into_iter().collect()
}

fn build_conflict(
    kind: ConflictKind,
    id_a: &str,
    id_b: &str,
    binding_a: &ParameterBinding,
    binding_b: &ParameterBinding,
    used_channels: &BTreeSet<u8>,
) -> BindingConflict {
    let mut resolutions = vec![
        ConflictResolution::ReplaceExisting {
            keep_binding_id: id_b.to_owned(),
            remove_binding_id: id_a.to_owned(),
        },
        ConflictResolution::KeepExisting {
            keep_binding_id: id_a.to_owned(),
            disable_binding_id: id_b.to_owned(),
        },
    ];

    match kind {
        ConflictKind::DuplicateSource | ConflictKind::MidiCc14OverlapWithCc7 => {
            if let Some(next_channel) = suggest_free_midi_channel(&binding_b.source, used_channels)
            {
                resolutions.push(ConflictResolution::ReassignMidiChannel {
                    binding_id: id_b.to_owned(),
                    suggested_channel: next_channel,
                });
            }
            if let MappingSource::OscAddress { arg_index, .. } = &binding_b.source {
                resolutions.push(ConflictResolution::SplitOscArgIndex {
                    binding_id: id_b.to_owned(),
                    suggested_arg_index: arg_index.saturating_add(1),
                });
            }
        }
        ConflictKind::OscAddressOverlap => {
            if let MappingSource::OscAddress { arg_index, .. } = &binding_b.source {
                resolutions.push(ConflictResolution::SplitOscArgIndex {
                    binding_id: id_b.to_owned(),
                    suggested_arg_index: arg_index.saturating_add(1),
                });
            }
        }
        ConflictKind::DuplicateTarget => {
            if !binding_b.takeover.is_relative() {
                resolutions.push(ConflictResolution::SwitchToRelativeMode {
                    binding_id: id_b.to_owned(),
                    recommended_mode: TakeoverMode::RelativeTwosComp,
                });
            } else if !binding_a.takeover.is_relative() {
                resolutions.push(ConflictResolution::SwitchToRelativeMode {
                    binding_id: id_a.to_owned(),
                    recommended_mode: TakeoverMode::RelativeTwosComp,
                });
            }
        }
    }

    BindingConflict {
        kind,
        primary_binding_id: id_a.to_owned(),
        secondary_binding_id: id_b.to_owned(),
        resolutions,
    }
}

fn suggest_free_midi_channel(source: &MappingSource, used_channels: &BTreeSet<u8>) -> Option<u8> {
    let current = source.midi_channel()?;
    for offset in 1..=MAX_MIDI_CHANNEL {
        let candidate = (current + offset) % (MAX_MIDI_CHANNEL + 1);
        if !used_channels.contains(&candidate) {
            return Some(candidate);
        }
    }
    let fallback = (current + 1) % (MAX_MIDI_CHANNEL + 1);
    Some(fallback)
}

fn is_cc14_overlap(a: &MappingSource, b: &MappingSource) -> bool {
    match (a, b) {
        (
            MappingSource::MidiCc14 {
                channel: ch_a,
                msb_cc,
                lsb_cc,
            },
            MappingSource::MidiCc7 { channel: ch_b, cc },
        )
        | (
            MappingSource::MidiCc7 { channel: ch_b, cc },
            MappingSource::MidiCc14 {
                channel: ch_a,
                msb_cc,
                lsb_cc,
            },
        ) => ch_a == ch_b && (cc == msb_cc || cc == lsb_cc),
        (
            MappingSource::MidiCc14 {
                channel: ch_a,
                msb_cc: msb_a,
                lsb_cc: lsb_a,
            },
            MappingSource::MidiCc14 {
                channel: ch_b,
                msb_cc: msb_b,
                lsb_cc: lsb_b,
            },
        ) => ch_a == ch_b && (msb_a == msb_b || msb_a == lsb_b || lsb_a == msb_b || lsb_a == lsb_b),
        _ => false,
    }
}

fn is_osc_overlap(a: &MappingSource, b: &MappingSource) -> bool {
    let (
        MappingSource::OscAddress {
            address: addr_a,
            arg_index: arg_a,
        },
        MappingSource::OscAddress {
            address: addr_b,
            arg_index: arg_b,
        },
    ) = (a, b)
    else {
        return false;
    };
    if arg_a != arg_b {
        return false;
    }
    osc_wildcard_match(addr_a, addr_b) || osc_wildcard_match(addr_b, addr_a)
}

fn osc_wildcard_match(pattern: &str, candidate: &str) -> bool {
    if !pattern.contains('*') && !pattern.contains('?') {
        return false;
    }
    let p_bytes = pattern.as_bytes();
    let c_bytes = candidate.as_bytes();
    let mut p_idx = 0usize;
    let mut c_idx = 0usize;
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while c_idx < c_bytes.len() {
        if p_idx < p_bytes.len() && (p_bytes[p_idx] == b'?' || p_bytes[p_idx] == c_bytes[c_idx]) {
            p_idx += 1;
            c_idx += 1;
        } else if p_idx < p_bytes.len() && p_bytes[p_idx] == b'*' {
            star_idx = Some(p_idx);
            match_idx = c_idx;
            p_idx += 1;
        } else if let Some(s_idx) = star_idx {
            p_idx = s_idx + 1;
            match_idx += 1;
            c_idx = match_idx;
        } else {
            return false;
        }
    }

    while p_idx < p_bytes.len() && p_bytes[p_idx] == b'*' {
        p_idx += 1;
    }

    p_idx == p_bytes.len()
}

pub fn apply_conflict_resolution(
    bindings: &mut BTreeMap<String, ParameterBinding>,
    resolution: &ConflictResolution,
) -> Result<(), ControlSurfaceError> {
    match resolution {
        ConflictResolution::ReplaceExisting {
            keep_binding_id,
            remove_binding_id,
        } => {
            if !bindings.contains_key(keep_binding_id) {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: keep_binding_id.clone(),
                });
            }
            if bindings.remove(remove_binding_id).is_none() {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: remove_binding_id.clone(),
                });
            }
            Ok(())
        }
        ConflictResolution::KeepExisting {
            keep_binding_id,
            disable_binding_id,
        } => {
            if !bindings.contains_key(keep_binding_id) {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: keep_binding_id.clone(),
                });
            }
            let Some(target) = bindings.get_mut(disable_binding_id) else {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: disable_binding_id.clone(),
                });
            };
            target.enabled = false;
            Ok(())
        }
        ConflictResolution::SwitchToRelativeMode {
            binding_id,
            recommended_mode,
        } => {
            let Some(target) = bindings.get_mut(binding_id) else {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: binding_id.clone(),
                });
            };
            target.takeover = *recommended_mode;
            Ok(())
        }
        ConflictResolution::ReassignMidiChannel {
            binding_id,
            suggested_channel,
        } => {
            let Some(target) = bindings.get_mut(binding_id) else {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: binding_id.clone(),
                });
            };
            let Some(updated) = target.source.with_midi_channel(*suggested_channel) else {
                return Err(ControlSurfaceError::InvalidMappingSource {
                    reason: format!(
                        "binding '{binding_id}' cannot be reassigned to MIDI channel {suggested_channel}"
                    ),
                });
            };
            target.source = updated;
            Ok(())
        }
        ConflictResolution::SplitOscArgIndex {
            binding_id,
            suggested_arg_index,
        } => {
            let Some(target) = bindings.get_mut(binding_id) else {
                return Err(ControlSurfaceError::BindingNotFound {
                    binding_id: binding_id.clone(),
                });
            };
            match &mut target.source {
                MappingSource::OscAddress { arg_index, .. } => {
                    *arg_index = *suggested_arg_index;
                    Ok(())
                }
                _ => Err(ControlSurfaceError::InvalidMappingSource {
                    reason: format!("binding '{binding_id}' is not an OSC address source"),
                }),
            }
        }
    }
}
