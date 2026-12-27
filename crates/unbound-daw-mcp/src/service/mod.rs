mod automix;

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
};
use unbound_daw_core::bus::{
    Actor, BusError, Command, CommitOutcome, ConflictEntityRef, HistoryConfig, RevisionConflict,
    Transaction, TransactionBus, collect_affected_entities,
};
use unbound_daw_core::diff::{
    DiffOverlaySnapshot, build_diff_overlay_snapshot, compute_detailed_project_diff,
};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, ParamKey};
use unbound_daw_core::preview::{PreviewSession, PreviewSlot};
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::automix::AutoMixSession;
use crate::error::McpError;
use crate::optimizer::{
    AudioToPatchSession, AudioToPatchSessionConfig, OptimizationApplyMode, OptimizationConfig,
    OptimizationStatus, OptimizationStopReason, run_audio_to_patch_optimization,
};
use crate::protocol::schema::{all_resource_descriptors, all_tool_descriptors};
use crate::protocol::{
    InitializeParams, InitializeResult, JsonRpcId, JsonRpcRequest, JsonRpcResponse,
    ResourceReadParams, ResourceReadResult, ToolCallParams, ToolCallResult, decode_request_line,
};
use crate::resources::{PreviewStatusSummary, read_resource};
use crate::telemetry_gate::{
    AcousticGatePolicy, DEFAULT_MAX_RENDER_DURATION_SECS, DetailedAcousticReport,
    PreviewAcousticComparison, TelemetryRenderOutcome, analyze_stereo_detailed_report,
    compute_acoustic_delta, evaluate_acoustic_gate,
};
use crate::tools::telemetry::RenderTarget;
use crate::tools::{ExecutionMode, dispatch_tool, parse_args};

#[derive(Debug, Clone)]
pub struct McpSessionHost {
    bus: TransactionBus,
    registry: DspNodeRegistry,
    active_preview: Option<PreviewSession>,
    preview_commands: Vec<Command>,
    active_audio_to_patch: Option<AudioToPatchSession>,
    next_audio_to_patch_session_id: u64,
    audio_to_patch_owns_preview: bool,
    active_automix: Option<AutoMixSession>,
    next_automix_session_id: u64,
    automix_owns_preview: bool,
    revision_snapshots: BTreeMap<ProjectRevision, Arc<Project>>,
    last_telemetry: Option<TelemetryRenderOutcome>,
    initialized: bool,
    max_render_duration_secs: f64,
}

