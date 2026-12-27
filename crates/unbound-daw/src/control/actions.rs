use std::path::Path;

use serde_json::Value;
use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, Timebase};
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    BridgeError, EngineSnapshot, ExportState, SynthParamKey, UiEngineBridge, UiEngineCommand,
    format_export_toast_detail,
};
use crate::config::{DEFAULT_EXPORT_FILE_NAME, parse_theme_value};
use crate::control::parse_drawer_tab;
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;
use crate::views::viewmodel::{
    NoteUpdateSpec, QuantizeGrid, WorkspaceAction, compile_workspace_action,
};

fn req_u64(params: &Value, key: &str) -> Result<u64, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

fn req_f64(params: &Value, key: &str) -> Result<f64, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

fn req_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, BridgeError> {
    params
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| BridgeError::InvalidParam(format!("缺少有效的 {key}")))
}

fn dispatch_ws_tx(
    bridge: &mut dyn UiEngineBridge,
    action: &WorkspaceAction,
) -> Result<EngineSnapshot, BridgeError> {
    let project = bridge.active_project();
    let tx = compile_workspace_action(&project, action, Actor::Agent)
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?
        .ok_or_else(|| BridgeError::InvalidParam("无法编译工作区事务".to_string()))?;
    bridge.dispatch_transaction(tx)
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

fn resolve_track_id(bridge: &dyn UiEngineBridge, params: &Value) -> Result<TrackId, BridgeError> {
    if let Some(raw_id) = params.get("track_id").and_then(Value::as_u64) {
        return Ok(TrackId::new(raw_id));
    }
    if let Some(index) = params.get("track_index").and_then(Value::as_u64) {
        let project = bridge.active_project();
        return project
            .tracks
            .keys()
            .nth(index as usize)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index as usize));
    }
    Err(BridgeError::InvalidParam(
        "缺少有效的 track_id 或 track_index".to_string(),
    ))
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
            bridge.dispatch(UiEngineCommand::SeekTick(req_u64(params, "tick")?))?
        }
        "daw.transport.loop" => {
            if let Some(enabled) = params.get("enabled").and_then(Value::as_bool) {
                bridge.dispatch(UiEngineCommand::SetLoop(enabled))?
            } else {
                bridge.dispatch(UiEngineCommand::ToggleLoop)?
            }
        }
        "daw.transport.loop_region" => {
            let enabled = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let start_tick = params.get("start_tick").and_then(Value::as_u64);
            let end_tick = params.get("end_tick").and_then(Value::as_u64);
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::SetLoopRegion {
                    enabled,
                    start_tick,
                    end_tick,
                },
            )?
        }
        "daw.transport.bpm" => {
            let bpm_milli = (req_f64(params, "bpm")? * 1_000.0).round() as u32;
            bridge.dispatch(UiEngineCommand::SetBpmMilli {
                bpm_milli,
                actor: Actor::Agent,
            })?
        }
        "daw.mixer.set_gain" => {
            let track_id = resolve_track_id(bridge, params)?;
            let gain_db = req_f64(params, "gain_db")?;
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::SetTrackGainDb { track_id, gain_db },
            )?
        }
        "daw.mixer.set_pan" => {
            let track_id = resolve_track_id(bridge, params)?;
            let pan = req_f64(params, "pan")?;
            dispatch_ws_tx(bridge, &WorkspaceAction::SetTrackPan { track_id, pan })?
        }
        "daw.mixer.set_send" => {
            let track_id = resolve_track_id(bridge, params)?;
            let send_id = SendId::new(req_u64(params, "send_id")?);
            if let Some(gain_db) = params.get("gain_db").and_then(Value::as_f64) {
                dispatch_ws_tx(
                    bridge,
                    &WorkspaceAction::SetTrackSendGainDb {
                        track_id,
                        send_id,
                        gain_db,
                    },
                )?
            } else {
                dispatch_ws_tx(
                    bridge,
                    &WorkspaceAction::ToggleTrackSendEnabled { track_id, send_id },
                )?
            }
        }
        "daw.synth.set_param" => {
            let key_raw = req_str(params, "key")?;
            let key = SynthParamKey::parse(key_raw)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未知合成器参数：{key_raw}")))?;
            bridge.dispatch(UiEngineCommand::SetSynthParam {
                key,
                value: req_f64(params, "value")?,
                actor: Actor::Agent,
            })?
        }
        "daw.fx.set_param" => bridge.dispatch(UiEngineCommand::SetNodeFloatParam {
            track_id: TrackId::new(req_u64(params, "track_id")?),
            node_id: PatchNodeId::new(req_u64(params, "node_id")?),
            param_key: req_str(params, "key")?.to_string(),
            value: req_f64(params, "value")?,
            actor: Actor::Agent,
        })?,
        "daw.fx.set_bypass" => {
            let bypass = params
                .get("bypass")
                .and_then(Value::as_bool)
                .ok_or_else(|| BridgeError::InvalidParam("缺少旁路布尔值 bypass".to_string()))?;
            bridge.dispatch(UiEngineCommand::SetNodeBypass {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                node_id: PatchNodeId::new(req_u64(params, "node_id")?),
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
            dispatch_ws_tx(bridge, &WorkspaceAction::AddTrack { name, color_index })?
        }
        "daw.track.remove" => {
            let track_id = TrackId::new(req_u64(params, "track_id")?);
            dispatch_ws_tx(bridge, &WorkspaceAction::RemoveTrack { track_id })?
        }
        "daw.track.select" => {
            let track_index = req_u64(params, "track_index")? as usize;
            let snap = bridge.dispatch(UiEngineCommand::SelectTrack(track_index))?;
            if let Some(track) = snap.tracks.get(snap.active_track_index) {
                workspace.timeline.selected_track_id = Some(TrackId::new(track.id));
            }
            snap
        }
        "daw.clip.split" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::SplitMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                clip_id: ClipId::new(req_u64(params, "clip_id")?),
                split_tick: req_u64(params, "split_tick")?,
            },
        )?,
        "daw.clip.duplicate" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::DuplicateMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                source_clip_id: ClipId::new(req_u64(params, "clip_id")?),
                target_start_tick: req_u64(params, "target_start_tick")?,
            },
        )?,
        "daw.clip.move" => dispatch_ws_tx(
            bridge,
            &WorkspaceAction::MoveMidiClip {
                track_id: TrackId::new(req_u64(params, "track_id")?),
                clip_id: ClipId::new(req_u64(params, "clip_id")?),
                start_tick: req_u64(params, "start_tick")?,
                duration_ticks: req_u64(params, "duration_ticks")?,
            },
        )?,
        "daw.note.add" => {
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效 pitch".to_string()))?;
            let velocity = params
                .get("velocity")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
                .unwrap_or(100);
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::AddMidiNote {
                    track_id: TrackId::new(req_u64(params, "track_id")?),
                    clip_id: ClipId::new(req_u64(params, "clip_id")?),
                    start_offset: req_u64(params, "start_offset")?,
                    duration: req_u64(params, "duration")?,
                    pitch,
                    velocity,
                },
            )?
        }
        "daw.note.update" => {
            if let Some(grid_idx) = params.get("quantize_index").and_then(Value::as_u64) {
                workspace.piano_roll.quantize_grid = QuantizeGrid::from_index(grid_idx as usize);
            }
            dispatch_ws_tx(
                bridge,
                &WorkspaceAction::BatchUpdateMidiNotes {
                    track_id: TrackId::new(req_u64(params, "track_id")?),
                    clip_id: ClipId::new(req_u64(params, "clip_id")?),
                    updates: vec![NoteUpdateSpec {
                        note_id: NoteId::new(req_u64(params, "note_id")?),
                        start_offset: params.get("start_offset").and_then(Value::as_u64),
                        duration: params.get("duration").and_then(Value::as_u64),
                        pitch: params
                            .get("pitch")
                            .and_then(Value::as_u64)
                            .and_then(|v| u8::try_from(v).ok()),
                        velocity: params
                            .get("velocity")
                            .and_then(Value::as_u64)
                            .and_then(|v| u8::try_from(v).ok()),
                    }],
                },
            )?
        }
        "daw.drawer.tab" => {
            let tab_raw = req_str(params, "tab")?;
            if matches!(
                tab_raw.trim().to_ascii_lowercase().as_str(),
                "sound_match" | "audio_to_patch" | "音色匹配"
            ) {
                workspace.layout.select_sound_match_tab();
            } else {
                let tab = parse_drawer_tab(tab_raw)
                    .ok_or_else(|| BridgeError::InvalidParam(format!("未知抽屉页签：{tab_raw}")))?;
                workspace.layout.select_bottom_tab(tab);
            }
            bridge.snapshot()
        }
        "daw.drawer.toggle" => {
            workspace.layout.toggle_bottom_drawer();
            bridge.snapshot()
        }
        "daw.drawer.height" => {
            let height_px = req_f64(params, "height_px")? as f32;
            workspace.layout.resize_bottom_drawer(height_px);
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
            let mut commands = vec![Command::SetTimebase { timebase: next_tb }];
            if let Some(gain_raw) = params.get("gain_db").and_then(Value::as_f64) {
                let target_track = resolve_track_id(bridge, params)
                    .ok()
                    .or_else(|| current_project.tracks.keys().next().copied());
                if let (Some(track_id), Ok(gain_db)) =
                    (target_track, GainDb::new(gain_raw.clamp(-60.0, 6.0)))
                {
                    commands.push(Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain_db),
                        pan: None,
                    });
                }
            }
            let status = bridge.collab_begin_preview(label, commands)?;
            workspace.pending_collab_changes = status.pending_changes;
            workspace.collab_ab_preview_active = status.preview_active;
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "智能协同 · 变更对比已就绪".to_string(),
                detail: Some(status.diff_summary_text),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.preview_slot" => {
            let slot_raw = req_str(params, "slot")?;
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
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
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
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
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
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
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
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已执行一键回滚".to_string(),
                detail: Some(format!("已恢复至版本 {target_rev}")),
                is_error: false,
            });
            bridge.snapshot()
        }
        "daw.collab.diff_ghost" => {
            let desired = params
                .get("enabled")
                .and_then(Value::as_bool)
                .unwrap_or(workspace.diff_overlay.is_none());
            workspace.diff_overlay = if desired {
                bridge.diff_overlay_snapshot()
            } else {
                None
            };
            bridge.snapshot()
        }
        "daw.live.note_on" => {
            let track_index = params
                .get("track_index")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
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
            let pitch = u8::try_from(req_u64(params, "pitch")?)
                .map_err(|_| BridgeError::InvalidParam("缺少有效的 pitch 值".to_string()))?;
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
                let detailed = bridge.last_detailed_export_report();
                workspace.layout.toast_notice = Some(ToastNotice {
                    message: format!("导出完成：{name}"),
                    detail: Some(format_export_toast_detail(*bytes, detailed.as_ref())),
                    is_error: false,
                });
            }
            snap
        }
        "daw.theme.set" => {
            let raw = req_str(params, "theme")?;
            theme =
                parse_theme_value(raw).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            bridge.snapshot()
        }
        other => crate::control::e4_actions::execute_e4_control_action(
            bridge,
            workspace,
            default_export_dir,
            other,
            params,
        )?,
    };

    Ok(ControlActionResult { snapshot, theme })
}
