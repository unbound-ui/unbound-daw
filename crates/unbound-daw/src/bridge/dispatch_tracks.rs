use unbound_daw_core::bus::{Command, Transaction};
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_dsp::{DspNodeDescriptor, NODE_KIND_OUTPUT};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, EngineSnapshot};

impl ShellEngineBridge {
    pub(crate) fn dispatch_transaction_impl(
        &mut self,
        tx: Transaction,
    ) -> Result<EngineSnapshot, BridgeError> {
        let actor = tx.actor;
        let loop_override = tx.commands.iter().rev().find_map(|cmd| match cmd {
            Command::SetLoopRegion { enabled, .. } => Some(*enabled),
            _ => None,
        });
        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        if let Some(enabled) = loop_override {
            self.loop_enabled = enabled;
        }
        self.last_actor = Some(actor);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn active_track_node_descriptors_impl(
        &self,
    ) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)> {
        let project = self.host.active_audio_snapshot();
        let Some(track_id) = self
            .ordered_track_ids()
            .get(self.active_track_index)
            .copied()
        else {
            return Vec::new();
        };
        let Some(track) = project.tracks.get(&track_id) else {
            return Vec::new();
        };
        let registry = self.host.registry();
        track
            .patch
            .nodes
            .values()
            .filter(|node| node.kind.as_str() != NODE_KIND_OUTPUT)
            .filter_map(|node| {
                registry.descriptor(&node.kind).map(|desc| {
                    (
                        node.id,
                        node.kind.as_str().to_string(),
                        node.bypass,
                        desc.clone(),
                    )
                })
            })
            .collect()
    }
}
