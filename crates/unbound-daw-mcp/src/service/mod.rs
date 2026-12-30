mod arrangement;
mod audio_to_patch;
mod automix;
pub(crate) mod freeze_adapter;
pub(crate) mod freeze_service;
mod optimize;
mod preview;
mod telemetry;

pub use arrangement::StoredProposal;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use unbound_app::CapabilityRegistry;
use unbound_app::control_plane::JobManager;
use unbound_daw_core::arrangement::ProposalId;
use unbound_daw_core::audio_to_patch::AudioToPatchSessionSnapshot;
use unbound_daw_core::bus::{
    Actor, BusError, Command, ConflictEntityRef, HistoryConfig, RevisionConflict, Transaction,
    TransactionBus, collect_affected_entities,
};
use unbound_daw_core::diff::{
    DiffOverlaySnapshot, build_diff_overlay_snapshot, compute_detailed_project_diff,
};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSession;
use unbound_daw_dsp::DspNodeRegistry;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_mcp::McpPolicy;

use crate::automix::AutoMixSession;
use crate::capability::{
    build_daw_mcp_capability_registry, canonical_capability_name, capability_spec_to_mcp_tool,
    command_risk_to_mcp_tier,
};
use crate::error::McpError;
use crate::optimizer::AudioToPatchSession;
use crate::protocol::schema::all_resource_descriptors;
use crate::protocol::{
    InitializeParams, InitializeResult, JsonRpcId, JsonRpcRequest, JsonRpcResponse,
    ResourceReadParams, ResourceReadResult, ToolCallParams, ToolCallResult, ToolDescriptor,
    decode_request_line,
};
use crate::resources::read_resource;
use crate::telemetry_gate::{DEFAULT_MAX_RENDER_DURATION_SECS, TelemetryRenderOutcome};
use crate::tools::{ExecutionMode, dispatch_tool, parse_args};

#[derive(Debug, Clone)]
pub struct McpSessionHost {
    pub(super) bus: TransactionBus,
    pub(super) registry: DspNodeRegistry,
    pub(super) active_preview: Option<PreviewSession>,
    pub(super) preview_commands: Vec<Command>,
    pub(super) active_audio_to_patch: Option<AudioToPatchSession>,
    pub(super) next_audio_to_patch_session_id: u64,
    pub(super) audio_to_patch_owns_preview: bool,
    pub(super) active_automix: Option<AutoMixSession>,
    pub(super) next_automix_session_id: u64,
    pub(super) automix_owns_preview: bool,
    pub(super) arrangement_store: arrangement::ArrangementStore,
    pub(super) pending_async_proposals: Arc<Mutex<Vec<StoredProposal>>>,
    pub(super) audio_assets: AudioAssetStore,
    pub(crate) sampler_mastering_store: crate::sampler_mastering::SamplerMasteringStore,
    pub(super) proposal_owns_preview: Option<ProposalId>,
    pub(super) revision_snapshots: BTreeMap<ProjectRevision, Arc<Project>>,
    pub(super) last_telemetry: Option<TelemetryRenderOutcome>,
    job_manager: Arc<JobManager>,
    capability_registry: Arc<CapabilityRegistry>,
    policy: McpPolicy,
    initialized: bool,
    max_render_duration_secs: f64,
}

