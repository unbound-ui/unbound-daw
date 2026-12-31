use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::failover::choose_active_leg;
use super::types::{
    AOIP_ROUTING_SCHEMA_VERSION, AoipRoutingError, ChannelKey, CrosspointState, LinkLeg,
    MAX_GAIN_CENTIDB, MAX_ROOMS, MIN_GAIN_CENTIDB, NodeId, PtpDomainStatus, PtpLockState, RoomId,
    RoomNode, RoutingSnapshot, SnapshotId,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AoipRoutingMatrix {
    pub schema_version: u32,
    pub rooms: BTreeMap<RoomId, String>,
    pub nodes: BTreeMap<NodeId, RoomNode>,
    pub rx_subscriptions: BTreeMap<ChannelKey, CrosspointState>,
    pub snapshots: BTreeMap<SnapshotId, RoutingSnapshot>,
    pub ptp_status: PtpDomainStatus,
}

#[derive(Serialize)]
struct DeterministicSnapshot<'a> {
    id: SnapshotId,
    name_zh: &'a str,
    crosspoints: BTreeMap<String, &'a CrosspointState>,
}

#[derive(Serialize)]
struct DeterministicMatrix<'a> {
    schema_version: u32,
    rooms: &'a BTreeMap<RoomId, String>,
    nodes: &'a BTreeMap<NodeId, RoomNode>,
    rx_subscriptions: BTreeMap<String, &'a CrosspointState>,
    snapshots: BTreeMap<SnapshotId, DeterministicSnapshot<'a>>,
    ptp_status: &'a PtpDomainStatus,
}

fn channel_sort_key(key: ChannelKey) -> String {
    format!("{:05}:{:05}", key.node.0, key.channel_index)
}

impl AoipRoutingMatrix {
    pub fn new(ptp_domain: u8) -> Self {
        Self {
            schema_version: AOIP_ROUTING_SCHEMA_VERSION,
            rooms: BTreeMap::new(),
            nodes: BTreeMap::new(),
            rx_subscriptions: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            ptp_status: PtpDomainStatus {
                domain: ptp_domain,
                lock_state: PtpLockState::FreeRun,
                offset_from_master_ns: 0,
                path_delay_ns: 0,
                drift_ppb: 0,
            },
        }
    }

    pub fn register_room(
        &mut self,
        room_id: RoomId,
        name_zh: impl Into<String>,
    ) -> Result<(), AoipRoutingError> {
        if !self.rooms.contains_key(&room_id) && self.rooms.len() >= MAX_ROOMS {
            return Err(AoipRoutingError::RoomLimitExceeded);
        }
        self.rooms.insert(room_id, name_zh.into());
        Ok(())
    }

