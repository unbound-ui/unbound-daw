use unbound_app::prelude::DirtyFlags;

use crate::app::{DawApp, DawAppState};
use crate::views::acoustic_room_floorplan_ui::AcousticRoomFloorplanIntent;
use crate::views::ir_envelope_waterfall_ui::IrCanvasEvent;
use crate::views::reverb_decay_console_ui::ReverbDecayConsoleAction;
use crate::views::reverb_room_designer_ui::RoomDesignerEvent;
use crate::views::spatial_reverb_studio_view::SpatialReverbEngineTab;

impl DawApp {
    pub(crate) fn select_spatial_reverb_studio_tab(&mut self) -> DirtyFlags {
        self.workspace.layout.select_spatial_reverb_studio_tab();
        if let Ok(Some(saved)) = self.bridge.spatial_reverb_load() {
            self.workspace
                .spatial_reverb_studio
                .load_from_core_state(&saved);
        }
        let telemetry = self.bridge.spatial_reverb_telemetry();
        self.workspace
            .spatial_reverb_studio
            .sync_telemetry(telemetry);
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_select_engine_tab(
        &mut self,
        state: &mut DawAppState,
        tab: SpatialReverbEngineTab,
    ) -> DirtyFlags {
        self.workspace.spatial_reverb_studio.set_active_tab(tab);
        let rt_params = self.workspace.spatial_reverb_studio.build_rt_params();
        match self.bridge.spatial_reverb_update_tail_rt(rt_params) {
            Ok(telemetry) => {
                self.workspace
                    .spatial_reverb_studio
                    .sync_telemetry(telemetry);
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_floorplan_intent(
        &mut self,
        state: &mut DawAppState,
        intent: AcousticRoomFloorplanIntent,
    ) -> DirtyFlags {
        let should_commit = !matches!(intent, AcousticRoomFloorplanIntent::SetViewMode { .. });
        self.workspace
            .spatial_reverb_studio
            .apply_floorplan_intent(&intent);
        if should_commit {
            let core_state = self.workspace.spatial_reverb_studio.build_core_state();
            match self
                .bridge
                .spatial_reverb_commit("更新声学房间平面与墙面材质", Some(core_state))
            {
                Ok(snapshot) => {
                    state.snapshot = snapshot;
                    let telemetry = self.bridge.spatial_reverb_telemetry();
                    self.workspace
                        .spatial_reverb_studio
                        .sync_telemetry(telemetry);
                }
                Err(err) => {
                    state.notice_message = Some(err.to_string());
                }
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_console_action(
        &mut self,
        state: &mut DawAppState,
        action: ReverbDecayConsoleAction,
    ) -> DirtyFlags {
        let requires_full_commit = matches!(
            action,
            ReverbDecayConsoleAction::SelectPreset(_)
                | ReverbDecayConsoleAction::PrevPreset
                | ReverbDecayConsoleAction::NextPreset
                | ReverbDecayConsoleAction::SelectCompareSlot(_)
                | ReverbDecayConsoleAction::ToggleBinauralMonitor
                | ReverbDecayConsoleAction::ResetActivePresetDefaults
        );
        self.workspace
            .spatial_reverb_studio
            .apply_console_action(&action);
        if requires_full_commit {
            let core_state = self.workspace.spatial_reverb_studio.build_core_state();
            match self
                .bridge
                .spatial_reverb_commit("切换空间混响预设与声学模式", Some(core_state))
            {
                Ok(snapshot) => {
                    state.snapshot = snapshot;
                    let telemetry = self.bridge.spatial_reverb_telemetry();
                    self.workspace
                        .spatial_reverb_studio
                        .sync_telemetry(telemetry);
                }
                Err(err) => {
                    state.notice_message = Some(err.to_string());
                }
            }
        } else {
            let rt_params = self.workspace.spatial_reverb_studio.build_rt_params();
            match self.bridge.spatial_reverb_update_tail_rt(rt_params) {
                Ok(telemetry) => {
                    self.workspace
                        .spatial_reverb_studio
                        .sync_telemetry(telemetry);
                }
                Err(err) => {
                    state.notice_message = Some(err.to_string());
                }
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_conv_canvas_event(
        &mut self,
        state: &mut DawAppState,
        event: IrCanvasEvent,
    ) -> DirtyFlags {
        self.workspace
            .spatial_reverb_studio
            .apply_conv_canvas_event(&event);
        let rt_params = self.workspace.spatial_reverb_studio.build_rt_params();
        match self.bridge.spatial_reverb_update_tail_rt(rt_params) {
            Ok(telemetry) => {
                self.workspace
                    .spatial_reverb_studio
                    .sync_telemetry(telemetry);
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_conv_room_event(
        &mut self,
        state: &mut DawAppState,
        event: RoomDesignerEvent,
    ) -> DirtyFlags {
        self.workspace
            .spatial_reverb_studio
            .apply_conv_room_event(&event);
        let rt_params = self.workspace.spatial_reverb_studio.build_rt_params();
        match self.bridge.spatial_reverb_update_tail_rt(rt_params) {
            Ok(telemetry) => {
                self.workspace
                    .spatial_reverb_studio
                    .sync_telemetry(telemetry);
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub(crate) fn handle_spatial_reverb_commit_state(
        &mut self,
        state: &mut DawAppState,
    ) -> DirtyFlags {
        let core_state = self.workspace.spatial_reverb_studio.build_core_state();
        match self
            .bridge
            .spatial_reverb_commit("保存空间混响工作室状态", Some(core_state))
        {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                let telemetry = self.bridge.spatial_reverb_telemetry();
                self.workspace
                    .spatial_reverb_studio
                    .sync_telemetry(telemetry);
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}
