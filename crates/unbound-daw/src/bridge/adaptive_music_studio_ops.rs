use unbound_daw_core::adaptive_music_model::AdaptiveMusicDocument;
use unbound_daw_core::adaptive_music_studio_bridge::{
    AdaptiveMusicExtensionHealth, adaptive_music_health_check, load_project_adaptive_music,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn adaptive_music_studio_load_impl(
        &self,
    ) -> Result<Option<AdaptiveMusicDocument>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_adaptive_music(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn adaptive_music_studio_commit_impl(
        &mut self,
        label: &str,
        state: Option<AdaptiveMusicDocument>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新游戏交互动态音乐工程配置".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x78C0_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetAdaptiveMusicStudioState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn adaptive_music_studio_health_check_impl(&self) -> AdaptiveMusicExtensionHealth {
        let project = self.host.bus().snapshot();
        adaptive_music_health_check(&project)
    }

    pub(crate) fn adaptive_music_studio_undo_impl(
        &mut self,
    ) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn adaptive_music_studio_redo_impl(
        &mut self,
    ) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }
}
