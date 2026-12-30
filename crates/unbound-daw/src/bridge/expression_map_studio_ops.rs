use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::expression_map_model::ExpressionMapsStudioState;
use unbound_daw_core::expression_map_studio_bridge::{
    ExpressionMapExtensionHealth, expression_map_health_check, load_project_expression_maps,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn expression_map_studio_load_impl(
        &self,
    ) -> Result<Option<ExpressionMapsStudioState>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_expression_maps(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn expression_map_studio_commit_impl(
        &mut self,
        label: &str,
        state: Option<ExpressionMapsStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新管弦乐演奏法映射工作室配置".to_string()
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
            commands: vec![Command::SetExpressionMapStudioState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn expression_map_studio_health_check_impl(&self) -> ExpressionMapExtensionHealth {
        let project = self.host.bus().snapshot();
        expression_map_health_check(&project)
    }

    pub(crate) fn expression_map_studio_undo_impl(
        &mut self,
    ) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn expression_map_studio_redo_impl(
        &mut self,
    ) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