impl McpSessionHost {
    pub fn new(bus: TransactionBus, registry: DspNodeRegistry) -> Self {
        let mut revision_snapshots = BTreeMap::new();
        revision_snapshots.insert(bus.revision(), bus.snapshot());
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
            revision_snapshots,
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

    fn record_current_snapshot(&mut self) {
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

    fn verify_bus_revision(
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

    fn build_track_patch_conflict(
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

    fn discard_owned_audio_to_patch_preview(&mut self) {
        if self.audio_to_patch_owns_preview {
            if let Some(preview) = self.active_preview.take() {
                self.bus.discard_preview(preview);
            }
            self.preview_commands.clear();
            self.audio_to_patch_owns_preview = false;
        }
    }

    fn mount_audio_to_patch_preview(
        &mut self,
        candidate_index: usize,
        slot: PreviewSlot,
    ) -> Result<
        (
            Option<unbound_daw_core::id::PreviewSessionId>,
            DiffOverlaySnapshot,
        ),
        McpError,
    > {
        self.discard_owned_audio_to_patch_preview();

        let (track_id, base_revision, commands) = {
            let session = self
                .active_audio_to_patch
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?;
            (
                session.track_id(),
                session.base_revision(),
                session.candidate_commands(candidate_index)?,
            )
        };

        let mut preview_session_id = None;
        let mut preview_slot = None;

        if !commands.is_empty() && self.bus.revision() == base_revision {
            let base = self.bus.snapshot();
            let label = NonEmptyString::new(format!(
                "Audio-to-Patch preview track {} candidate {}",
                track_id.get(),
                candidate_index
            ))
            .map_err(|err| McpError::Internal(err.to_string()))?;
            let tracked_commands = commands.clone();
            let tx = Self::build_transaction(&base, label, commands)?;
            let mut preview = self.bus.begin_preview(tx, &self.registry)?;
            preview.select_slot(slot);
            preview_session_id = Some(preview.id());
            preview_slot = Some(slot);
            self.active_preview = Some(preview);
            self.preview_commands = tracked_commands;
            self.audio_to_patch_owns_preview = true;
        }

        let overlay = self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .build_candidate_diff_overlay(candidate_index, preview_session_id, preview_slot)?;

        Ok((preview_session_id, overlay))
    }

    fn sync_audio_to_patch_review_state(&mut self) -> Result<(), McpError> {
        let should_mount = self.active_audio_to_patch.as_ref().is_some_and(|s| {
            s.stage() == AudioToPatchStage::ReadyForReview && s.candidate_count() > 0
        });
        if !should_mount {
            return Ok(());
        }

        let (preview_session_id, overlay) =
            self.mount_audio_to_patch_preview(0, PreviewSlot::CandidateB)?;
        if let Some(session) = &mut self.active_audio_to_patch {
            session.sync_review_overlay(preview_session_id, Some(overlay));
            if let (Some(cfg), Some(best)) = (session.config(), session.candidate(0)) {
                self.last_telemetry = Some(TelemetryRenderOutcome {
                    target: "audio_to_patch_session".to_string(),
                    sample_rate_hz: cfg.sample_rate.get(),
                    seed: cfg.render_seed.get(),
                    start_tick: cfg.tick_range.start().get(),
                    end_tick: cfg.tick_range.end().get(),
                    report: best.report,
                    verdict: best.verdict.clone(),
                });
            }
        }
        Ok(())
    }

    fn resolve_audio_to_patch_session_mut(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
    ) -> Result<&mut AudioToPatchSession, McpError> {
        let Some(session) = &mut self.active_audio_to_patch else {
            return Err(McpError::PreviewSessionMissing);
        };
        if let Some(req_id) = session_id
            && session.session_id() != req_id
        {
            return Err(McpError::EntityNotFound(format!(
                "audio-to-patch session {} not found",
                req_id.get()
            )));
        }
        Ok(session)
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
        if let Some(a2p) = &self.active_audio_to_patch
            && a2p.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                a2p.session_id().get()
            )));
        }
        self.ensure_no_active_automix()?;
        self.verify_bus_revision(expected_revision, &commands)?;
        let base = self.bus.snapshot();
        let tracked_commands = commands.clone();
        let tx = Self::build_transaction(&base, label, commands)?;
        let session = self.bus.begin_preview(tx, &self.registry)?;
        let status = PreviewStatusSummary::from_session(&session);
        let detailed_diff = session.detailed_diff().clone();
        self.active_preview = Some(session);
        self.preview_commands = tracked_commands;
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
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
        let tracked_commands = commands.clone();
        let tx = Self::build_transaction(&candidate, label, commands)?;
        session.apply_preview_transaction(tx, &self.registry)?;
        self.preview_commands.extend(tracked_commands);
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
            let conflict = self
                .bus
                .build_revision_conflict(session_ref.base_revision(), &self.preview_commands);
            return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
        }
        let Some(session) = self.active_preview.take() else {
            return Err(McpError::PreviewSessionMissing);
        };
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        let session_id = session.id();
        let before = self.bus.snapshot();
        let outcome = self.bus.commit_preview(session, &self.registry)?;
        self.preview_commands.clear();
        self.record_current_snapshot();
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
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        let session_id = session.id();
        self.preview_commands.clear();
        self.bus.discard_preview(session);
        Ok(json!({
            "discarded": true,
            "session_id": session_id,
            "current_revision": self.bus.revision(),
        }))
    }

    pub fn history_undo(&mut self) -> Result<CommitOutcome, McpError> {
        let outcome = self.bus.undo()?;
        self.record_current_snapshot();
        Ok(outcome)
    }

    pub fn history_redo(&mut self) -> Result<CommitOutcome, McpError> {
        let outcome = self.bus.redo()?;
        self.record_current_snapshot();
        Ok(outcome)
    }

    pub fn history_rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, McpError> {
        let outcome = self
            .bus
            .rollback_to_revision(target_revision, Actor::Agent, label)?;
        self.record_current_snapshot();
        Ok(outcome)
    }

    fn render_snapshot_report(
        &self,
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
    ) -> Result<DetailedAcousticReport, McpError> {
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
        Ok(analyze_stereo_detailed_report(
            &buffer.left,
            &buffer.right,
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

    pub fn auto_patch_optimize(
        &mut self,
        config: OptimizationConfig,
        apply_mode: OptimizationApplyMode,
        rollback_on_non_convergence: bool,
        expected_revision: Option<ProjectRevision>,
        label: NonEmptyString,
    ) -> Result<Value, McpError> {
        if apply_mode == OptimizationApplyMode::Preview
            && let Some(existing) = &self.active_preview
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }

        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            let mut conflict = self.bus.build_revision_conflict(exp, &[]);
            conflict.affected_entities.push(ConflictEntityRef {
                entity_kind: "track".to_string(),
                entity_id: config.track_id.get().to_string(),
                path: Some("patch".to_string()),
            });
            return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
        }

        let base_snapshot = self.bus.snapshot();
        let outcome = run_audio_to_patch_optimization(&base_snapshot, &config, &self.registry)?;

        self.last_telemetry = Some(TelemetryRenderOutcome {
            target: "auto_patch_optimize".to_string(),
            sample_rate_hz: config.sample_rate.get(),
            seed: config.render_seed.get(),
            start_tick: config.tick_range.start().get(),
            end_tick: config.tick_range.end().get(),
            report: outcome.best_report,
            verdict: outcome.best_verdict.clone(),
        });

        let converged = outcome.stop_reason == OptimizationStopReason::Converged;
        let improved = outcome.best_feasible
            && outcome.best_distance < outcome.baseline_distance
            && !outcome.best_params.is_empty();
        let should_apply =
            outcome.best_feasible && (converged || (!rollback_on_non_convergence && improved));

        if !should_apply {
            return Ok(json!({
                "status": OptimizationStatus::RolledBack,
                "stop_reason": outcome.stop_reason,
                "rolled_back": true,
                "apply_mode": apply_mode,
                "evaluations": outcome.evaluations,
                "optimizer_seed": outcome.optimizer_seed,
                "render_seed": outcome.render_seed,
                "baseline_distance": outcome.baseline_distance,
                "best_distance": outcome.best_distance,
                "baseline_report": outcome.baseline_report,
                "best_report": outcome.best_report,
                "best_verdict": outcome.best_verdict,
                "optimized_params": outcome.best_params,
                "trace": outcome.trace,
                "diff_overlay": null,
            }));
        }

        let status = if converged {
            OptimizationStatus::Converged
        } else {
            OptimizationStatus::AppliedBest
        };

        let mut commands = Vec::with_capacity(outcome.best_params.len());
        for change in &outcome.best_params {
            let key = ParamKey::new(change.param_key.clone())?;
            commands.push(Command::SetPatchNodeParam {
                track_id: config.track_id,
                node_id: change.node_id,
                key,
                value: change.after.clone(),
            });
        }

        let diff_overlay: Option<DiffOverlaySnapshot> = match apply_mode {
            OptimizationApplyMode::DryRun => {
                if commands.is_empty() {
                    None
                } else {
                    let mut preview_project = (*base_snapshot).clone();
                    if let Some(track) = preview_project.tracks.get_mut(&config.track_id) {
                        for change in &outcome.best_params {
                            if let Some(node) = track.patch.nodes.get_mut(&change.node_id) {
                                let key = ParamKey::new(change.param_key.clone())?;
                                node.params.insert(key, change.after.clone());
                            }
                        }
                    }
                    Some(build_diff_overlay_snapshot(
                        &base_snapshot,
                        &preview_project,
                        None,
                        None,
                    ))
                }
            }
            OptimizationApplyMode::Preview => {
                if commands.is_empty() {
                    None
                } else {
                    self.preview_begin(label, commands, expected_revision)?;
                    self.preview_diff_overlay()
                }
            }
            OptimizationApplyMode::Commit => {
                if commands.is_empty() {
                    None
                } else {
                    let before = self.bus.snapshot();
                    let tx = Self::build_transaction(&before, label, commands)?;
                    let _ = self
                        .bus
                        .dispatch_checked(tx, expected_revision, &self.registry)?;
                    self.record_current_snapshot();
                    Some(build_diff_overlay_snapshot(
                        &before,
                        &self.bus.snapshot(),
                        None,
                        None,
                    ))
                }
            }
        };

        Ok(json!({
            "status": status,
            "stop_reason": outcome.stop_reason,
            "rolled_back": false,
            "apply_mode": apply_mode,
            "evaluations": outcome.evaluations,
            "optimizer_seed": outcome.optimizer_seed,
            "render_seed": outcome.render_seed,
            "baseline_distance": outcome.baseline_distance,
            "best_distance": outcome.best_distance,
            "baseline_report": outcome.baseline_report,
            "best_report": outcome.best_report,
            "best_verdict": outcome.best_verdict,
            "optimized_params": outcome.best_params,
            "trace": outcome.trace,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn audio_to_patch_start(
        &mut self,
        config: AudioToPatchSessionConfig,
        run_immediately: bool,
        expected_revision: Option<ProjectRevision>,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        if let Some(existing) = &self.active_audio_to_patch
            && existing.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                existing.session_id().get()
            )));
        }
        self.ensure_no_active_automix()?;
        if let Some(existing) = &self.active_preview {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(self.build_track_patch_conflict(exp, config.track_id, &[]));
        }

        let session_id = AudioToPatchSessionId::new(self.next_audio_to_patch_session_id);
        self.next_audio_to_patch_session_id += 1;

        let base_snapshot = self.bus.snapshot();
        let track_id = config.track_id;
        let max_iterations = config.max_iterations;
        let max_total_render_secs = config.max_total_render_secs;

        let mut session = match AudioToPatchSession::start(
            session_id,
            base_snapshot.clone(),
            config,
            &self.registry,
        ) {
            Ok(s) => s,
            Err(err) => {
                self.active_audio_to_patch = Some(AudioToPatchSession::failed(
                    session_id,
                    track_id,
                    base_snapshot,
                    max_iterations,
                    max_total_render_secs,
                    err.machine_code(),
                    err.to_string(),
                ));
                return Err(err);
            }
        };

        if run_immediately {
            session.run_to_completion(&self.registry)?;
        }

        self.active_audio_to_patch = Some(session);
        self.sync_audio_to_patch_review_state()?;

        Ok(self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .snapshot())
    }

    pub fn audio_to_patch_step(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        max_steps: usize,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        let registry = self.registry.clone();
        {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            session.step_batch(max_steps, &registry)?;
        }
        self.sync_audio_to_patch_review_state()?;
        Ok(self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .snapshot())
    }

    pub fn audio_to_patch_status(
        &self,
        session_id: Option<AudioToPatchSessionId>,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, McpError> {
        if let Some(req_id) = session_id {
            match &self.active_audio_to_patch {
                Some(session) if session.session_id() == req_id => {
                    return Ok(Some(session.snapshot()));
                }
                _ => {
                    return Err(McpError::EntityNotFound(format!(
                        "audio-to-patch session {} not found",
                        req_id.get()
                    )));
                }
            }
        }
        Ok(self.active_audio_to_patch_snapshot())
    }

    pub fn audio_to_patch_preview(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        preview_mode: AudioToPatchPreviewMode,
        candidate_index: Option<usize>,
    ) -> Result<Value, McpError> {
        let cand_idx = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AudioToPatchStage::ReadyForReview | AudioToPatchStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session {} cannot switch preview in stage {:?}",
                    session.session_id().get(),
                    session.stage()
                )));
            }
            if preview_mode == AudioToPatchPreviewMode::ReferenceAudio
                && !session.has_reference_audio()
            {
                return Err(McpError::invalid_field(
                    "preview_mode",
                    "reference_audio preview requires a session started from reference_wav_path",
                ));
            }
            let idx = candidate_index.unwrap_or(session.selected_candidate_index());
            if idx >= session.candidate_count() {
                return Err(McpError::invalid_field(
                    "candidate_index",
                    format!(
                        "candidate_index {idx} out of range (available: {})",
                        session.candidate_count()
                    ),
                ));
            }
            idx
        };

        let slot = match preview_mode {
            AudioToPatchPreviewMode::OriginalPatch | AudioToPatchPreviewMode::ReferenceAudio => {
                PreviewSlot::BaselineA
            }
            AudioToPatchPreviewMode::CandidatePatch => PreviewSlot::CandidateB,
        };

        let (preview_session_id, diff_overlay) =
            self.mount_audio_to_patch_preview(cand_idx, slot)?;
        let session = self.resolve_audio_to_patch_session_mut(session_id)?;
        session.set_preview_state(
            preview_mode,
            cand_idx,
            preview_session_id,
            Some(diff_overlay.clone()),
        );
        let snapshot = session.snapshot();
        Ok(json!({
            "snapshot": snapshot,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn audio_to_patch_apply(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        candidate_index: Option<usize>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (track_id, base_revision, cand_idx, commands) = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AudioToPatchStage::ReadyForReview | AudioToPatchStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session {} cannot apply in stage {:?}",
                    session.session_id().get(),
                    session.stage()
                )));
            }
            let idx = candidate_index.unwrap_or(session.selected_candidate_index());
            let candidate = session.candidate(idx).ok_or_else(|| {
                McpError::invalid_field(
                    "candidate_index",
                    format!(
                        "candidate_index {idx} out of range (available: {})",
                        session.candidate_count()
                    ),
                )
            })?;
            if !candidate.feasible {
                return Err(McpError::PreviewSessionConflict(format!(
                    "candidate {idx} did not pass the acoustic gate and cannot be applied"
                )));
            }
            (
                session.track_id(),
                session.base_revision(),
                idx,
                session.candidate_commands(idx)?,
            )
        };

        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(self.build_track_patch_conflict(exp, track_id, &commands));
        }
        if self.bus.revision() != base_revision {
            return Err(self.build_track_patch_conflict(base_revision, track_id, &commands));
        }

        self.discard_owned_audio_to_patch_preview();

        if commands.is_empty() {
            let current_rev = self.bus.revision();
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            session.mark_applied(current_rev, cand_idx, None);
            return Ok(json!({
                "snapshot": session.snapshot(),
                "outcome": null,
                "diff_overlay": null,
            }));
        }

        let commit_label = match label {
            Some(l) => l,
            None => NonEmptyString::new(format!(
                "Apply Audio-to-Patch track {} candidate {}",
                track_id.get(),
                cand_idx
            ))
            .map_err(|err| McpError::Internal(err.to_string()))?,
        };
        let before = self.bus.snapshot();
        let tx = Self::build_transaction(&before, commit_label, commands)?;
        let outcome = self
            .bus
            .dispatch_checked(tx, Some(base_revision), &self.registry)?;
        self.record_current_snapshot();
        let diff_overlay = build_diff_overlay_snapshot(&before, &self.bus.snapshot(), None, None);

        let session = self.resolve_audio_to_patch_session_mut(session_id)?;
        session.mark_applied(outcome.revision, cand_idx, Some(diff_overlay.clone()));
        let snapshot = session.snapshot();

        Ok(json!({
            "snapshot": snapshot,
            "outcome": outcome,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn audio_to_patch_rollback(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (stage, track_id, base_revision, applied_revision) = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            (
                session.stage(),
                session.track_id(),
                session.base_revision(),
                session.applied_revision(),
            )
        };

        match stage {
            AudioToPatchStage::AnalyzingReference
            | AudioToPatchStage::Optimizing
            | AudioToPatchStage::ReadyForReview
            | AudioToPatchStage::PreviewingCandidate => {
                self.discard_owned_audio_to_patch_preview();
                let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                session.mark_rolled_back(None);
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": null,
                }))
            }
            AudioToPatchStage::Applied => {
                let current_rev = self.bus.revision();
                if let Some(exp) = expected_revision
                    && exp != current_rev
                {
                    return Err(self.build_track_patch_conflict(exp, track_id, &[]));
                }
                if let Some(applied_rev) = applied_revision
                    && current_rev != applied_rev
                    && expected_revision != Some(current_rev)
                {
                    return Err(self.build_track_patch_conflict(applied_rev, track_id, &[]));
                }

                if current_rev == base_revision {
                    let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                    session.mark_rolled_back(Some(base_revision));
                    return Ok(json!({
                        "snapshot": session.snapshot(),
                        "rollback_outcome": null,
                    }));
                }

                let rollback_label = match label {
                    Some(l) => l,
                    None => NonEmptyString::new(format!(
                        "Rollback Audio-to-Patch track {} to rev {}",
                        track_id.get(),
                        base_revision.get()
                    ))
                    .map_err(|err| McpError::Internal(err.to_string()))?,
                };
                let outcome = self.history_rollback_to_revision(base_revision, rollback_label)?;
                let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                session.mark_rolled_back(Some(outcome.revision));
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": outcome,
                }))
            }
            AudioToPatchStage::Idle | AudioToPatchStage::RolledBack | AudioToPatchStage::Failed => {
                Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session cannot be rolled back in stage {stage:?}"
                )))
            }
        }
    }
}
