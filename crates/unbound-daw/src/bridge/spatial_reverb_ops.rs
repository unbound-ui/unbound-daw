use unbound_daw_audio::{EngineCommand, SpatialReverbEngineTelemetry};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::spatial_reverb_model::{
    SpatialReverbExtensionHealth, SpatialReverbProjectState, load_project_spatial_reverb_optional,
    spatial_reverb_health_check,
};
use unbound_daw_dsp::SpatialReverbRtParams;

use crate::bridge::{BridgeError, EngineSnapshot, ShellEngineBridge, UiEngineBridge};

impl ShellEngineBridge {
    pub(crate) fn spatial_reverb_load_impl(
        &self,
    ) -> Result<Option<SpatialReverbProjectState>, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_spatial_reverb_optional(&project)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    pub(crate) fn spatial_reverb_commit_impl(
        &mut self,
        label: &str,
        state: Option<SpatialReverbProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        let tx_label_text = if label.trim().is_empty() {
            "更新空间混响房间配置".to_string()
        } else {
            label.to_string()
        };
        let tx_label = NonEmptyString::new(tx_label_text)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        self.m6.next_tx_nonce = self.m6.next_tx_nonce.saturating_add(1);
        let tx = Transaction {
            id: TransactionId::new(0x7880_0000_u64.saturating_add(self.m6.next_tx_nonce)),
            actor: Actor::Human,
            label: tx_label,
            commands: vec![Command::SetSpatialReverbState {
                state: state.map(Box::new),
            }],
        };
        self.dispatch_transaction(tx)
    }

    pub(crate) fn spatial_reverb_update_tail_rt_impl(
        &mut self,
        params: SpatialReverbRtParams,
    ) -> Result<SpatialReverbEngineTelemetry, BridgeError> {
        self.controller
            .send_command(EngineCommand::UpdateSpatialReverbTail { params })
            .map_err(BridgeError::Audio)?;
        crate::bridge::audio_backend::step_manual_blocks(&mut self.backend, 1);
        self.last_audio_snapshot = self.controller.latest_snapshot();
        Ok(self.last_audio_snapshot.spatial_reverb)
    }

    pub(crate) fn spatial_reverb_telemetry_impl(&mut self) -> SpatialReverbEngineTelemetry {
        self.last_audio_snapshot = self.controller.latest_snapshot();
        self.last_audio_snapshot.spatial_reverb
    }

    pub(crate) fn spatial_reverb_health_check_impl(&self) -> SpatialReverbExtensionHealth {
        let project = self.host.bus().snapshot();
        spatial_reverb_health_check(&project)
    }
}
