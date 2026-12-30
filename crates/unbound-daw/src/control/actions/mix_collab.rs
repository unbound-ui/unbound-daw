use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use unbound_app::ControlCommandSpec;
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::bus::Command;
use unbound_daw_core::model::GainDb;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, Timebase};

use crate::bridge::{
    BridgeError, DEFAULT_AUTOMIX_ITERATIONS, DEFAULT_SOUND_MATCH_ITERATIONS, EngineSnapshot,
    UiEngineBridge, UiEngineCommand,
};
use crate::config::DEFAULT_EXPORT_FILE_NAME;
use crate::control::actions::{
    destructive_cmd, empty_schema, mutating_cmd, readonly_cmd, req_str, resolve_target_track,
    resolve_track_id,
};
use crate::views::WorkspaceViewState;
use crate::views::layout::ToastNotice;

pub(crate) fn sound_match_and_automix_control_commands() -> Vec<ControlCommandSpec> {
    vec![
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
        readonly_cmd(
            "daw.audio_to_patch.preview",
            "切换音色匹配 A/B 或参考音试听模式",
            json!({ "type": "object", "required": ["mode"], "properties": { "mode": { "type": "string" }, "candidate_index": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.audio_to_patch.apply",
            "一键应用音色匹配候选参数到当前音轨",
            json!({ "type": "object", "properties": { "candidate_index": { "type": "integer" } } }),
        ),
        destructive_cmd(
            "daw.audio_to_patch.rollback",
            "一键回滚音色匹配变更至原始音色",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.automix.start",
            "启动多轨智能混音闭环会话",
            json!({ "type": "object", "properties": { "target_lufs": { "type": "number" }, "max_iterations": { "type": "integer" }, "run_immediately": { "type": "boolean" } } }),
        ),
        mutating_cmd(
            "daw.automix.step",
            "推进智能混音寻优迭代步数",
            json!({ "type": "object", "properties": { "max_steps": { "type": "integer" } } }),
        ),
        readonly_cmd(
            "daw.automix.preview",
            "切换智能混音 A/B 试听槽位",
            json!({ "type": "object", "required": ["slot"], "properties": { "slot": { "type": "string" }, "candidate_index": { "type": "integer" } } }),
        ),
        mutating_cmd(
            "daw.automix.apply",
            "一键应用智能混音候选方案",
            json!({ "type": "object", "properties": { "candidate_index": { "type": "integer" } } }),
        ),
        destructive_cmd(
            "daw.automix.rollback",
            "一键回滚智能混音变更",
            empty_schema(),
        ),
        mutating_cmd(
            "daw.collab.proposal_open",
            "打开协作方案审阅工作台（可载入演示多方案快照用于对比审阅）",
            json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "load_demo_proposals": { "type": "boolean" }
                }
            }),
        ),
        mutating_cmd(
            "daw.collab.proposal_close",
            "关闭协作方案审阅工作台",
            json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        ),
        mutating_cmd(
            "daw.collab.proposal_select",
            "在协作方案审阅工作台中选中指定候选方案",
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["proposal_id"],
                "properties": {
                    "proposal_id": { "type": "string" }
                }
            }),
        ),
        mutating_cmd(
            "daw.collab.proposal_audition_slot",
            "切换协作方案审阅工作台的 A/B/C 试听槽位",
            json!({
                "type": "object",
                "additionalProperties": false,
                "required": ["slot"],
                "properties": {
                    "slot": { "type": "string", "enum": ["baseline", "a", "b", "c", "original_a", "proposal_a", "proposal_b", "proposal_c"] }
                }
            }),
        ),
        mutating_cmd(
            "daw.collab.proposal_accept_selected",
            "按当前勾选的轨道或参数条目局部采纳协作候选方案",
            json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        ),
        mutating_cmd(
            "daw.collab.proposal_accept_all",
            "一键采纳当前激活协作候选方案的全部变更",
            json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        ),
    ]
}

