use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_app::{CommandRisk, ControlCommandSpec};
use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, Timebase};
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, CollabStatusSummary, EngineSnapshot, EngineStatus, ExportState, MeterLevels,
    SynthParamKey, SynthParamsSnapshot, TransportState, UiEngineBridge, UiEngineCommand,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, parse_theme_value};
use crate::views::WorkspaceViewState;
use crate::views::layout::{BottomDrawerTab, ToastNotice};
use crate::views::meters::{WorkspaceTelemetry, linear_to_dbfs};
use crate::views::viewmodel::{
    NoteUpdateSpec, QuantizeGrid, WorkspaceAction, compile_workspace_action,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlInspectSummary {
    pub project_name: String,
    pub project_revision: u64,
    pub theme: String,
    pub engine_status: EngineStatus,
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub bpm: f32,
    pub position: String,
    pub playhead_tick: u64,
    pub meters: MeterLevels,
    pub master_peak_dbfs_l: f32,
    pub master_peak_dbfs_r: f32,
    pub active_track_index: usize,
    pub track_count: usize,
    pub active_drawer_tab: String,
    pub bottom_drawer_open: bool,
    pub right_inspector_open: bool,
    pub dsp_load_percent: f32,
    pub xrun_count: u64,
    pub swap_deferred_count: u64,
    pub track_meter_count: usize,
    pub bus_meter_count: usize,
    pub synth_params: SynthParamsSnapshot,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub export_state: ExportState,
    pub export_integrated_lufs: Option<f64>,
    pub export_true_peak_dbtp: Option<f64>,
    pub collab_preview_active: bool,
    pub collab_active_slot: Option<String>,
    pub collab_pending_changes: usize,
    pub collab_diff_summary: String,
    pub last_actor: Option<String>,
}

impl ControlInspectSummary {
    pub fn from_snapshot(snapshot: &EngineSnapshot, theme: ThemeKind) -> Self {
        Self {
            project_name: snapshot.project_name.clone(),
            project_revision: snapshot.project_revision,
            theme: theme_label(theme).to_string(),
            engine_status: snapshot.status,
            transport: snapshot.transport,
            loop_enabled: snapshot.loop_enabled,
            bpm: snapshot.bpm(),
            position: snapshot.formatted_position(),
            playhead_tick: snapshot.playhead_tick,
            meters: snapshot.meters,
            master_peak_dbfs_l: sanitize_dbfs(linear_to_dbfs(snapshot.meters.left_peak)),
            master_peak_dbfs_r: sanitize_dbfs(linear_to_dbfs(snapshot.meters.right_peak)),
            active_track_index: snapshot.active_track_index,
            track_count: snapshot.tracks.len(),
            active_drawer_tab: drawer_tab_slug(BottomDrawerTab::PianoRoll).to_string(),
            bottom_drawer_open: true,
            right_inspector_open: true,
            dsp_load_percent: 0.0,
            xrun_count: 0,
            swap_deferred_count: 0,
            track_meter_count: 0,
            bus_meter_count: 0,
            synth_params: snapshot.synth_params,
            can_undo: snapshot.can_undo,
            can_redo: snapshot.can_redo,
            undo_depth: snapshot.undo_depth,
            redo_depth: snapshot.redo_depth,
            export_state: snapshot.export_state.clone(),
            export_integrated_lufs: None,
            export_true_peak_dbtp: None,
            collab_preview_active: false,
            collab_active_slot: None,
            collab_pending_changes: 0,
            collab_diff_summary: "智能协同就绪：暂无待审变更".to_string(),
            last_actor: snapshot.last_actor.clone(),
        }
    }

    pub fn from_workspace(
        snapshot: &EngineSnapshot,
        theme: ThemeKind,
        workspace: &WorkspaceViewState,
        telemetry: &WorkspaceTelemetry,
        collab: &CollabStatusSummary,
        export_lufs: Option<f64>,
        export_dbtp: Option<f64>,
    ) -> Self {
        let mut summary = Self::from_snapshot(snapshot, theme);
        summary.active_drawer_tab = drawer_tab_slug(workspace.layout.bottom_drawer_tab).to_string();
        summary.bottom_drawer_open = workspace.layout.bottom_drawer_open;
        summary.right_inspector_open = workspace.layout.right_inspector_open;
        summary.dsp_load_percent = telemetry.dsp_load_percent;
        summary.xrun_count = telemetry.xrun_count;
        summary.swap_deferred_count = telemetry.swap_deferred_count;
        summary.track_meter_count = telemetry.track_meters.len();
        summary.bus_meter_count = telemetry.bus_meters.len();
        summary.export_integrated_lufs = export_lufs;
        summary.export_true_peak_dbtp = export_dbtp;
        summary.collab_preview_active = collab.preview_active;
        summary.collab_active_slot = collab.active_slot.map(|slot| match slot {
            PreviewSlot::BaselineA => "baseline_a".to_string(),
            PreviewSlot::CandidateB => "candidate_b".to_string(),
        });
        summary.collab_pending_changes = collab.pending_changes;
        summary.collab_diff_summary = collab.diff_summary_text.clone();
        summary
    }
}

fn sanitize_dbfs(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-120.0, 6.0)
    } else {
        -120.0
    }
}

