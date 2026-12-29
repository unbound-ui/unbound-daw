use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;

use crate::bridge::{BridgeError, EngineSnapshot, UiEngineBridge};
use crate::control::actions::{empty_schema, mutating_cmd, req_str};
use crate::views::WorkspaceViewState;
use crate::views::command_palette::CommandPaletteAction;
use crate::views::mixer::{MixerLayoutMode, MixerPanoramaAction};
use crate::views::visualizers::VisualizerSuiteAction;
use crate::views::workspace_shell::{
    BottomDrawerGroup, WorkspaceLayoutPreset, WorkspaceShellAction,
};

pub fn m5_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.workspace.preset",
            "切换 M5 四栏工作区布局预设（arrangement / mixing / sound_design / mastering / performance）",
            json!({
                "type": "object",
                "properties": {
                    "preset": { "type": "string" },
                    "bottom_group": { "type": "string" }
                }
            }),
        ),
        mutating_cmd(
            "daw.palette.open",
            "打开或关闭 M5 全局命令面板与快捷键速查表（palette / cheatsheet / close）",
            json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string" }
                }
            }),
        ),
        mutating_cmd(
            "daw.mixer.mode",
            "切换 M5 全景调音台视图模式（panorama / compact / sends）",
            json!({
                "type": "object",
                "properties": {
                    "mode": { "type": "string" }
                },
                "required": ["mode"]
            }),
        ),
        mutating_cmd(
            "daw.welcome.open",
            "显示或隐藏 M5 欢迎中枢（open: true/false）",
            json!({
                "type": "object",
                "properties": {
                    "open": { "type": "boolean" }
                }
            }),
        ),
        mutating_cmd(
            "daw.visualizer.reset",
            "重置 M5 实时可视化套件峰值保持与响度累计",
            empty_schema(),
        ),
    ]
}

pub fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    match name {
        "daw.workspace.preset" => {
            if let Some(preset_str) = params.get("preset").and_then(Value::as_str) {
                let preset = match preset_str {
                    "arrangement" | "arrange" | "编曲" => {
                        WorkspaceLayoutPreset::DefaultArrangement
                    }
                    "mixing" | "mix" | "混音" => WorkspaceLayoutPreset::FocusedMixing,
                    "sound_design" | "synth" | "音色设计" => WorkspaceLayoutPreset::SoundDesign,
                    "compact" | "minimal" | "紧凑" => WorkspaceLayoutPreset::MinimalArrange,
                    other => {
                        return Err(BridgeError::InvalidParam(format!(
                            "未知工作区预设：{other}"
                        )));
                    }
                };
                let _ = workspace
                    .shell
                    .apply_action(WorkspaceShellAction::ApplyPreset(preset));
            }
            if let Some(group_str) = params.get("bottom_group").and_then(Value::as_str) {
                let group = match group_str {
                    "arrangement" | "编曲" => BottomDrawerGroup::Arrangement,
                    "mixing" | "混音" => BottomDrawerGroup::Mixing,
                    "sound_design" | "音色设计" => BottomDrawerGroup::SoundDesign,
                    "mastering" | "母带" => BottomDrawerGroup::Mastering,
                    "performance" | "性能" => BottomDrawerGroup::Performance,
                    other => {
                        return Err(BridgeError::InvalidParam(format!("未知底栏分组：{other}")));
                    }
                };
                workspace.shell.bottom_drawer_open = true;
                workspace.layout.clear_special_drawers();
                let _ = workspace
                    .shell
                    .apply_action(WorkspaceShellAction::SelectBottomGroup(group));
            }
            Ok(Some(bridge.snapshot()))
        }
        "daw.palette.open" => {
            let mode = params
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("palette");
            let act = match mode {
                "palette" | "search" | "命令" => CommandPaletteAction::OpenPalette,
                "cheatsheet" | "shortcuts" | "快捷键" => CommandPaletteAction::OpenCheatsheet,
                "close" | "closed" | "关闭" => CommandPaletteAction::Close,
                other => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知命令面板模式：{other}"
                    )));
                }
            };
            let _ = workspace.command_palette.apply_action(act);
            let _ = workspace
                .command_palette
                .sync_focus_tracker(&mut workspace.text_input_focus);
            Ok(Some(bridge.snapshot()))
        }
        "daw.mixer.mode" => {
            let mode_str = req_str(params, "mode")?;
            let mode = match mode_str {
                "panorama" | "wide" | "全景" => MixerLayoutMode::Panorama,
                "compact" | "紧凑" => MixerLayoutMode::Compact,
                other => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知调音台模式：{other}"
                    )));
                }
            };
            let _ = workspace
                .mixer_panorama
                .apply_view_action(&MixerPanoramaAction::SetLayoutMode(mode));
            workspace.shell.bottom_drawer_open = true;
            workspace.shell.active_bottom_group = BottomDrawerGroup::Mixing;
            workspace.layout.clear_special_drawers();
            Ok(Some(bridge.snapshot()))
        }
        "daw.welcome.open" => {
            let open = params.get("open").and_then(Value::as_bool).unwrap_or(true);
            workspace.welcome_hub_visible = open;
            Ok(Some(bridge.snapshot()))
        }
        "daw.visualizer.reset" => {
            let _ = workspace
                .visualizer_suite
                .apply_action(VisualizerSuiteAction::ResetSpectrumPeakHold);
            let _ = workspace
                .visualizer_suite
                .apply_action(VisualizerSuiteAction::ResetLoudnessAndClip);
            let _ = workspace
                .visualizer_suite
                .apply_action(VisualizerSuiteAction::ClearGoniometerTrail);
            Ok(Some(bridge.snapshot()))
        }
        _ => Ok(None),
    }
}
