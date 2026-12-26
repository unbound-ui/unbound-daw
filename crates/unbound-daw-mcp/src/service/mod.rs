use std::sync::Arc;

use serde_json::{Value, json};
use unbound_daw_core::bus::{
    Actor, Command, CommitOutcome, HistoryConfig, Transaction, TransactionBus,
};
use unbound_daw_core::diff::compute_detailed_project_diff;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::{PreviewSession, PreviewSlot};
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::error::McpError;
use crate::protocol::schema::{all_resource_descriptors, all_tool_descriptors};
use crate::protocol::{
    InitializeParams, InitializeResult, JsonRpcId, JsonRpcRequest, JsonRpcResponse,
    ResourceReadParams, ResourceReadResult, ToolCallParams, ToolCallResult, decode_request_line,
};
use crate::resources::{PreviewStatusSummary, read_resource};
use crate::telemetry_gate::{
    AcousticGatePolicy, DEFAULT_MAX_RENDER_DURATION_SECS, ExtendedAcousticReport,
    PreviewAcousticComparison, TelemetryRenderOutcome, compute_acoustic_delta,
    evaluate_acoustic_gate,
};
use crate::tools::telemetry::RenderTarget;
use crate::tools::{ExecutionMode, dispatch_tool, parse_args};

#[derive(Debug, Clone)]
pub struct McpSessionHost {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    active_preview: Option<PreviewSession>,
    last_telemetry: Option<TelemetryRenderOutcome>,
    initialized: bool,
    max_render_duration_secs: f64,
}

impl McpSessionHost {
    pub fn new(bus: TransactionBus, registry: DspNodeRegistry) -> Self {
        Self {
            bus,
            registry,
            active_preview: None,
            last_telemetry: None,
            initialized: false,
            max_render_duration_secs: DEFAULT_MAX_RENDER_DURATION_SECS,
        }
    }

