use std::sync::{Arc, Mutex};

use serde_json::Value;
use unbound_app::control_plane::JobCapabilityProvider;
use unbound_app::{
    CapabilityProvider, CapabilityRegistry, CapabilitySpec, CommandRisk,
    ExecutionMode as CapabilityExecutionMode,
};
use unbound_mcp::{
    JsonRpcError, McpCapabilityTier, McpDispatcher, McpPolicy, McpPolicyStore, McpToolRegistry,
    McpToolSpec, ServerInfo, ToolAnnotations, ToolCallResult, ToolProvider,
};

use crate::protocol::schema::all_tool_descriptors;
use crate::service::McpSessionHost;
use crate::{MCP_PROTOCOL_VERSION, SERVER_NAME, SERVER_VERSION};

pub fn canonical_capability_name(name: &str) -> String {
    if let Some(rest) = name.strip_prefix("daw_") {
        format!("daw.{rest}")
    } else if let Some(rest) = name.strip_prefix("job_") {
        format!("job.{rest}")
    } else {
        name.to_string()
    }
}

pub fn command_risk_to_mcp_tier(risk: CommandRisk) -> McpCapabilityTier {
    match risk {
        CommandRisk::ReadOnly => McpCapabilityTier::ReadOnly,
        CommandRisk::Mutating => McpCapabilityTier::Write,
        CommandRisk::Destructive => McpCapabilityTier::Admin,
    }
}

pub fn capability_risk_for(canonical_name: &str) -> CommandRisk {
    match canonical_name {
        "daw.get_project_snapshot"
        | "daw.list_tracks"
        | "daw.get_track_detail"
        | "daw.list_dsp_nodes"
        | "daw.get_history"
        | "daw.preview_switch_slot"
        | "daw.preview_diff"
        | "daw.export_diff_overlay"
        | "daw.render_telemetry"
        | "daw.compare_preview_acoustics"
        | "daw.audio_to_patch_status"
        | "daw.audio_to_patch_preview"
        | "daw.automix_status"
        | "daw.automix_preview"
        | "daw.tempo_map_get"
        | "daw.reference_analyze_profile"
        | "daw.arrangement_propose_plan"
        | "daw.mastering_propose_chain"
        | "daw.analyze_track_stems"
        | "daw.midi_expr_read"
        | "daw.midi_expr_verify_acoustics"
        | "daw.sampler_mastering_read"
        | "daw.sampler_mastering_verify_acoustics"
        | "daw.perf_profile_project"
        | "daw.perf_stress_gate"
        | "daw.recovery_audit"
        | "daw.patch_v2_list_engines"
        | "daw.patch_v2_verify_playability"
        | "daw.timbre_describe_semantic"
        | "daw.timbre_list_style_macros"
        | "daw.ref_extract_acoustic_profile"
        | "daw.ref_compare_acoustic_report"
        | "daw.query_project_outline"
        | "daw.query_track_slice"
        | "daw.query_clip_window"
        | "daw.query_revision_delta"
        | "daw.journal_list"
        | "daw.journal_replay_verify"
        | "daw.batch_plan_preview"
        | "job.status"
        | "job.list" => CommandRisk::ReadOnly,
        "daw.remove_track"
        | "daw.remove_midi_clip"
        | "daw.replace_track_patch"
        | "daw.preview_discard"
        | "daw.history_rollback_to_revision"
        | "daw.audio_to_patch_rollback"
        | "daw.automix_rollback"
        | "daw.proposal_rollback"
        | "daw.sampler_mastering_rollback"
        | "daw.journal_rollback" => CommandRisk::Destructive,
        _ => CommandRisk::Mutating,
    }
}

pub fn capability_execution_mode_for(canonical_name: &str) -> CapabilityExecutionMode {
    match canonical_name {
        "daw.export_stems_delivery"
        | "daw.export_mixdown"
        | "daw.patch_v2_match_audio"
        | "daw.ref_match_master_mix" => CapabilityExecutionMode::AsyncJob,
        _ => CapabilityExecutionMode::Sync,
    }
}

