use unbound_app::prelude::DirtyFlags;

use crate::app::{DawApp, DawAppState};
use crate::views::modular_macro_browser_ui::ModularMacroBrowserAction;
use crate::views::modular_patchbay_canvas_ui::ModularPatchbayIntent;

impl DawApp {
    pub(crate) fn select_modular_studio_tab(&mut self) -> DirtyFlags {
        self.workspace.layout.select_modular_studio_tab();
        let telemetry = self.bridge.modular_telemetry();
        self.workspace.modular_studio.sync_telemetry(telemetry);
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_modular_patchbay_intent(
        &mut self,
        state: &mut DawAppState,
        intent: ModularPatchbayIntent,
    ) -> DirtyFlags {
        let should_commit = matches!(
            intent,
            ModularPatchbayIntent::CompleteCableDrag { .. }
                | ModularPatchbayIntent::RemoveCable(_)
                | ModularPatchbayIntent::CommitModuleMove(_)
                | ModularPatchbayIntent::AdjustKnob { .. }
        );
        self.workspace.modular_studio.apply_patchbay_intent(intent);
        if should_commit {
            let patch = self.workspace.modular_studio.build_core_patch();
            match self
                .bridge
                .modular_commit_patch("更新模块化跳线连接", Some(patch))
            {
                Ok(snapshot) => {
                    state.snapshot = snapshot;
                    let telemetry = self.bridge.modular_telemetry();
                    self.workspace.modular_studio.sync_telemetry(telemetry);
                }
                Err(err) => {
                    state.notice_message = Some(err.to_string());
                }
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_modular_macro_browser_action(
        &mut self,
        state: &mut DawAppState,
        action: ModularMacroBrowserAction,
    ) -> DirtyFlags {
        let rt_macro_update = match &action {
            ModularMacroBrowserAction::SetMacroValue {
                slot_index,
                value_norm,
            } => Some((*slot_index as u8, *value_norm)),
            _ => None,
        };
        self.workspace.modular_studio.apply_browser_action(&action);
        if let Some((slot, value)) = rt_macro_update {
            match self.bridge.modular_set_macro_rt(slot, value) {
                Ok(telemetry) => {
                    self.workspace.modular_studio.sync_telemetry(telemetry);
                }
                Err(err) => {
                    state.notice_message = Some(err.to_string());
                }
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_modular_commit_patch(&mut self, state: &mut DawAppState) -> DirtyFlags {
        let patch = self.workspace.modular_studio.build_core_patch();
        match self
            .bridge
            .modular_commit_patch("保存模块化机架补丁", Some(patch))
        {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                let telemetry = self.bridge.modular_telemetry();
                self.workspace.modular_studio.sync_telemetry(telemetry);
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}