impl McpSessionHost {
    pub fn new(bus: TransactionBus, registry: DspNodeRegistry) -> Self {
        let initial_snapshot = bus.snapshot();
        let sampler_mastering_store =
            crate::sampler_mastering::SamplerMasteringStore::from_project(&initial_snapshot);
        let mut revision_snapshots = BTreeMap::new();
        revision_snapshots.insert(bus.revision(), initial_snapshot);
        Self {
            bus,
            registry,
            active_preview: None,
            preview_commands: Vec::new(),
            active_audio_to_patch: None,
            next_audio_to_patch_session_id: 1,
            audio_to_patch_owns_preview: false,
            active_automix: None,
            next_automix_session_id: 1,
            automix_owns_preview: false,
            arrangement_store: arrangement::ArrangementStore::new(),
            pending_async_proposals: Arc::new(Mutex::new(Vec::new())),
            audio_assets: AudioAssetStore::new(),
            sampler_mastering_store,
            proposal_owns_preview: None,
            revision_snapshots,
            last_telemetry: None,
            job_manager: Arc::new(JobManager::with_defaults()),
            capability_registry: Arc::new(build_daw_mcp_capability_registry()),
            policy: McpPolicy::allow_all_builtin(),
            initialized: false,
            max_render_duration_secs: DEFAULT_MAX_RENDER_DURATION_SECS,
        }
    }

    pub fn from_project(project: Project, history_config: HistoryConfig) -> Result<Self, McpError> {
        let registry = DspNodeRegistry::new();
        let bus = TransactionBus::new(project, history_config, &registry)?;
        Ok(Self::new(bus, registry))
    }

    pub(super) fn record_current_snapshot(&mut self) {
        self.revision_snapshots
            .insert(self.bus.revision(), self.bus.snapshot());
    }

    fn snapshot_for_revision(&self, rev: ProjectRevision) -> Result<Arc<Project>, McpError> {
        if rev == self.bus.revision() {
            return Ok(self.bus.snapshot());
        }
        self.revision_snapshots
            .get(&rev)
            .cloned()
            .ok_or(McpError::Bus(BusError::RevisionNotFound(rev)))
    }

    pub fn bus(&self) -> &TransactionBus {
        &self.bus
    }

    pub fn bus_mut(&mut self) -> &mut TransactionBus {
        &mut self.bus
    }

    pub fn registry(&self) -> &DspNodeRegistry {
        &self.registry
    }

    pub fn job_manager(&self) -> &Arc<JobManager> {
        &self.job_manager
    }

    pub fn capability_registry(&self) -> &CapabilityRegistry {
        &self.capability_registry
    }

