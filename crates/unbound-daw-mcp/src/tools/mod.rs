pub mod arrangement;
pub mod automix;
pub mod freeze;
pub mod mcp_v2;
pub mod optimize;
pub mod preview;
pub mod query;
pub mod telemetry;
pub mod tempo;
pub mod transaction;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unbound_app::{InvocationActor, InvocationContext};

use crate::error::McpError;
use crate::service::McpSessionHost;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    #[default]
    Commit,
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmptyArgs {}

pub fn parse_args<T: DeserializeOwned>(arguments: Value) -> Result<T, McpError> {
    let normalized = match arguments {
        Value::Null => Value::Object(serde_json::Map::new()),
        other => other,
    };
    serde_json::from_value(normalized).map_err(|err| McpError::invalid_params(err.to_string()))
}

fn to_mcp_tool_name(name: &str) -> String {
    if name.contains('.') {
        name.replace('.', "_")
    } else {
        name.to_string()
    }
}

pub fn dispatch_tool(
    host: &mut McpSessionHost,
    name: &str,
    arguments: Value,
) -> Result<Value, McpError> {
    host.drain_pending_async_proposals();
    let normalized = to_mcp_tool_name(name);
    match normalized.as_str() {
        "job_status" => {
            let ctx = InvocationContext::new(InvocationActor::Agent, "mcp-job-status");
            host.job_manager()
                .invoke_builtin("job.status", &ctx, arguments)
                .map_err(|err| McpError::invalid_params(err.to_string()))
        }
        "job_cancel" => {
            let ctx = InvocationContext::new(InvocationActor::Agent, "mcp-job-cancel");
            host.job_manager()
                .invoke_builtin("job.cancel", &ctx, arguments)
                .map_err(|err| McpError::invalid_params(err.to_string()))
        }
        "job_list" => {
            let ctx = InvocationContext::new(InvocationActor::Agent, "mcp-job-list");
            host.job_manager()
                .invoke_builtin("job.list", &ctx, arguments)
                .map_err(|err| McpError::invalid_params(err.to_string()))
        }
        "daw_get_project_snapshot" => query::get_project_snapshot(host, arguments),
        "daw_list_tracks" => query::list_tracks(host, arguments),
        "daw_get_track_detail" => query::get_track_detail(host, arguments),
        "daw_list_dsp_nodes" => query::list_dsp_nodes(host, arguments),
        "daw_get_history" => query::get_history(host, arguments),
        "daw_apply_transaction" => transaction::apply_transaction(host, arguments),
        "daw_upsert_track" => transaction::upsert_track(host, arguments),
        "daw_remove_track" => transaction::remove_track(host, arguments),
        "daw_set_track_mix" => transaction::set_track_mix(host, arguments),
        "daw_upsert_midi_clip" => transaction::upsert_midi_clip(host, arguments),
        "daw_remove_midi_clip" => transaction::remove_midi_clip(host, arguments),
        "daw_edit_midi_notes" => transaction::edit_midi_notes(host, arguments),
        "daw_set_patch_param" => transaction::set_patch_param(host, arguments),
        "daw_set_patch_bypass" => transaction::set_patch_bypass(host, arguments),
        "daw_replace_track_patch" => transaction::replace_track_patch(host, arguments),
        "daw_preview_begin" => preview::preview_begin(host, arguments),
        "daw_preview_apply" => preview::preview_apply(host, arguments),
        "daw_preview_switch_slot" => preview::preview_switch_slot(host, arguments),
        "daw_preview_diff" => preview::preview_diff(host, arguments),
        "daw_export_diff_overlay" => preview::export_diff_overlay(host, arguments),
        "daw_preview_commit" => preview::preview_commit(host, arguments),
        "daw_preview_discard" => preview::preview_discard(host, arguments),
        "daw_history_undo" => preview::history_undo(host, arguments),
        "daw_history_redo" => preview::history_redo(host, arguments),
        "daw_history_rollback_to_revision" => {
            preview::history_rollback_to_revision(host, arguments)
        }
        "daw_render_telemetry" => telemetry::render_telemetry(host, arguments),
        "daw_compare_preview_acoustics" => telemetry::compare_preview_acoustics(host, arguments),
        "daw_auto_patch_optimize" => optimize::auto_patch_optimize(host, arguments),
        "daw_audio_to_patch_start" => optimize::audio_to_patch_start(host, arguments),
        "daw_audio_to_patch_step" => optimize::audio_to_patch_step(host, arguments),
        "daw_audio_to_patch_status" => optimize::audio_to_patch_status(host, arguments),
        "daw_audio_to_patch_preview" => optimize::audio_to_patch_preview(host, arguments),
        "daw_audio_to_patch_apply" => optimize::audio_to_patch_apply(host, arguments),
        "daw_audio_to_patch_rollback" => optimize::audio_to_patch_rollback(host, arguments),
        "daw_automix_start" => automix::automix_start(host, arguments),
        "daw_automix_step" => automix::automix_step(host, arguments),
        "daw_automix_status" => automix::automix_status(host, arguments),
        "daw_automix_preview" => automix::automix_preview(host, arguments),
        "daw_automix_apply" => automix::automix_apply(host, arguments),
        "daw_automix_rollback" => automix::automix_rollback(host, arguments),
        "daw_tempo_map_get" => tempo::tempo_map_get(host, arguments),
        "daw_tempo_map_set_points" => tempo::tempo_map_set_points(host, arguments),
        "daw_time_signature_set_points" => tempo::time_signature_set_points(host, arguments),
        "daw_clip_set_stretch_mode" => tempo::clip_set_stretch_mode(host, arguments),
        "daw_reference_analyze_profile" => {
            arrangement::reference::reference_analyze_profile(host, arguments)
        }
        "daw_arrangement_propose_plan" => {
            arrangement::planner::arrangement_propose_plan(host, arguments)
        }
        "daw_mastering_propose_chain" => {
            arrangement::mastering::mastering_propose_chain(host, arguments)
        }
        "daw_arrangement_preview_ab" => {
            arrangement::preview_ab::arrangement_preview_ab(host, arguments)
        }
        "daw_mastering_preview_ab" => {
            arrangement::preview_ab::mastering_preview_ab(host, arguments)
        }
        "daw_proposal_commit" => arrangement::preview_ab::proposal_commit(host, arguments),
        "daw_proposal_rollback" => arrangement::preview_ab::proposal_rollback(host, arguments),
        "daw_freeze_track" => freeze::freeze_track(host, arguments),
        "daw_unfreeze_track" => freeze::unfreeze_track(host, arguments),
        "daw_bounce_in_place" => freeze::bounce_in_place(host, arguments),
        "daw_analyze_track_stems" => freeze::analyze_track_stems(host, arguments),
        "daw_midi_expr_read" => crate::midi_expr::midi_expr_read(host, arguments),
        "daw_midi_expr_write_cc" => crate::midi_expr::midi_expr_write_cc(host, arguments),
        "daw_midi_expr_write_pitch_bend" => {
            crate::midi_expr::midi_expr_write_pitch_bend(host, arguments)
        }
        "daw_midi_expr_humanize" => crate::midi_expr::midi_expr_humanize(host, arguments),
        "daw_midi_expr_verify_acoustics" => {
            crate::midi_expr::midi_expr_verify_acoustics(host, arguments)
        }
        "daw_theory_generate_sections" => {
            crate::music_theory::theory_generate_sections(host, arguments)
        }
        "daw_theory_generate_harmony" => {
            crate::music_theory::theory_generate_harmony(host, arguments)
        }
        "daw_theory_generate_counterpoint" => {
            crate::music_theory::theory_generate_counterpoint(host, arguments)
        }
        "daw_theory_generate_drum_groove" => {
            crate::music_theory::theory_generate_drum_groove(host, arguments)
        }
        "daw_sampler_mastering_read" => {
            crate::sampler_mastering::sampler_mastering_read(host, arguments)
        }
        "daw_sampler_matrix_configure" => {
            crate::sampler_mastering::sampler_matrix_configure(host, arguments)
        }
        "daw_mastering_apply_preset" => {
            crate::sampler_mastering::mastering_apply_preset(host, arguments)
        }
        "daw_mastering_configure_macros" => {
            crate::sampler_mastering::mastering_configure_macros(host, arguments)
        }
        "daw_sampler_mastering_verify_acoustics" => {
            crate::sampler_mastering::sampler_mastering_verify_acoustics(host, arguments)
        }
        "daw_sampler_mastering_rollback" => {
            crate::sampler_mastering::sampler_mastering_rollback(host, arguments)
        }
        "daw_perf_profile_project" => crate::perf_export::perf_profile_project(host, arguments),
        "daw_perf_stress_gate" => crate::perf_export::perf_stress_gate(host, arguments),
        "daw_export_stems_delivery" => crate::perf_export::export_stems_delivery(host, arguments),
        "daw_export_mixdown" => crate::perf_export::export_mixdown(host, arguments),
        "daw_recovery_audit" => crate::perf_export::recovery_audit(host, arguments),
        "daw_patch_v2_list_engines" => {
            crate::patch_synth_v2::patch_v2_list_engines(host, arguments)
        }
        "daw_patch_v2_match_audio" => crate::patch_synth_v2::patch_v2_match_audio(host, arguments),
        "daw_patch_v2_verify_playability" => {
            crate::patch_synth_v2::patch_v2_verify_playability(host, arguments)
        }
        "daw_timbre_describe_semantic" => {
            crate::semantic_timbre::timbre_describe_semantic(host, arguments)
        }
        "daw_timbre_list_style_macros" => {
            crate::semantic_timbre::timbre_list_style_macros(host, arguments)
        }
        "daw_timbre_apply_style_macro" => {
            crate::semantic_timbre::timbre_apply_style_macro(host, arguments)
        }
        "daw_ref_extract_acoustic_profile" => {
            crate::ref_master_mix::ref_extract_acoustic_profile(host, arguments)
        }
        "daw_ref_match_master_mix" => crate::ref_master_mix::ref_match_master_mix(host, arguments),
        "daw_ref_compare_acoustic_report" => {
            crate::ref_master_mix::ref_compare_acoustic_report(host, arguments)
        }
        "daw_query_project_outline" => mcp_v2::query_project_outline_tool(host, arguments),
        "daw_query_track_slice" => mcp_v2::query_track_slice_tool(host, arguments),
        "daw_query_clip_window" => mcp_v2::query_clip_window_tool(host, arguments),
        "daw_query_revision_delta" => mcp_v2::query_revision_delta_tool(host, arguments),
        "daw_journal_list" => mcp_v2::journal_list_tool(host, arguments),
        "daw_journal_replay_verify" => mcp_v2::journal_replay_verify_tool(host, arguments),
        "daw_journal_checkpoint_create" => mcp_v2::journal_checkpoint_create_tool(host, arguments),
        "daw_journal_rollback" => mcp_v2::journal_rollback_tool(host, arguments),
        "daw_batch_plan_preview" => mcp_v2::batch_plan_preview_tool(host, arguments),
        "daw_batch_plan_approve" => mcp_v2::batch_plan_approve_tool(host, arguments),
        _ => Err(McpError::MethodNotFound(format!("unknown tool '{name}'"))),
    }
}
