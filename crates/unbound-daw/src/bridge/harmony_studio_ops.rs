use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::harmony_assistant::HarmonyAssistantState;
use unbound_daw_core::harmony_studio_bridge::{
    HarmonyExtensionHealth, harmony_assistant_health_check, load_project_harmony_assistant,
    showcase_harmony_assistant_state,
};
use unbound_daw_core::id::TransactionId;

use crate::bridge::harmony_studio_bridge::{HarmonyPadAuditionRouter, PendingHarmonyPadTrigger};
use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn harmony_studio_load_impl(
        &self,
    ) -> Result<Option<HarmonyAssistantState>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_harmony_assistant(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn harmony_studio_commit_impl(
        &mut self,
        label: &str,
        state: Option<HarmonyAssistantState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新和声与转谱工作台状态".to_string()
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
            commands: vec![Command::SetHarmonyAssistantState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn harmony_studio_health_check_impl(&self) -> HarmonyExtensionHealth {
        let project = self.host.bus().snapshot();
        harmony_assistant_health_check(&project)
    }

    pub(crate) fn harmony_studio_undo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().undo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn harmony_studio_redo_impl(&mut self) -> Result<EngineSnapshot, BridgeError> {
        let _ = self.host.bus_mut().redo()?;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    pub(crate) fn harmony_studio_audition_pad_impl(
        &mut self,
        pad_index: u8,
        velocity: u8,
        track_index: usize,
    ) -> Result<usize, BridgeError> {
        let state = self
            .harmony_studio_load_impl()?
            .unwrap_or_else(showcase_harmony_assistant_state);
        let trigger = PendingHarmonyPadTrigger {
            pad_index,
            velocity_u7: velocity,
            track_index: track_index.min(u16::MAX as usize) as u16,
        };
        let commands = HarmonyPadAuditionRouter::build_live_audition_commands(&state, trigger);
        let count = commands.len();
        for cmd in commands {
            let _ = self.dispatch(cmd);
        }
        Ok(count)
    }
}