    pub fn policy(&self) -> &McpPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: McpPolicy) {
        self.policy = policy;
    }

    pub fn with_policy(mut self, policy: McpPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn active_preview(&self) -> Option<&PreviewSession> {
        self.active_preview.as_ref()
    }

    pub fn active_audio_to_patch(&self) -> Option<&AudioToPatchSession> {
        self.active_audio_to_patch.as_ref()
    }

    pub fn active_audio_to_patch_snapshot(&self) -> Option<AudioToPatchSessionSnapshot> {
        self.active_audio_to_patch
            .as_ref()
            .map(AudioToPatchSession::snapshot)
    }

    pub fn preview_diff_overlay(&self) -> Option<DiffOverlaySnapshot> {
        self.active_preview.as_ref().map(|session| {
            build_diff_overlay_snapshot(
                &session.baseline_snapshot(),
                &session.candidate_snapshot(),
                Some(session.id()),
                Some(session.active_slot()),
            )
        })
    }

    pub fn export_diff_overlay_revisions(
        &self,
        from_revision: ProjectRevision,
        to_revision: ProjectRevision,
    ) -> Result<DiffOverlaySnapshot, McpError> {
        let before = self.snapshot_for_revision(from_revision)?;
        let after = self.snapshot_for_revision(to_revision)?;
        Ok(build_diff_overlay_snapshot(&before, &after, None, None))
    }

    pub fn active_audio_snapshot(&self) -> Arc<Project> {
        match &self.active_preview {
            Some(session) => session.active_snapshot(),
            None => self.bus.snapshot(),
        }
    }

    pub fn last_telemetry(&self) -> Option<&TelemetryRenderOutcome> {
        self.last_telemetry.as_ref()
    }

    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub const fn max_render_duration_secs(&self) -> f64 {
        self.max_render_duration_secs
    }

    pub fn set_max_render_duration_secs(&mut self, seconds: f64) -> Result<(), McpError> {
        if !seconds.is_finite() || seconds <= 0.0 {
            return Err(McpError::TelemetryInvalid(
                "max_render_duration_secs must be finite and greater than zero".to_string(),
            ));
        }
        self.max_render_duration_secs = seconds;
        Ok(())
    }

    pub fn working_snapshot(&self, mode: ExecutionMode) -> Arc<Project> {
        match mode {
            ExecutionMode::Commit => self.bus.snapshot(),
            ExecutionMode::Preview => match &self.active_preview {
                Some(session) => session.candidate_snapshot(),
                None => self.bus.snapshot(),
            },
        }
    }

    pub fn handle_json_rpc_line(&mut self, line: &str) -> Option<JsonRpcResponse> {
        match decode_request_line(line) {
            Ok(request) => self.handle_json_rpc_request(request),
            Err(err) => Some(JsonRpcResponse::err(JsonRpcId::Null, err.to_rpc_error())),
        }
    }

    pub fn handle_json_rpc_request(&mut self, request: JsonRpcRequest) -> Option<JsonRpcResponse> {
        let is_notification = request.is_notification();
        if let Err(err) = request.validate() {
            return if is_notification {
                None
            } else {
                Some(JsonRpcResponse::err(
                    request.id.unwrap_or(JsonRpcId::Null),
                    err.to_rpc_error(),
                ))
            };
        }

        if request.method == "notifications/initialized" {
            self.initialized = true;
            return if is_notification {
                None
            } else {
                Some(JsonRpcResponse::ok(
                    request.id.unwrap_or(JsonRpcId::Null),
                    json!({}),
                ))
            };
        }

        let id = request.id?;

        let result = self.dispatch_rpc_method(&request.method, request.params);
        Some(match result {
            Ok(value) => JsonRpcResponse::ok(id, value),
            Err(err) => JsonRpcResponse::err(id, err.to_rpc_error()),
        })
    }

    fn dispatch_rpc_method(
        &mut self,
        method: &str,
        params: Option<Value>,
    ) -> Result<Value, McpError> {
        match method {
            "initialize" => {
                if let Some(raw) = params {
                    let _: InitializeParams = parse_args(raw)?;
                }
                self.initialized = true;
                serde_json::to_value(InitializeResult::current()).map_err(McpError::Serde)
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let tools: Vec<ToolDescriptor> = self
                    .capability_registry
                    .list()
                    .into_iter()
                    .filter(|spec| {
                        let mcp_spec = capability_spec_to_mcp_tool(spec);
                        self.policy.is_tool_visible(&mcp_spec)
                    })
                    .map(|spec| ToolDescriptor {
                        name: spec.mcp_tool_name(),
                        description: spec.description.clone(),
                        input_schema: spec.input_schema.clone(),
                    })
                    .collect();
                Ok(json!({ "tools": tools }))
            }
            "tools/call" => {
                let raw =
                    params.ok_or_else(|| McpError::invalid_params("tools/call requires params"))?;
                let call: ToolCallParams = parse_args(raw)?;
                let payload = self.call_tool(&call.name, call.arguments)?;
                let wrapped = ToolCallResult::success(payload)?;
                serde_json::to_value(wrapped).map_err(McpError::Serde)
            }
            "resources/list" => Ok(json!({ "resources": all_resource_descriptors() })),
            "resources/read" => {
                let raw = params
                    .ok_or_else(|| McpError::invalid_params("resources/read requires params"))?;
                let read_params: ResourceReadParams = parse_args(raw)?;
                let payload = self.read_resource(&read_params.uri)?;
                let wrapped = ResourceReadResult::json_resource(read_params.uri, &payload)?;
                serde_json::to_value(wrapped).map_err(McpError::Serde)
            }
            _ => Err(McpError::MethodNotFound(method.to_string())),
        }
    }

    pub fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, McpError> {
        let canonical = canonical_capability_name(name);
        if let Some(resolved) = self.capability_registry.resolve_name(&canonical)
            && let Some(spec) = self.capability_registry.get(resolved)
        {
            let mcp_spec = capability_spec_to_mcp_tool(spec);
            if !self.policy.is_tool_visible(&mcp_spec) {
                return Err(McpError::UnauthorizedTier(format!(
                    "tool '{}' requires tier '{}'",
                    spec.mcp_tool_name(),
                    command_risk_to_mcp_tier(spec.risk)
                )));
            }
        }
        self.call_tool_unchecked(name, arguments)
    }

    pub(crate) fn call_tool_unchecked(
        &mut self,
        name: &str,
        arguments: Value,
    ) -> Result<Value, McpError> {
        dispatch_tool(self, name, arguments)
    }

    pub fn read_resource(&self, uri: &str) -> Result<Value, McpError> {
        read_resource(self, uri)
    }

    pub(super) fn build_transaction(
        base: &Project,
        label: NonEmptyString,
        commands: Vec<Command>,
    ) -> Result<Transaction, McpError> {
        let mut alloc = base.id_allocator.clone();
        let tx_id = alloc
            .allocate_transaction()
            .map_err(|err| McpError::Bus(err.into()))?;
        Ok(Transaction {
            id: tx_id,
            actor: Actor::Agent,
            label,
            commands,
        })
    }

    pub(super) fn verify_bus_revision(
        &self,
        expected: Option<ProjectRevision>,
        commands: &[Command],
    ) -> Result<(), McpError> {
        if let Some(exp) = expected
            && exp != self.bus.revision()
        {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus.build_revision_conflict(exp, commands),
            )));
        }
        Ok(())
    }

    pub(super) fn build_track_patch_conflict(
        &self,
        expected: ProjectRevision,
        track_id: TrackId,
        commands: &[Command],
    ) -> McpError {
        let mut conflict = self.bus.build_revision_conflict(expected, commands);
        if conflict.affected_entities.is_empty() {
            conflict.affected_entities.push(ConflictEntityRef {
                entity_kind: "track".to_string(),
                entity_id: track_id.get().to_string(),
                path: Some("patch".to_string()),
            });
        }
        McpError::Bus(BusError::RevisionConflict(conflict))
    }

    pub fn execute_commands(
        &mut self,
        label: NonEmptyString,
        commands: Vec<Command>,
        expected_revision: Option<ProjectRevision>,
        mode: ExecutionMode,
    ) -> Result<Value, McpError> {
        match mode {
            ExecutionMode::Commit => {
                let before = self.bus.snapshot();
                let tx = Self::build_transaction(&before, label, commands)?;
                let outcome = self
                    .bus
                    .dispatch_checked(tx, expected_revision, &self.registry)?;
                self.record_current_snapshot();
                let detailed_diff = compute_detailed_project_diff(&before, &self.bus.snapshot());
                Ok(json!({
                    "mode": "commit",
                    "outcome": outcome,
                    "detailed_diff": detailed_diff,
                }))
            }
            ExecutionMode::Preview => {
                if self.active_preview.is_some() {
                    if let Some(exp) = expected_revision
                        && let Some(session) = &self.active_preview
                        && session.base_revision() != exp
                    {
                        let conflict = if self.bus.revision() != exp {
                            self.bus.build_revision_conflict(exp, &commands)
                        } else {
                            RevisionConflict {
                                expected_revision: exp,
                                actual_revision: session.base_revision(),
                                latest_actor: Some(session.actor()),
                                latest_label: Some(session.label().as_str().to_string()),
                                affected_entities: collect_affected_entities(&commands),
                            }
                        };
                        return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
                    }
                    self.preview_apply(label, commands)
                } else {
                    self.preview_begin(label, commands, expected_revision)
                }
            }
        }
    }
}
