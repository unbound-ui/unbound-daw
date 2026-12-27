use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::{CommandRisk, ControlCommandSpec};
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::autosave::RecoveryAction;
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{AutomationLaneId, AutomationPointId, TrackId};
use unbound_daw_core::patch::{FiniteF64, ParamKey};
use unbound_daw_dsp::NODE_KIND_FX_SVF_FILTER;

use crate::bridge::{
    BridgeError, DEFAULT_SMF_FILE_NAME, DEFAULT_SOUND_MATCH_ITERATIONS, EngineSnapshot,
    UiEngineBridge, UiEngineCommand,
};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;
use crate::views::viewmodel::{WorkspaceAction, compile_workspace_action};

fn mutating_cmd(name: &str, description: &str, params_schema: Value) -> ControlCommandSpec {
    ControlCommandSpec {
        name: name.to_string(),
        description: description.to_string(),
        risk: CommandRisk::Mutating,
        params_schema,
    }
}

fn empty_schema() -> Value {
    json!({ "type": "object", "properties": {} })
}

pub fn e4_control_commands() -> Vec<ControlCommandSpec> {
    vec![
        mutating_cmd(
            "daw.smf.export",
            "将当前工程导出为标准 MIDI 文件",
            json!({ "type": "object", "properties": { "file_name": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.smf.import",
            "导入标准 MIDI 文件到当前工程",
            json!({ "type": "object", "properties": { "path": { "type": "string" }, "file_name": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.autosave.write",
            "立即写入自动保存快照槽位",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.autosave.simulate_recovery",
            "写入自动保存并模拟异常退出以显示启动恢复横幅",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.autosave.restore",
            "从自动保存快照恢复工程",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.autosave.dismiss",
            "忽略当前自动保存恢复提示",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.autosave.keep_backup",
            "保留自动保存备份并关闭恢复横幅",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.midi.input",
            "向无锁实时输入队列注入外部 MIDI 短消息",
            json!({ "type": "object", "properties": { "status": { "type": "integer" }, "data1": { "type": "integer" }, "data2": { "type": "integer" }, "pitch": { "type": "integer" }, "velocity": { "type": "integer" }, "note_off": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.automation.toggle",
            "切换时间轴自动化曲线层显示开关",
            json!({ "type": "object", "properties": { "enabled": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.automation.ensure_lane",
            "为指定音轨创建或选中自动化曲线轨",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "target": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.automation.upsert_point",
            "新增或更新自动化曲线关键帧",
            json!({ "type": "object", "required": ["tick", "value"], "properties": { "lane_id": { "type": "integer" }, "point_id": { "type": "integer" }, "tick": { "type": "integer" }, "value": { "type": "number" }, "curve": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.automation.remove_point",
            "删除指定自动化曲线关键帧",
            json!({ "type": "object", "required": ["point_id"], "properties": { "lane_id": { "type": "integer" }, "point_id": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.import_ref",
            "导入参考 WAV 音频用于音色匹配",
            json!({ "type": "object", "properties": { "path": { "type": "string" }, "file_name": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.start",
            "启动音色匹配寻优会话",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "reference_path": { "type": "string" }, "max_iterations": { "type": "integer" }, "run_immediately": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.step",
            "推进音色匹配寻优迭代步数",
            json!({ "type": "object", "properties": { "max_steps": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.preview",
            "切换音色匹配 A/B 或参考音试听模式",
            json!({ "type": "object", "required": ["mode"], "properties": { "mode": { "type": "string" }, "candidate_index": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.apply",
            "一键应用音色匹配候选参数到当前音轨",
            json!({ "type": "object", "properties": { "candidate_index": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.rollback",
            "一键回滚音色匹配变更至原始音色",
            empty_schema(),
        ),
    ]
}

fn resolve_target_track(
    bridge: &dyn UiEngineBridge,
    workspace: &WorkspaceViewState,
    params: &Value,
) -> Result<TrackId, BridgeError> {
    if let Some(raw_id) = params.get("track_id").and_then(Value::as_u64) {
        return Ok(TrackId::new(raw_id));
    }
    let project = bridge.active_project();
    if let Some(index) = params.get("track_index").and_then(Value::as_u64) {
        return project
            .tracks
            .keys()
            .nth(index as usize)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index as usize));
    }
    workspace
        .timeline
        .selected_track_id
        .or_else(|| project.tracks.keys().next().copied())
        .ok_or_else(|| BridgeError::InvalidParam("当前工程无可操作音轨".to_string()))
}

fn parse_automation_curve(raw: Option<&str>) -> AutomationCurve {
    match raw.unwrap_or("linear").trim().to_ascii_lowercase().as_str() {
        "step" => AutomationCurve::Step,
        "exponential" | "exp" => AutomationCurve::Exponential {
            tension: FiniteF64::new(0.35).unwrap_or_else(|_| unreachable!()),
        },
        _ => AutomationCurve::Linear,
    }
}

fn resolve_automation_target(
    bridge: &dyn UiEngineBridge,
    track_id: TrackId,
    raw_target: Option<&str>,
) -> Result<AutomationTarget, BridgeError> {
    let kind = raw_target
        .unwrap_or("track_gain_db")
        .trim()
        .to_ascii_lowercase();
    match kind.as_str() {
        "track_gain_db" | "gain" | "gain_db" | "音量" => {
            Ok(AutomationTarget::TrackGainDb { track_id })
        }
        "track_pan" | "pan" | "声像" => Ok(AutomationTarget::TrackPan { track_id }),
        "cutoff_hz" | "cutoff" | "resonance" | "q" => {
            let project = bridge.active_project();
            let track = project
                .tracks
                .get(&track_id)
                .ok_or_else(|| BridgeError::InvalidParam("指定音轨不存在".to_string()))?;
            let node_id = track
                .patch
                .nodes
                .values()
                .find(|n| n.kind.as_str() == NODE_KIND_FX_SVF_FILTER)
                .or_else(|| track.patch.nodes.values().next())
                .map(|n| n.id)
                .ok_or_else(|| BridgeError::InvalidParam("目标音轨未找到效果节点".to_string()))?;
            let param_name = if kind == "resonance" || kind == "q" {
                "resonance"
            } else {
                "cutoff_hz"
            };
            let param_key = ParamKey::new(param_name)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            Ok(AutomationTarget::TrackNodeParam {
                track_id,
                node_id,
                param_key,
            })
        }
        other => Err(BridgeError::InvalidParam(format!(
            "未知自动化目标参数：{other}"
        ))),
    }
}

fn parse_preview_mode(raw: &str) -> Result<AudioToPatchPreviewMode, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "original" | "original_patch" | "a" | "baseline_a" => {
            Ok(AudioToPatchPreviewMode::OriginalPatch)
        }
        "candidate" | "candidate_patch" | "b" | "candidate_b" => {
            Ok(AudioToPatchPreviewMode::CandidatePatch)
        }
        "reference" | "reference_audio" | "ref" => Ok(AudioToPatchPreviewMode::ReferenceAudio),
        other => Err(BridgeError::InvalidParam(format!(
            "未知音色匹配试听模式：{other}"
        ))),
    }
}

pub fn execute_e4_control_action(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<EngineSnapshot, BridgeError> {
    match name {
        "daw.smf.export" => {
            let file_name = params
                .get("file_name")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_SMF_FILE_NAME);
            let res = bridge.export_smf(default_export_dir, file_name)?;
            let name_disp = res
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(DEFAULT_SMF_FILE_NAME);
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("MIDI 导出完成：{name_disp}"),
                detail: Some(format!(
                    "{} B · {} 轨 · {} 音符",
                    res.bytes, res.track_count, res.note_count
                )),
                is_error: false,
            });
            Ok(bridge.snapshot())
        }
        "daw.smf.import" => {
            let path = if let Some(p) = params.get("path").and_then(Value::as_str) {
                PathBuf::from(p)
            } else {
                let file_name = params
                    .get("file_name")
                    .and_then(Value::as_str)
                    .unwrap_or(DEFAULT_SMF_FILE_NAME);
                default_export_dir.join(file_name)
            };
            let res = bridge.import_smf(&path)?;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("MIDI 导入完成：{}", res.project_name),
                detail: Some(format!("{} 轨 · {} 音符", res.track_count, res.note_count)),
                is_error: false,
            });
            Ok(bridge.snapshot())
        }
        "daw.autosave.write" => {
            let slot = bridge.write_autosave_snapshot()?;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("自动保存完成（槽位 #{}）", slot.slot_id),
                detail: Some(format!("版本 {}", slot.project_revision.get())),
                is_error: false,
            });
            Ok(bridge.snapshot())
        }
        "daw.autosave.simulate_recovery" => {
            let _ = bridge.write_autosave_snapshot()?;
            workspace.recovery_candidate = bridge.detect_startup_recovery();
            Ok(bridge.snapshot())
        }
        "daw.autosave.restore" => {
            let maybe = bridge.apply_startup_recovery(RecoveryAction::Recover)?;
            workspace.recovery_candidate = None;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已从自动保存恢复工程".to_string(),
                detail: None,
                is_error: false,
            });
            Ok(maybe.unwrap_or_else(|| bridge.snapshot()))
        }
        "daw.autosave.dismiss" => {
            let _ = bridge.apply_startup_recovery(RecoveryAction::Discard)?;
            workspace.recovery_candidate = None;
            Ok(bridge.snapshot())
        }
        "daw.autosave.keep_backup" => {
            let _ = bridge.apply_startup_recovery(RecoveryAction::KeepBackup)?;
            workspace.recovery_candidate = None;
            Ok(bridge.snapshot())
        }
        "daw.midi.input" => {
            let bytes = if let (Some(st), Some(d1), Some(d2)) = (
                params.get("status").and_then(Value::as_u64),
                params.get("data1").and_then(Value::as_u64),
                params.get("data2").and_then(Value::as_u64),
            ) {
                [st as u8, d1 as u8, d2 as u8]
            } else {
                let pitch = params.get("pitch").and_then(Value::as_u64).unwrap_or(60) as u8;
                let note_off = params
                    .get("note_off")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let vel = if note_off {
                    0
                } else {
                    params
                        .get("velocity")
                        .and_then(Value::as_u64)
                        .unwrap_or(100) as u8
                };
                let status = if note_off { 0x80 } else { 0x90 };
                [status, pitch.min(127), vel.min(127)]
            };
            let _ = bridge.push_midi_input_bytes(bytes)?;
            Ok(bridge.snapshot())
        }
        "daw.automation.toggle" => {
            let desired = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(!workspace.timeline.automation.visible);
            workspace.timeline.automation.visible = desired;
            if desired && workspace.timeline.automation.selected_lane_id.is_none() {
                let project = bridge.active_project();
                workspace.timeline.automation.selected_lane_id =
                    project.automation_lanes.keys().next().copied();
            }
            Ok(bridge.snapshot())
        }
        "daw.automation.ensure_lane" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let target = resolve_automation_target(
                bridge,
                track_id,
                params.get("target").and_then(Value::as_str),
            )?;
            let project = bridge.active_project();
            let action = WorkspaceAction::EnsureTrackAutomationLane {
                track_id,
                target: target.clone(),
            };
            if let Some(tx) = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
            {
                let _ = bridge.dispatch_transaction(tx)?;
            }
            let updated = bridge.active_project();
            let lane_id = updated
                .automation_lanes
                .values()
                .find(|l| l.target == target)
                .map(|l| l.id);
            workspace.timeline.automation.visible = true;
            workspace.timeline.automation.select_lane(lane_id);
            Ok(bridge.snapshot())
        }
        "daw.automation.upsert_point" => {
            let project = bridge.active_project();
            let lane_id = params
                .get("lane_id")
                .and_then(Value::as_u64)
                .map(AutomationLaneId::new)
                .or(workspace.timeline.automation.selected_lane_id)
                .or_else(|| project.automation_lanes.keys().next().copied())
                .ok_or_else(|| BridgeError::InvalidParam("未找到目标自动化轨".to_string()))?;
            let tick = params
                .get("tick")
                .and_then(Value::as_u64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 tick".to_string()))?;
            let value = params
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 value".to_string()))?;
            let point_id = params
                .get("point_id")
                .and_then(Value::as_u64)
                .map(AutomationPointId::new);
            let curve = parse_automation_curve(params.get("curve").and_then(Value::as_str));
            let action = WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id,
                tick,
                value,
                curve,
            };
            let tx = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .ok_or_else(|| BridgeError::InvalidParam("无法编译自动化关键帧事务".to_string()))?;
            let snap = bridge.dispatch_transaction(tx)?;
            workspace.timeline.automation.visible = true;
            workspace.timeline.automation.selected_lane_id = Some(lane_id);
            Ok(snap)
        }
        "daw.automation.remove_point" => {
            let project = bridge.active_project();
            let lane_id = params
                .get("lane_id")
                .and_then(Value::as_u64)
                .map(AutomationLaneId::new)
                .or(workspace.timeline.automation.selected_lane_id)
                .or_else(|| project.automation_lanes.keys().next().copied())
                .ok_or_else(|| BridgeError::InvalidParam("未找到目标自动化轨".to_string()))?;
            let point_id = params
                .get("point_id")
                .and_then(Value::as_u64)
                .map(AutomationPointId::new)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 point_id".to_string()))?;
            let action = WorkspaceAction::RemoveAutomationPoint { lane_id, point_id };
            let tx = compile_workspace_action(&project, &action, Actor::Agent)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
                .ok_or_else(|| BridgeError::InvalidParam("无法编译删除关键帧事务".to_string()))?;
            bridge.dispatch_transaction(tx)
        }
        "daw.audio_to_patch.import_ref" | "daw.sound_match.import_ref" => {
            let path = if let Some(p) = params.get("path").and_then(Value::as_str) {
                PathBuf::from(p)
            } else {
                let file_name = params
                    .get("file_name")
                    .and_then(Value::as_str)
                    .unwrap_or(DEFAULT_EXPORT_FILE_NAME);
                let candidate = default_export_dir.join(file_name);
                if !candidate.exists() {
                    let _ = bridge.dispatch(UiEngineCommand::ExportWav {
                        output_dir: default_export_dir.to_path_buf(),
                        file_name: file_name.to_string(),
                    })?;
                }
                candidate
            };
            let meta = bridge.import_reference_wav_path(&path)?;
            workspace.layout.select_sound_match_tab();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("已导入参考音频：{}", meta.file_name),
                detail: Some(format!(
                    "{:.1}s · {} Hz",
                    meta.duration_secs, meta.original_sample_rate_hz
                )),
                is_error: false,
            });
            Ok(bridge.snapshot())
        }
        "daw.audio_to_patch.start" | "daw.sound_match.start" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let ref_path = params
                .get("reference_path")
                .and_then(Value::as_str)
                .map(PathBuf::from);
            let max_iterations = params
                .get("max_iterations")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(DEFAULT_SOUND_MATCH_ITERATIONS);
            let run_immediately = params
                .get("run_immediately")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let snap =
                bridge.audio_to_patch_start(track_id, ref_path, max_iterations, run_immediately)?;
            workspace.layout.select_sound_match_tab();
            workspace.audio_to_patch = Some(snap);
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            Ok(bridge.snapshot())
        }
        "daw.audio_to_patch.step" | "daw.sound_match.step" => {
            let max_steps = params
                .get("max_steps")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(4);
            workspace.audio_to_patch = bridge.audio_to_patch_step(max_steps)?;
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            Ok(bridge.snapshot())
        }
        "daw.audio_to_patch.preview" | "daw.sound_match.preview" => {
            let mode_raw = params
                .get("mode")
                .and_then(Value::as_str)
                .ok_or_else(|| BridgeError::InvalidParam("缺少有效的 mode".to_string()))?;
            let mode = parse_preview_mode(mode_raw)?;
            let candidate_index = params
                .get("candidate_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let snap = bridge.audio_to_patch_preview(mode, candidate_index)?;
            workspace.audio_to_patch = Some(snap);
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            Ok(bridge.snapshot())
        }
        "daw.audio_to_patch.apply" | "daw.sound_match.apply" => {
            let candidate_index = params
                .get("candidate_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let snap = bridge.audio_to_patch_apply(candidate_index)?;
            workspace.audio_to_patch = bridge.audio_to_patch_snapshot();
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已应用音色匹配参数".to_string(),
                detail: None,
                is_error: false,
            });
            Ok(snap)
        }
        "daw.audio_to_patch.rollback" | "daw.sound_match.rollback" => {
            let snap = bridge.audio_to_patch_rollback()?;
            workspace.audio_to_patch = bridge.audio_to_patch_snapshot();
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            Ok(snap)
        }
        other => Err(BridgeError::InvalidParam(format!("未知控制指令：{other}"))),
    }
}