pub fn capability_spec_to_mcp_tool(spec: &CapabilitySpec) -> McpToolSpec {
    let tier = command_risk_to_mcp_tier(spec.risk);
    let annotations = ToolAnnotations {
        read_only_hint: Some(matches!(spec.risk, CommandRisk::ReadOnly)),
        destructive_hint: Some(matches!(spec.risk, CommandRisk::Destructive)),
        idempotent_hint: Some(matches!(spec.risk, CommandRisk::ReadOnly)),
        open_world_hint: Some(false),
    };
    let mut tool = McpToolSpec::new(
        spec.mcp_tool_name(),
        spec.description.clone(),
        spec.input_schema.clone(),
        tier,
    )
    .with_annotations(annotations);
    if let Some(ns) = spec.name.split('.').next() {
        tool = tool.with_namespace(ns);
    }
    if let Some(group) = &spec.group {
        tool = tool.with_group(group.clone());
    }
    tool
}

pub struct DawMcpCapabilityProvider;

impl CapabilityProvider for DawMcpCapabilityProvider {
    fn provider_id(&self) -> &str {
        "unbound-daw-mcp"
    }

    fn specs(&self) -> Vec<CapabilitySpec> {
        let mut specs = Vec::new();
        for desc in all_tool_descriptors() {
            let canonical = canonical_capability_name(&desc.name);
            let risk = capability_risk_for(&canonical);
            let mode = capability_execution_mode_for(&canonical);
            if let Ok(spec) =
                CapabilitySpec::new(canonical, desc.description, risk, desc.input_schema)
            {
                specs.push(spec.with_group("daw").with_execution_mode(mode));
            }
        }
        specs
    }
}

pub fn build_daw_mcp_capability_registry() -> CapabilityRegistry {
    let mut registry = CapabilityRegistry::new();
    let _ = registry.register_provider(&DawMcpCapabilityProvider);
    let _ = registry.register_provider(&JobCapabilityProvider);
    registry
}

pub struct DawMcpToolProvider {
    host: Arc<Mutex<McpSessionHost>>,
    registry: CapabilityRegistry,
}

impl DawMcpToolProvider {
    pub fn new(host: Arc<Mutex<McpSessionHost>>) -> Self {
        Self {
            host,
            registry: build_daw_mcp_capability_registry(),
        }
    }

    pub fn host(&self) -> &Arc<Mutex<McpSessionHost>> {
        &self.host
    }

    pub fn registry(&self) -> &CapabilityRegistry {
        &self.registry
    }
}

impl ToolProvider for DawMcpToolProvider {
    fn provider_id(&self) -> &str {
        "unbound-daw-mcp"
    }

    fn namespace(&self) -> Option<&str> {
        Some("daw")
    }

    fn group(&self) -> Option<&str> {
        Some("daw")
    }

    fn list_tools(&self) -> Vec<McpToolSpec> {
        self.registry
            .list()
            .into_iter()
            .map(capability_spec_to_mcp_tool)
            .collect()
    }

    fn resolve_tool_alias(&self, name: &str) -> Option<String> {
        let canonical = canonical_capability_name(name);
        self.registry
            .resolve_name(&canonical)
            .and_then(|resolved| self.registry.get(resolved))
            .map(CapabilitySpec::mcp_tool_name)
    }

    fn call_tool(&self, name: &str, arguments: Value) -> Result<ToolCallResult, JsonRpcError> {
        let mut guard = self
            .host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match guard.call_tool_unchecked(name, arguments) {
            Ok(payload) => Ok(ToolCallResult::json(&payload)),
            Err(err) => {
                let rpc = err.to_rpc_error();
                Err(JsonRpcError::new(rpc.code as i32, rpc.message))
            }
        }
    }
}

pub fn build_daw_mcp_dispatcher(
    host: Arc<Mutex<McpSessionHost>>,
    policy: McpPolicy,
) -> McpDispatcher {
    let tool_registry = Arc::new(McpToolRegistry::new());
    let _ = tool_registry.register_provider(Arc::new(DawMcpToolProvider::new(host)));
    McpDispatcher::new(
        ServerInfo::new(SERVER_NAME, SERVER_VERSION),
        tool_registry,
        McpPolicyStore::new(policy),
    )
    .with_protocol_version(MCP_PROTOCOL_VERSION)
}

pub fn build_default_daw_mcp_dispatcher(host: Arc<Mutex<McpSessionHost>>) -> McpDispatcher {
    build_daw_mcp_dispatcher(host, McpPolicy::default())
}