    pub fn register_node(&mut self, node: RoomNode) -> Result<(), AoipRoutingError> {
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn patch_crosspoint(
        &mut self,
        source: ChannelKey,
        destination: ChannelKey,
        gain_centidb: i16,
    ) -> Result<(), AoipRoutingError> {
        if !(MIN_GAIN_CENTIDB..=MAX_GAIN_CENTIDB).contains(&gain_centidb) {
            return Err(AoipRoutingError::InvalidGainCentiDb(gain_centidb));
        }

        let src_node = self
            .nodes
            .get(&source.node)
            .ok_or(AoipRoutingError::UnknownNode(source.node))?;
        if source.channel_index >= src_node.tx_channels {
            return Err(AoipRoutingError::ChannelOutOfRange {
                node: source.node,
                channel_index: source.channel_index,
            });
        }

        let dst_node = self
            .nodes
            .get(&destination.node)
            .ok_or(AoipRoutingError::UnknownNode(destination.node))?;
        if destination.channel_index >= dst_node.rx_channels {
            return Err(AoipRoutingError::ChannelOutOfRange {
                node: destination.node,
                channel_index: destination.channel_index,
            });
        }

        if let Some(existing) = self.rx_subscriptions.get(&destination)
            && existing.locked
        {
            return Err(AoipRoutingError::CrosspointLocked(destination));
        }

        self.rx_subscriptions.insert(
            destination,
            CrosspointState {
                source,
                destination,
                gain_centidb,
                muted: false,
                locked: false,
            },
        );
        Ok(())
    }

    pub fn unpatch_destination(
        &mut self,
        destination: ChannelKey,
    ) -> Result<Option<CrosspointState>, AoipRoutingError> {
        if let Some(existing) = self.rx_subscriptions.get(&destination)
            && existing.locked
        {
            return Err(AoipRoutingError::CrosspointLocked(destination));
        }
        Ok(self.rx_subscriptions.remove(&destination))
    }

    pub fn set_crosspoint_lock(
        &mut self,
        destination: ChannelKey,
        locked: bool,
    ) -> Result<(), AoipRoutingError> {
        let dst_node = self
            .nodes
            .get(&destination.node)
            .ok_or(AoipRoutingError::UnknownNode(destination.node))?;
        if destination.channel_index >= dst_node.rx_channels {
            return Err(AoipRoutingError::ChannelOutOfRange {
                node: destination.node,
                channel_index: destination.channel_index,
            });
        }

        if let Some(state) = self.rx_subscriptions.get_mut(&destination) {
            state.locked = locked;
        }
        Ok(())
    }

    pub fn capture_snapshot(
        &mut self,
        id: SnapshotId,
        name_zh: impl Into<String>,
    ) -> Result<(), AoipRoutingError> {
        self.snapshots.insert(
            id,
            RoutingSnapshot {
                id,
                name_zh: name_zh.into(),
                crosspoints: self.rx_subscriptions.clone(),
            },
        );
        Ok(())
    }

    pub fn recall_snapshot(
        &mut self,
        id: SnapshotId,
        respect_locks: bool,
    ) -> Result<usize, AoipRoutingError> {
        let snapshot = self
            .snapshots
            .get(&id)
            .ok_or(AoipRoutingError::UnknownSnapshot(id))?
            .clone();

        if !respect_locks {
            let count = snapshot.crosspoints.len();
            self.rx_subscriptions = snapshot.crosspoints;
            return Ok(count);
        }

        let mut locked_current = BTreeMap::new();
        for (key, state) in &self.rx_subscriptions {
            if state.locked {
                locked_current.insert(*key, *state);
            }
        }

        let mut next = BTreeMap::new();
        let mut applied = 0usize;
        for (key, state) in snapshot.crosspoints {
            if locked_current.contains_key(&key) {
                continue;
            }
            next.insert(key, state);
            applied += 1;
        }
        for (key, state) in locked_current {
            next.insert(key, state);
        }

        self.rx_subscriptions = next;
        Ok(applied)
    }

    pub fn select_active_leg(node: &RoomNode, current: LinkLeg) -> Result<LinkLeg, AoipRoutingError> {
        choose_active_leg(node, current)
    }

    pub fn list_sources_for_room(&self, room_id: RoomId) -> BTreeSet<ChannelKey> {
        let mut sources = BTreeSet::new();
        for node in self.nodes.values() {
            if node.room_id != room_id {
                continue;
            }
            for ch in 0..node.tx_channels {
                sources.insert(ChannelKey {
                    node: node.node_id,
                    channel_index: ch,
                });
            }
        }
        sources
    }

    pub fn to_deterministic_json(&self) -> Result<String, AoipRoutingError> {
        let mut rx_subscriptions = BTreeMap::new();
        for (key, state) in &self.rx_subscriptions {
            rx_subscriptions.insert(channel_sort_key(*key), state);
        }

        let mut snapshots = BTreeMap::new();
        for (snap_id, snap) in &self.snapshots {
            let mut crosspoints = BTreeMap::new();
            for (key, state) in &snap.crosspoints {
                crosspoints.insert(channel_sort_key(*key), state);
            }
            snapshots.insert(
                *snap_id,
                DeterministicSnapshot {
                    id: snap.id,
                    name_zh: &snap.name_zh,
                    crosspoints,
                },
            );
        }

        let view = DeterministicMatrix {
            schema_version: self.schema_version,
            rooms: &self.rooms,
            nodes: &self.nodes,
            rx_subscriptions,
            snapshots,
            ptp_status: &self.ptp_status,
        };

        serde_json::to_string(&view).map_err(|_| AoipRoutingError::UnknownSnapshot(SnapshotId(0)))
    }
}
