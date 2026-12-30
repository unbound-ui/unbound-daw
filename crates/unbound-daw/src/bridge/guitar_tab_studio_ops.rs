use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::guitar_fretboard_model::GuitarTabStudioProjectState;
use unbound_daw_core::guitar_tab_studio_bridge::{
    GuitarTabExtensionHealth, guitar_tab_health_check, load_project_guitar_tab_optional,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn guitar_tab_studio_load_impl(
        &self,
    ) -> Result<Option<GuitarTabStudioProjectState>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_guitar_tab_optional(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn guitar_tab_studio_commit_impl(
        &mut self,
        label: &str,
        state: Option<GuitarTabStudioProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新吉他指板与六线谱工作台配置".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x78B0_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetGuitarTabStudioState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn guitar_tab_studio_health_check_impl(&self) -> GuitarTabExtensionHealth {
        let project = self.host.bus().snapshot();
        guitar_tab_health_check(&project)
    }

    pub(crate) fn guitar_tab_studio_undo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn guitar_tab_studio_redo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
