use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::autosave::RecoveryAction;
use unbound_daw_core::midi_record::{MidiQuantizeGrid, MidiRecordMode};

use crate::bridge::{
    BridgeError, DEFAULT_SMF_FILE_NAME, EngineSnapshot, UiEngineBridge, UiEngineCommand,
};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::control::actions::{destructive_cmd, empty_schema, mutating_cmd, resolve_target_track};
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;

pub(crate) fn midi_audio_control_commands() -> Vec<ControlCommandSpec> {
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
        destructive_cmd(
            "daw.autosave.restore",
            "从自动保存快照恢复工程",
            empty_schema(),
        ),
        destructive_cmd(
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
            "daw.midi.record.toggle",
            "开启或停止实时 MIDI 录谱并提交片段",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.midi.record.mode",
            "切换 MIDI 录谱叠录或覆盖模式与量化网格",
            json!({ "type": "object", "properties": { "mode": { "type": "string" }, "quantize": { "type": "string" } } }),
        ),
        mutating_cmd(
            "daw.midi.port.cycle",
            "轮换当前活动 MIDI 输入端口",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.midi.loopback.inject",
            "通过虚拟回环端口注入测试 MIDI 音符并录谱",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "pitch": { "type": "integer" }, "velocity": { "type": "integer" }, "start_tick": { "type": "integer" }, "duration_ticks": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_clip.import",
            "导入本地 WAV 音频片段到编曲时间轴并生成波形金字塔",
            json!({ "type": "object", "properties": { "track_id": { "type": "integer" }, "track_index": { "type": "integer" }, "path": { "type": "string" }, "file_name": { "type": "string" }, "start_tick": { "type": "integer" } } }),
        ),
    ]
}

fn parse_record_mode(raw: &str) -> Result<MidiRecordMode, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "overdub" | "叠录" => Ok(MidiRecordMode::Overdub),
        "replace" | "覆盖" => Ok(MidiRecordMode::Replace),
        other => Err(BridgeError::InvalidParam(format!("未知录谱模式：{other}"))),
    }
}

fn parse_quantize_grid(raw: &str) -> Result<MidiQuantizeGrid, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" | "关闭" => Ok(MidiQuantizeGrid::Off),
        "quarter" | "1/4" => Ok(MidiQuantizeGrid::Quarter),
        "eighth" | "1/8" => Ok(MidiQuantizeGrid::Eighth),
        "sixteenth" | "1/16" => Ok(MidiQuantizeGrid::Sixteenth),
        "thirty_second" | "1/32" => Ok(MidiQuantizeGrid::ThirtySecond),
        "triplet_eighth" | "1/8t" => Ok(MidiQuantizeGrid::TripletEighth),
        other => Err(BridgeError::InvalidParam(format!(
            "未知录谱量化网格：{other}"
        ))),
    }
}

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    let snapshot = match name {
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
            bridge.snapshot()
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
            bridge.snapshot()
        }
        "daw.autosave.write" => {
            let slot = bridge.write_autosave_snapshot()?;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("自动保存完成（槽位 #{}）", slot.slot_id),
                detail: Some(format!("版本 {}", slot.project_revision.get())),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.autosave.simulate_recovery" => {
            let _ = bridge.write_autosave_snapshot()?;
            workspace.recovery_candidate = bridge.detect_startup_recovery();
            bridge.snapshot()
        }
        "daw.autosave.restore" => {
            let maybe = bridge.apply_startup_recovery(RecoveryAction::Recover)?;
            workspace.recovery_candidate = None;
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已从自动保存恢复工程".to_string(),
                detail: None,
                is_error: false,
            });
            maybe.unwrap_or_else(|| bridge.snapshot())
        }
        "daw.autosave.dismiss" => {
            let _ = bridge.apply_startup_recovery(RecoveryAction::Discard)?;
            workspace.recovery_candidate = None;
            bridge.snapshot()
        }
        "daw.autosave.keep_backup" => {
            let _ = bridge.apply_startup_recovery(RecoveryAction::KeepBackup)?;
            workspace.recovery_candidate = None;
            bridge.snapshot()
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
            bridge.snapshot()
        }
        "daw.midi.record.toggle" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let snap = bridge.toggle_midi_record(track_id)?;
            let msg = if snap.is_recording() {
                "已开启实时 MIDI 录谱"
            } else {
                "已停止实时 MIDI 录谱"
            };
            workspace.midi_recording = Some(snap);
            workspace.layout.toast_notice = Some(ToastNotice {
                message: msg.to_string(),
                detail: None,
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.midi.record.mode" => {
            if let Some(mode_raw) = params.get("mode").and_then(Value::as_str) {
                let mode = parse_record_mode(mode_raw)?;
                workspace.midi_recording = Some(bridge.set_midi_record_mode(mode));
            }
            if let Some(grid_raw) = params.get("quantize").and_then(Value::as_str) {
                let grid = parse_quantize_grid(grid_raw)?;
                workspace.midi_recording = Some(bridge.set_midi_record_quantize(grid));
            }
            bridge.snapshot()
        }
        "daw.midi.port.cycle" => {
            let snap = bridge.cycle_midi_input_port();
            workspace.midi_recording = Some(snap);
            bridge.snapshot()
        }
        "daw.midi.loopback.inject" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
            let pitch = params.get("pitch").and_then(Value::as_u64).unwrap_or(60) as u8;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .unwrap_or(104) as u8;
            let start_tick = params
                .get("start_tick")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let duration_ticks = params
                .get("duration_ticks")
                .and_then(Value::as_u64)
                .unwrap_or(480);
            let snap = bridge.inject_midi_loopback_note(
                track_id,
                pitch,
                velocity,
                start_tick,
                duration_ticks,
            )?;
            workspace.midi_recording = Some(snap);
            bridge.snapshot()
        }
        "daw.audio_clip.import" => {
            let track_id = resolve_target_track(bridge, workspace, params)?;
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
            let start_tick = params
                .get("start_tick")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let res = bridge.import_audio_clip_wav(track_id, &path, start_tick)?;
            workspace.waveform_peaks = bridge.waveform_peaks();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: format!("已导入音频片段：{}", res.name),
                detail: Some(format!("{} Hz · {} 声道", res.sample_rate_hz, res.channels)),
                is_error: false,
            });
            bridge.snapshot()
        }
        _ => return Ok(None),
    };
    Ok(Some(snapshot))
}