pub fn drawer_tab_slug(tab: BottomDrawerTab) -> &'static str {
    match tab {
        BottomDrawerTab::PianoRoll => "piano_roll",
        BottomDrawerTab::Mixer => "mixer",
        BottomDrawerTab::Whitebox => "whitebox",
    }
}

pub fn parse_drawer_tab(raw: &str) -> Option<BottomDrawerTab> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "piano_roll" | "pianoroll" | "钢琴卷帘" => Some(BottomDrawerTab::PianoRoll),
        "mixer" | "混音台" => Some(BottomDrawerTab::Mixer),
        "whitebox" | "白盒参数" => Some(BottomDrawerTab::Whitebox),
        _ => None,
    }
}

pub fn theme_label(theme: ThemeKind) -> &'static str {
    match theme {
        ThemeKind::Light => "light",
        ThemeKind::Dark | ThemeKind::HighContrast => "dark",
    }
}

pub fn daw_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        ControlCommandSpec {
            name: "daw.transport.play".to_string(),
            description: "开始播放当前工程".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.transport.stop".to_string(),
            description: "停止播放并归零播放头".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.transport.seek".to_string(),
            description: "定位播放头到指定音乐刻度".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["tick"],
                "properties": { "tick": { "type": "integer", "minimum": 0 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.transport.loop".to_string(),
            description: "设置或切换循环播放开关".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": { "enabled": { "type": "boolean" } }
            }),
        },
        ControlCommandSpec {
            name: "daw.transport.bpm".to_string(),
            description: "设置工程速度 BPM".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["bpm"],
                "properties": { "bpm": { "type": "number", "minimum": 20, "maximum": 400 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.synth.set_param".to_string(),
            description: "修改当前轨道白盒合成器参数".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["key", "value"],
                "properties": {
                    "key": { "type": "string" },
                    "value": { "type": "number" }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.fx.set_param".to_string(),
            description: "平滑调节指定轨道效果器或音源节点参数".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "node_id", "key", "value"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_id": { "type": "integer", "minimum": 1 },
                    "key": { "type": "string" },
                    "value": { "type": "number" }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.fx.set_bypass".to_string(),
            description: "切换指定轨道效果器旁路状态".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "node_id", "bypass"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "node_id": { "type": "integer", "minimum": 1 },
                    "bypass": { "type": "boolean" }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.track.add".to_string(),
            description: "在编曲时间轴新增一条音轨".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "color_index": { "type": "integer", "minimum": 0, "maximum": 11 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.track.remove".to_string(),
            description: "删除指定音轨".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id"],
                "properties": { "track_id": { "type": "integer", "minimum": 1 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.track.select".to_string(),
            description: "选中指定音轨索引".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_index"],
                "properties": { "track_index": { "type": "integer", "minimum": 0 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.clip.split".to_string(),
            description: "在指定刻度切分编曲片段".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id", "split_tick"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "split_tick": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.clip.duplicate".to_string(),
            description: "复制编曲片段到目标刻度".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id", "target_start_tick"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "target_start_tick": { "type": "integer", "minimum": 0 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.clip.move".to_string(),
            description: "移动或缩放编曲片段区间".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id", "start_tick", "duration_ticks"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "start_tick": { "type": "integer", "minimum": 0 },
                    "duration_ticks": { "type": "integer", "minimum": 1 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.note.add".to_string(),
            description: "在钢琴卷帘中新增音符".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id", "start_offset", "duration", "pitch"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "start_offset": { "type": "integer", "minimum": 0 },
                    "duration": { "type": "integer", "minimum": 1 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                    "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.note.update".to_string(),
            description: "更新钢琴卷帘音符位置、量化或力度".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["track_id", "clip_id", "note_id"],
                "properties": {
                    "track_id": { "type": "integer", "minimum": 1 },
                    "clip_id": { "type": "integer", "minimum": 1 },
                    "note_id": { "type": "integer", "minimum": 1 },
                    "start_offset": { "type": "integer", "minimum": 0 },
                    "duration": { "type": "integer", "minimum": 1 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                    "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.drawer.tab".to_string(),
            description: "切换底部抽屉页签（钢琴卷帘/混音台/白盒参数）".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["tab"],
                "properties": {
                    "tab": { "type": "string", "enum": ["piano_roll", "mixer", "whitebox"] }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.drawer.toggle".to_string(),
            description: "展开或折叠底部抽屉".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.collab.preview_begin".to_string(),
            description: "开启智能协同预览会话用于变更对比与 A/B 试听".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": {
                    "bpm": { "type": "number", "minimum": 20, "maximum": 400 },
                    "label": { "type": "string" }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.collab.preview_slot".to_string(),
            description: "实时切换 A/B 试听槽位（基线 A 或候选 B）".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["slot"],
                "properties": {
                    "slot": { "type": "string", "enum": ["baseline_a", "candidate_b"] }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.collab.preview_commit".to_string(),
            description: "确认并提交当前智能协同候选变更".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.collab.preview_discard".to_string(),
            description: "放弃当前智能协同预览会话".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.collab.rollback".to_string(),
            description: "一键回滚工程到指定历史版本".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": { "revision": { "type": "integer", "minimum": 0 } }
            }),
        },
        ControlCommandSpec {
            name: "daw.live.note_on".to_string(),
            description: "触发实时试奏音符".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["pitch"],
                "properties": {
                    "track_index": { "type": "integer", "minimum": 0 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 },
                    "velocity": { "type": "integer", "minimum": 1, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.live.note_off".to_string(),
            description: "释放实时试奏音符".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["pitch"],
                "properties": {
                    "track_index": { "type": "integer", "minimum": 0 },
                    "pitch": { "type": "integer", "minimum": 0, "maximum": 127 }
                }
            }),
        },
        ControlCommandSpec {
            name: "daw.history.undo".to_string(),
            description: "撤销最近一次工程变更".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.history.redo".to_string(),
            description: "重做最近一次撤销的工程变更".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({ "type": "object", "properties": {} }),
        },
        ControlCommandSpec {
            name: "daw.export.wav".to_string(),
            description: "导出当前工程为立体声 WAV 文件".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "properties": { "file_name": { "type": "string" } }
            }),
        },
        ControlCommandSpec {
            name: "daw.theme.set".to_string(),
            description: "切换应用明暗主题".to_string(),
            risk: CommandRisk::Mutating,
            params_schema: json!({
                "type": "object",
                "required": ["theme"],
                "properties": { "theme": { "type": "string", "enum": ["dark", "light"] } }
            }),
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlActionResult {
    pub snapshot: EngineSnapshot,
    pub theme: ThemeKind,
}

pub fn execute_control_action(
    bridge: &mut dyn UiEngineBridge,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<ControlActionResult, BridgeError> {
    let mut workspace = WorkspaceViewState::default();
    execute_workspace_control_action(
        bridge,
        &mut workspace,
        current_theme,
        default_export_dir,
        name,
        params,
    )
}

pub fn execute_workspace_control_action(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    current_theme: ThemeKind,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<ControlActionResult, BridgeError> {
    let mut theme = current_theme;
    let snapshot = match name {
        "daw.transport.play" => bridge.dispatch(UiEngineCommand::Play)?,
        "daw.transport.stop" => bridge.dispatch(UiEngineCommand::Stop)?,
        "daw.transport.seek" => {
            let tick = params
                .get("tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 tick 位置".to_string()))?;
            bridge.dispatch(UiEngineCommand::SeekTick(tick))?
        }
        "daw.transport.loop" => {
            if let Some(enabled) = params.get("enabled").and_then(Value::as_bool) {
                bridge.dispatch(UiEngineCommand::SetLoop(enabled))?
            } else {
                bridge.dispatch(UiEngineCommand::ToggleLoop)?
            }
        }
        "daw.transport.bpm" => {
            let bpm = params
                .get("bpm")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 bpm 数值".to_string()))?;
            let bpm_milli = (bpm * 1_000.0).round() as u32;
            bridge.dispatch(UiEngineCommand::SetBpmMilli {
                bpm_milli,
                actor: Actor::Agent,
            })?
        }
        "daw.synth.set_param" => {
            let key_raw = params
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数键名 key".to_string()))?;
            let key = SynthParamKey::parse(key_raw)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未知合成器参数：{key_raw}")))?;
            let value = params
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数数值 value".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetSynthParam {
                key,
                value,
                actor: Actor::Agent,
            })?
        }
        "daw.fx.set_param" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let node_id = PatchNodeId::new(
                params
                    .get("node_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 node_id".to_string()))?,
            );
            let param_key = params
                .get("key")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数键名 key".to_string()))?
                .to_string();
            let value = params
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少参数数值 value".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetNodeFloatParam {
                track_id,
                node_id,
                param_key,
                value,
                actor: Actor::Agent,
            })?
        }
        "daw.fx.set_bypass" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let node_id = PatchNodeId::new(
                params
                    .get("node_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 node_id".to_string()))?,
            );
            let bypass = params
                .get("bypass")
                .and_then(Value::as_bool)
                .ok_or_else(|| BridgeError::InvalidParam("缺少旁路布尔值 bypass".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetNodeBypass {
                track_id,
                node_id,
                bypass,
                actor: Actor::Agent,
            })?
        }
        "daw.track.add" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("新音轨")
                .to_string();
            let color_index = params
                .get("color_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u8;
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::AddTrack { name, color_index },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译新增音轨事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.track.remove" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::RemoveTrack { track_id },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译删除音轨事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.track.select" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 track_index".to_string()))?
                as usize;
            let snap = bridge.dispatch(UiEngineCommand::SelectTrack(track_index))?;
            if let Some(track) = snap.tracks.get(snap.active_track_index) {
                workspace.timeline.selected_track_id = Some(TrackId::new(track.id));
            }
            snap
        }
        "daw.clip.split" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let clip_id = ClipId::new(
                params
                    .get("clip_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 clip_id".to_string()))?,
            );
            let split_tick = params
                .get("split_tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 split_tick".to_string()))?;
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::SplitMidiClip {
                    track_id,
                    clip_id,
                    split_tick,
                },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译切分片段事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.clip.duplicate" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let source_clip_id = ClipId::new(
                params
                    .get("clip_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 clip_id".to_string()))?,
            );
            let target_start_tick = params
                .get("target_start_tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 target_start_tick".to_string()))?;
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::DuplicateMidiClip {
                    track_id,
                    source_clip_id,
                    target_start_tick,
                },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译复制片段事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.clip.move" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let clip_id = ClipId::new(
                params
                    .get("clip_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 clip_id".to_string()))?,
            );
            let start_tick = params
                .get("start_tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 start_tick".to_string()))?;
            let duration_ticks = params
                .get("duration_ticks")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 duration_ticks".to_string()))?;
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::MoveMidiClip {
                    track_id,
                    clip_id,
                    start_tick,
                    duration_ticks,
                },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译移动片段事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.note.add" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let clip_id = ClipId::new(
                params
                    .get("clip_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 clip_id".to_string()))?,
            );
            let start_offset = params
                .get("start_offset")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 start_offset".to_string()))?;
            let duration = params
                .get("duration")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少 duration".to_string()))?;
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效 pitch".to_string()))?;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::AddMidiNote {
                    track_id,
                    clip_id,
                    start_offset,
                    duration,
                    pitch,
                    velocity,
                },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译新增音符事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.note.update" => {
            let track_id = TrackId::new(
                params
                    .get("track_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 track_id".to_string()))?,
            );
            let clip_id = ClipId::new(
                params
                    .get("clip_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 clip_id".to_string()))?,
            );
            let note_id = NoteId::new(
                params
                    .get("note_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| BridgeError::InvalidParam("缺少 note_id".to_string()))?,
            );
            let start_offset = params.get("start_offset").and_then(Value::as_u64);
            let duration = params.get("duration").and_then(Value::as_u64);
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok());
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok());
            if let Some(grid_idx) = params.get("quantize_index").and_then(Value::as_u64) {
                workspace.piano_roll.quantize_grid = QuantizeGrid::from_index(grid_idx as usize);
            }
            let project = bridge.active_project();
            let tx = compile_workspace_action(
                &project,
                &WorkspaceAction::BatchUpdateMidiNotes {
                    track_id,
                    clip_id,
                    updates: vec![NoteUpdateSpec {
                        note_id,
                        start_offset,
                        duration,
                        pitch,
                        velocity,
                    }],
                },
                Actor::Agent,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            .ok_or_else(|| BridgeError::InvalidParam("无法编译更新音符事务".to_string()))?;
            bridge.dispatch_transaction(tx)?
        }
        "daw.drawer.tab" => {
            let tab_raw = params
                .get("tab")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少抽屉页签 tab".to_string()))?;
            let tab = parse_drawer_tab(tab_raw)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未知抽屉页签：{tab_raw}")))?;
            workspace.layout.select_bottom_tab(tab);
            bridge.snapshot()
        }
        "daw.drawer.toggle" => {
            workspace.layout.toggle_bottom_drawer();
            bridge.snapshot()
        }
        "daw.collab.preview_begin" => {
            let current_project = bridge.active_project();
            let target_bpm = params
                .get("bpm")
                .and_then(Value::as_f64)
                .map(|b| (b * 1_000.0).round() as u32)
                .unwrap_or_else(|| {
                    (current_project.timebase.bpm_milli().get() + 8_000)
                        .clamp(MIN_BPM_MILLI, MAX_BPM_MILLI)
                });
            let label = params
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("智能协同候选编曲");
            let bpm = BpmMilli::new(target_bpm.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI))
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let next_tb = Timebase::new(bpm, current_project.timebase.time_signature());
            let status = bridge
                .collab_begin_preview(label, vec![Command::SetTimebase { timebase: next_tb }])?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "智能协同 · 变更对比已就绪".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.preview_slot" => {
            let slot_raw = params
                .get("slot")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少试听槽位 slot".to_string()))?;
            let slot = match slot_raw.trim().to_ascii_lowercase().as_str() {
                "baseline_a" | "a" => PreviewSlot::BaselineA,
                "candidate_b" | "b" => PreviewSlot::CandidateB,
                other => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知 A/B 试听槽位：{other}"
                    )));
                }
            };
            let status = bridge.collab_switch_preview_slot(slot)?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "A/B 试听已切换".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.preview_commit" => {
            let status = bridge.collab_commit_preview()?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "智能协同变更已合入".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.preview_discard" => {
            let status = bridge.collab_discard_preview()?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已放弃智能协同候选变更".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.rollback" => {
            let target_rev = params.get("revision").and_then(Value::as_u64).unwrap_or(0);
            let status = bridge.collab_rollback_to_revision(target_rev)?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已执行一键回滚".to_string(),
                detail: Some(format!("已恢复至版本 {target_rev}")),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.live.note_on" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            bridge.dispatch(UiEngineCommand::LiveNoteOn {
                track_index,
                pitch,
                velocity,
            })?
        }
        "daw.live.note_off" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = params
                .get("pitch")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
            bridge.dispatch(UiEngineCommand::LiveNoteOff { track_index, pitch })?
        }
        "daw.history.undo" => bridge.dispatch(UiEngineCommand::Undo)?,
        "daw.history.redo" => bridge.dispatch(UiEngineCommand::Redo)?,
        "daw.export.wav" => {
            let file_name = params
                .get("file_name")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_EXPORT_FILE_NAME)
                .to_string();
            let snap = bridge.dispatch(UiEngineCommand::ExportWav {
                output_dir: default_export_dir.to_path_buf(),
                file_name,
            })?;
            if let ExportState::Completed { path, bytes } = &snap.export_state {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(DEFAULT_EXPORT_FILE_NAME);
                workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("导出完成：{name}"),
                    detail: Some(format!("{} KB", bytes / 1024)),
                    is_error: false,
                });
            }
            snap
        }
        "daw.theme.set" => {
            let raw = params
                .get("theme")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少主题值 theme".to_string()))?;
            theme =
                parse_theme_value(raw).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            bridge.snapshot()
        }
        other => {
            return Err(BridgeError::InvalidParam(format!("未知控制指令：{other}")));
        }
    };

    Ok(ControlActionResult { snapshot, theme })
}
