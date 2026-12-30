use unbound_daw_audio::{EngineCommand, ModularEngineTelemetry};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::modular_patch_graph::{
    ModularExtensionHealth, ModularPatch, load_project_modular_patch, modular_cv_health_check,
};
use unbound_daw_core::patch::NonEmptyString;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn modular_patch_load_impl(&self) -> Result<Option<ModularPatch>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_modular_patch(&project, true)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn modular_commit_patch_impl(
        &mut self,
        label: &str,
        patch: Option<ModularPatch>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新模块化跳线补丁".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x6130_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetModularPatch {
                patch: patch.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn modular_set_macro_rt_impl(
        &mut self,
        slot: u8,
        value: f32,
    ) -> Result<ModularEngineTelemetry, BridgeError> {
        let clamped = if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.controller
            .send_command(EngineCommand::SetModularMacro {
                slot,
                value: clamped,
            })
            .map_err(BridgeError::Audio)?;
        crate::bridge::audio_backend::step_manual_blocks(&mut self.backend, 1);
        self.last_audio_snapshot = self.controller.latest_snapshot();
        Ok(self.last_audio_snapshot.modular)
    }

    pub(crate) fn modular_telemetry_impl(&mut self) -> ModularEngineTelemetry {
        self.last_audio_snapshot = self.controller.latest_snapshot();
        self.last_audio_snapshot.modular
    }

    pub(crate) fn modular_health_check_impl(&self) -> ModularExtensionHealth {
        let project = self.host.bus().snapshot();
        modular_cv_health_check(&project)
    }
}