fn parse_slot(raw: &str) -> Result<PreviewSlot, BridgeError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "baseline_a" | "a" => Ok(PreviewSlot::BaselineA),
        "candidate_b" | "b" => Ok(PreviewSlot::CandidateB),
        other => Err(BridgeError::InvalidParam(format!(
            "未知 A/B 试听槽位：{other}"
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

pub(crate) fn try_execute(
    bridge: &mut dyn UiEngineBridge,
    workspace: &mut WorkspaceViewState,
    default_export_dir: &Path,
    name: &str,
    params: &Value,
) -> Result<Option<EngineSnapshot>, BridgeError> {
    let snapshot = match name {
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
            let slot = parse_slot(req_str(params, "slot")?)?;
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
            bridge.snapshot()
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
            bridge.snapshot()
        }
        "daw.audio_to_patch.step" | "daw.sound_match.step" => {
            let max_steps = params
                .get("max_steps")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(4);
            workspace.audio_to_patch = bridge.audio_to_patch_step(max_steps)?;
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            bridge.snapshot()
        }
        "daw.audio_to_patch.preview" | "daw.sound_match.preview" => {
            let mode = parse_preview_mode(req_str(params, "mode")?)?;
            let candidate_index = params
                .get("candidate_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let snap = bridge.audio_to_patch_preview(mode, candidate_index)?;
            workspace.audio_to_patch = Some(snap);
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            bridge.snapshot()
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
            snap
        }
        "daw.audio_to_patch.rollback" | "daw.sound_match.rollback" => {
            let snap = bridge.audio_to_patch_rollback()?;
            workspace.audio_to_patch = bridge.audio_to_patch_snapshot();
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            snap
        }
        "daw.automix.start" => {
            let target_lufs = params.get("target_lufs").and_then(Value::as_f64);
            let max_iterations = params
                .get("max_iterations")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(DEFAULT_AUTOMIX_ITERATIONS);
            let run_immediately = params
                .get("run_immediately")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let snap = bridge.automix_start(target_lufs, max_iterations, run_immediately)?;
            workspace.layout.select_automix_tab();
            workspace.automix = Some(snap);
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            bridge.snapshot()
        }
        "daw.automix.step" => {
            let max_steps = params
                .get("max_steps")
                .and_then(Value::as_u64)
                .map(|v| v as usize)
                .unwrap_or(4);
            workspace.automix = bridge.automix_step(max_steps)?;
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            bridge.snapshot()
        }
        "daw.automix.preview" => {
            let slot = parse_slot(req_str(params, "slot")?)?;
            let candidate_index = params
                .get("candidate_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let snap = bridge.automix_preview(slot, candidate_index)?;
            workspace.automix = Some(snap);
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            bridge.snapshot()
        }
        "daw.automix.apply" => {
            let candidate_index = params
                .get("candidate_index")
                .and_then(Value::as_u64)
                .map(|v| v as usize);
            let snap = bridge.automix_apply(candidate_index)?;
            workspace.automix = bridge.automix_snapshot();
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            workspace.layout.toast_notice = Some(ToastNotice {
                message: "已应用智能混音方案".to_string(),
                detail: None,
                is_error: false,
            });
            snap
        }
        "daw.automix.rollback" => {
            let snap = bridge.automix_rollback()?;
            workspace.automix = bridge.automix_snapshot();
            workspace.diff_overlay = bridge.diff_overlay_snapshot();
            snap
        }
        "daw.collab.proposal_open" => {
            let load_demo = params
                .get("load_demo_proposals")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if load_demo && !workspace.collab_proposal_review.has_proposals() {
                let demo_snap =
                    crate::views::collab_proposal_review::sample_three_proposals_snapshot();
                let _ = workspace.collab_proposal_review.apply_action(
                    crate::views::collab_proposal_review::ProposalReviewAction::LoadSnapshot(
                        demo_snap,
                    ),
                );
            }
            workspace.collab_proposal_review.playhead_tick = bridge.snapshot().playhead_tick;
            workspace.layout.open_collab_proposal_review();
            bridge.snapshot()
        }
        "daw.collab.proposal_close" => {
            workspace.layout.collab_proposal_review_open = false;
            bridge.snapshot()
        }
        "daw.collab.proposal_select" => {
            let pid = req_str(params, "proposal_id")?;
            let slot = workspace
                .collab_proposal_review
                .proposals
                .iter()
                .find(|p| p.proposal_id == pid)
                .map(|p| p.slot)
                .ok_or_else(|| BridgeError::InvalidParam(format!("未找到协作方案：{pid}")))?;
            workspace
                .collab_proposal_review
                .apply_action(
                    crate::views::collab_proposal_review::ProposalReviewAction::SwitchAuditionSlot(
                        slot,
                    ),
                )
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            bridge.snapshot()
        }
        "daw.collab.proposal_audition_slot" => {
            let raw = req_str(params, "slot")?;
            let slot = match raw.trim().to_ascii_lowercase().as_str() {
                "baseline" | "original_a" => {
                    crate::views::collab_proposal_review::AuditionSlot::Baseline
                }
                "a" | "proposal_a" => crate::views::collab_proposal_review::AuditionSlot::ProposalA,
                "b" | "proposal_b" => crate::views::collab_proposal_review::AuditionSlot::ProposalB,
                "c" | "proposal_c" => crate::views::collab_proposal_review::AuditionSlot::ProposalC,
                other => {
                    return Err(BridgeError::InvalidParam(format!(
                        "未知方案试听槽位：{other}"
                    )));
                }
            };
            workspace
                .collab_proposal_review
                .apply_action(
                    crate::views::collab_proposal_review::ProposalReviewAction::SwitchAuditionSlot(
                        slot,
                    ),
                )
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            bridge.snapshot()
        }
        "daw.collab.proposal_accept_selected" => {
            workspace
                .collab_proposal_review
                .apply_action(
                    crate::views::collab_proposal_review::ProposalReviewAction::AcceptSelectedChanges,
                )
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            let _ = workspace.collab_proposal_review.drain_events();
            bridge.snapshot()
        }
        "daw.collab.proposal_accept_all" => {
            workspace
                .collab_proposal_review
                .apply_action(
                    crate::views::collab_proposal_review::ProposalReviewAction::AcceptAllChanges,
                )
                .map_err(|err| BridgeError::InvalidParam(format!("{err:?}")))?;
            let _ = workspace.collab_proposal_review.drain_events();
            bridge.snapshot()
        }
        _ => return Ok(None),
    };
    Ok(Some(snapshot))
}
