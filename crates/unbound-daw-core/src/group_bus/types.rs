use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{BusId, TrackId};
use crate::model::{BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, Pan};
use crate::patch::NonEmptyString;

pub const MAX_GROUP_BUS_COLOR_INDEX: u8 = MAX_TRACK_COLOR_INDEX;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GroupBusMetadata {
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub color_index: u8,
    #[serde(flatten)]
    pub extra_fields: BTreeMap<String, serde_json::Value>,
}

impl GroupBusMetadata {
    pub fn new(collapsed: bool, color_index: u8) -> Result<Self, GroupBusTopologyError> {
        if color_index > MAX_GROUP_BUS_COLOR_INDEX {
            return Err(GroupBusTopologyError::InvalidColorIndex {
                bus_id: BusId::new(0),
                color_index,
            });
        }
        Ok(Self {
            collapsed,
            color_index,
            extra_fields: BTreeMap::new(),
        })
    }

    pub fn validate(&self, bus_id: BusId) -> Result<(), GroupBusTopologyError> {
        if self.color_index > MAX_GROUP_BUS_COLOR_INDEX {
            return Err(GroupBusTopologyError::InvalidColorIndex {
                bus_id,
                color_index: self.color_index,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum GroupBusMember {
    Track(TrackId),
    GroupBus(BusId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct GroupBusRouteEdge {
    pub source: GroupBusMember,
    pub target: BusTarget,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupBusEntity {
    pub id: BusId,
    pub name: NonEmptyString,
    pub mute: bool,
    pub solo: bool,
    pub gain_db: GainDb,
    pub pan: Pan,
    pub output_target: BusTarget,
    pub collapsed: bool,
    pub color_index: u8,
    pub direct_tracks: Vec<TrackId>,
    pub direct_child_groups: Vec<BusId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupBusDissolvePolicy {
    #[default]
    RerouteMembersToParent,
    RerouteMembersToMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectiveAudibility {
    pub muted_by_self: bool,
    pub muted_by_ancestor: bool,
    pub soloed_by_self: bool,
    pub soloed_by_ancestor: bool,
    pub soloed_by_descendant: bool,
    pub audible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GroupBusTopologyError {
    #[error("group bus routing cycle detected: {cycle_path:?}")]
    CycleDetected { cycle_path: Vec<BusId> },
    #[error("routing source {member:?} references missing target bus {}", target_bus_id.get())]
    DanglingTargetBus {
        member: GroupBusMember,
        target_bus_id: BusId,
    },
    #[error("routing source {member:?} targets non-group bus {}", target_bus_id.get())]
    NonGroupTargetBus {
        member: GroupBusMember,
        target_bus_id: BusId,
    },
    #[error("group bus {} not found", .0.get())]
    BusNotFound(BusId),
    #[error("bus {} is not a group bus", .0.get())]
    NotAGroupBus(BusId),
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("group bus {} color_index {color_index} exceeds maximum {}", bus_id.get(), MAX_GROUP_BUS_COLOR_INDEX)]
    InvalidColorIndex { bus_id: BusId, color_index: u8 },
    #[error("group bus metadata references missing bus {}", .0.get())]
    DanglingGroupBusMeta(BusId),
    #[error("group bus metadata references non-group bus {}", .0.get())]
    NonGroupBusMeta(BusId),
}
