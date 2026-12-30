use unbound_daw_core::acoustic_drum_model::{AcousticDrumStudioState, load_from_extra_fields};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    AcousticDrumExtensionHealth, acoustic_drum_health_check,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn acoustic_drum_studio_load_impl(
        &self,
    ) -> Result<Option<AcousticDrumStudioState>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_from_extra_fields(&project.extra_fields)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn acoustic_drum_studio_commit_impl(
        &mut self,
        label: &str,
        state: Option<AcousticDrumStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新原声鼓腔与串音工作室配置".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x78A0_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetAcousticDrumStudioState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn acoustic_drum_studio_health_check_impl(&self) -> AcousticDrumExtensionHealth {
        let project = self.host.bus().snapshot();
        acoustic_drum_health_check(&project)
    }

    pub(crate) fn acoustic_drum_studio_undo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn acoustic_drum_studio_redo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