    pub fn from_project(project: Project, history_config: HistoryConfig) -> Result<Self, McpError> {
        let registry = DspNodeRegistry::new();
        let bus = TransactionBus::new(project, history_config, &registry)?;
        Ok(Self::new(bus, registry))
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

    pub fn active_preview(&self) -> Option<&PreviewSession> {
        self.active_preview.as_ref()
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
            "tools/list" => Ok(json!({ "tools": all_tool_descriptors() })),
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
        dispatch_tool(self, name, arguments)
    }

    pub fn read_resource(&self, uri: &str) -> Result<Value, McpError> {
        read_resource(self, uri)
    }

    fn build_transaction(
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

    fn verify_expected_revision(
        actual: ProjectRevision,
        expected: Option<ProjectRevision>,
    ) -> Result<(), McpError> {
        if let Some(exp) = expected
            && exp != actual
        {
            return Err(McpError::BaseRevisionConflict {
                expected: exp,
                actual,
            });
        }
        Ok(())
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
                Self::verify_expected_revision(self.bus.revision(), expected_revision)?;
                let before = self.bus.snapshot();
                let tx = Self::build_transaction(&before, label, commands)?;
                let outcome = self.bus.dispatch(tx, &self.registry)?;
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
                        return Err(McpError::BaseRevisionConflict {
                            expected: exp,
                            actual: session.base_revision(),
                        });
                    }
                    self.preview_apply(label, commands)
                } else {
                    self.preview_begin(label, commands, expected_revision)
                }
            }
        }
    }

    pub fn preview_begin(
        &mut self,
        label: NonEmptyString,
        commands: Vec<Command>,
        expected_revision: Option<ProjectRevision>,
    ) -> Result<Value, McpError> {
        if let Some(existing) = &self.active_preview {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        Self::verify_expected_revision(self.bus.revision(), expected_revision)?;
        let base = self.bus.snapshot();
        let tx = Self::build_transaction(&base, label, commands)?;
        let session = self.bus.begin_preview(tx, &self.registry)?;
        let status = PreviewStatusSummary::from_session(&session);
        let detailed_diff = session.detailed_diff().clone();
        self.active_preview = Some(session);
        Ok(json!({
            "mode": "preview",
            "session": status,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_apply(
        &mut self,
        label: NonEmptyString,
        commands: Vec<Command>,
    ) -> Result<Value, McpError> {
        let Some(session) = &mut self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let candidate = session.candidate_snapshot();
        let tx = Self::build_transaction(&candidate, label, commands)?;
        session.apply_preview_transaction(tx, &self.registry)?;
        let status = PreviewStatusSummary::from_session(session);
        let detailed_diff = session.detailed_diff().clone();
        Ok(json!({
            "mode": "preview",
            "session": status,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_switch_slot(&mut self, slot: PreviewSlot) -> Result<Value, McpError> {
        let Some(session) = &mut self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        session.select_slot(slot);
        let status = PreviewStatusSummary::from_session(session);
        Ok(json!({
            "session": status,
            "active_slot": slot,
        }))
    }

    pub fn preview_diff(&self) -> Result<Value, McpError> {
        let Some(session) = &self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let status = PreviewStatusSummary::from_session(session);
        Ok(json!({
            "session": status,
            "detailed_diff": session.detailed_diff(),
        }))
    }

    pub fn preview_commit(&mut self) -> Result<Value, McpError> {
        let Some(session_ref) = &self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let actual_revision = self.bus.revision();
        if actual_revision != session_ref.base_revision() {
            return Err(McpError::BaseRevisionConflict {
                expected: session_ref.base_revision(),
                actual: actual_revision,
            });
        }
        let Some(session) = self.active_preview.take() else {
            return Err(McpError::PreviewSessionMissing);
        };
        let session_id = session.id();
        let before = self.bus.snapshot();
        let outcome = self.bus.commit_preview(session, &self.registry)?;
        let detailed_diff = compute_detailed_project_diff(&before, &self.bus.snapshot());
        Ok(json!({
            "committed_session_id": session_id,
            "outcome": outcome,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_discard(&mut self) -> Result<Value, McpError> {
        let Some(session) = self.active_preview.take() else {
            return Err(McpError::PreviewSessionMissing);
        };
        let session_id = session.id();
        self.bus.discard_preview(session);
        Ok(json!({
            "discarded": true,
            "session_id": session_id,
            "current_revision": self.bus.revision(),
        }))
    }

    pub fn history_undo(&mut self) -> Result<CommitOutcome, McpError> {
        Ok(self.bus.undo()?)
    }

    pub fn history_redo(&mut self) -> Result<CommitOutcome, McpError> {
        Ok(self.bus.redo()?)
    }

    pub fn history_rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, McpError> {
        Ok(self
            .bus
            .rollback_to_revision(target_revision, Actor::Agent, label)?)
    }

    fn render_snapshot_report(
        &self,
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
    ) -> Result<ExtendedAcousticReport, McpError> {
        let sample_range = project.timebase.tick_range_to_sample_range(
            tick_range,
            sample_rate,
            RoundingMode::Nearest,
        )?;
        let frame_count = sample_range
            .end()
            .get()
            .saturating_sub(sample_range.start().get());
        if frame_count == 0 {
            return Err(McpError::TelemetryInvalid(
                "render sample range resolved to zero frames".to_string(),
            ));
        }
        let duration_secs = (frame_count as f64) / (sample_rate.get() as f64);
        if duration_secs > max_duration_secs {
            return Err(McpError::TelemetryInvalid(format!(
                "render duration {duration_secs:.3}s exceeds limit {max_duration_secs:.3}s"
            )));
        }
        let buffer = OfflineRenderer::render_buffer(
            project,
            sample_rate,
            seed,
            sample_range.start(),
            sample_range.end(),
            &self.registry,
        )?;
        Ok(ExtendedAcousticReport::from_core_report(
            buffer.report,
            sample_rate,
        ))
    }

    pub fn render_telemetry(
        &mut self,
        target: RenderTarget,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
        policy: &AcousticGatePolicy,
    ) -> Result<TelemetryRenderOutcome, McpError> {
        let snapshot = match target {
            RenderTarget::Current => self.bus.snapshot(),
            RenderTarget::PreviewA => self
                .active_preview
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?
                .baseline_snapshot(),
            RenderTarget::PreviewB => self
                .active_preview
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?
                .candidate_snapshot(),
        };

        let report = self.render_snapshot_report(
            &snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let verdict = evaluate_acoustic_gate(&report, policy);
        let outcome = TelemetryRenderOutcome {
            target: target.as_str().to_string(),
            sample_rate_hz: sample_rate.get(),
            seed: seed.get(),
            start_tick: tick_range.start().get(),
            end_tick: tick_range.end().get(),
            report,
            verdict,
        };
        self.last_telemetry = Some(outcome.clone());
        Ok(outcome)
    }

    pub fn compare_preview_acoustics(
        &mut self,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
        policy: &AcousticGatePolicy,
    ) -> Result<PreviewAcousticComparison, McpError> {
        let session = self
            .active_preview
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?;
        let baseline_snapshot = session.baseline_snapshot();
        let candidate_snapshot = session.candidate_snapshot();

        let baseline_a = self.render_snapshot_report(
            &baseline_snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let candidate_b = self.render_snapshot_report(
            &candidate_snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let baseline_verdict = evaluate_acoustic_gate(&baseline_a, policy);
        let candidate_verdict = evaluate_acoustic_gate(&candidate_b, policy);
        let delta = compute_acoustic_delta(&baseline_a, &candidate_b);

        self.last_telemetry = Some(TelemetryRenderOutcome {
            target: RenderTarget::PreviewB.as_str().to_string(),
            sample_rate_hz: sample_rate.get(),
            seed: seed.get(),
            start_tick: tick_range.start().get(),
            end_tick: tick_range.end().get(),
            report: candidate_b,
            verdict: candidate_verdict.clone(),
        });

        Ok(PreviewAcousticComparison {
            sample_rate_hz: sample_rate.get(),
            seed: seed.get(),
            start_tick: tick_range.start().get(),
            end_tick: tick_range.end().get(),
            baseline_a,
            baseline_verdict,
            candidate_b,
            candidate_verdict,
            delta,
        })
    }
}
