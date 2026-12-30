use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::multiband_saturator_bridge::{
    SaturatorExtensionHealth, saturator_health_check,
};
use unbound_daw_core::multiband_saturator_model::SaturatorStudioState;
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn multiband_saturator_load_impl(
        &self,
    ) -> Result<Option<SaturatorStudioState>, BridgeError> {
        let project = self.host.bus().snapshot();
        SaturatorStudioState::load_from_project(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn multiband_saturator_commit_impl(
        &mut self,
        label: &str,
        state: Option<SaturatorStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新多段谐波激励与电子管饱和配置".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x7890_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetMultibandSaturatorState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn multiband_saturator_health_check_impl(&self) -> SaturatorExtensionHealth {
        let project = self.host.bus().snapshot();
        saturator_health_check(&project)
    }

    pub(crate) fn multiband_saturator_undo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn multiband_saturator_redo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
