use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::acoustic::{
    ExportAcousticSummary, GateFinding, GateFindingSeverity, compute_acoustic_delta,
};
use unbound_daw_core::arrangement::{
    ProposalAbPreviewMetrics, ProposalId, ProposalKind, ProposalStatus,
};
use unbound_daw_core::bus::{Actor, BusError, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::RenderSeed;

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::{AcousticGatePolicy, evaluate_acoustic_gate};
use crate::tools::arrangement::{
    compute_spectral_similarity, render_project_detailed_report, spectral_profile_from_report,
};
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalPreviewAbArgs {
    proposal_id: ProposalId,
    #[serde(default)]
    start_tick: Option<u64>,
    #[serde(default)]
    end_tick: Option<u64>,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
    #[serde(default)]
    policy: AcousticGatePolicy,
    #[serde(default = "default_mount_preview")]
    mount_preview_session: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalCommitArgs {
    proposal_id: ProposalId,
    expected_revision: ProjectRevision,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    allow_gate_warning: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalRollbackArgs {
    proposal_id: ProposalId,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn default_mount_preview() -> bool {
    true
}

fn run_proposal_preview_ab(
    host: &mut McpSessionHost,
    expected_kind: ProposalKind,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ProposalPreviewAbArgs = parse_args(arguments)?;
    args.policy.validate()?;
    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;

    let (kind, status, base_revision, reference_hash, default_range, commands, mastering_ceiling) = {
        let proposal = host.get_proposal(args.proposal_id)?;
        let ceiling = proposal
            .mastering_diff
            .as_ref()
            .map(|d| d.true_peak_ceiling_dbtp);
        (
            proposal.kind,
            proposal.status,
            proposal.base_revision,
            proposal.reference_hash.clone(),
            proposal.tick_range,
            proposal.commands.clone(),
            ceiling,
        )
    };

    if kind != expected_kind {
        return Err(McpError::invalid_field(
            "proposal_id",
            format!(
                "proposal {} is {:?}, expected {:?}",
                args.proposal_id.get(),
                kind,
                expected_kind
            ),
        ));
    }

    if !matches!(status, ProposalStatus::Draft | ProposalStatus::Previewed) {
        return Err(McpError::PreviewSessionConflict(format!(
            "proposal {} cannot be previewed in status {status:?}",
            args.proposal_id.get()
        )));
    }

    let current_rev = host.bus().revision();
    if current_rev != base_revision {
        return Err(McpError::Bus(BusError::RevisionConflict(
            host.bus().build_revision_conflict(base_revision, &commands),
        )));
    }

    let tick_range = match (args.start_tick, args.end_tick) {
        (Some(s), Some(e)) => TickRange::new(Tick::new(s), Tick::new(e))
            .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?,
        (None, None) => default_range,
        _ => {
            return Err(McpError::invalid_params(
                "start_tick and end_tick must either both be provided or both omitted",
            ));
        }
    };

    let base_snapshot = host.bus().snapshot();
    let candidate_snapshot = if commands.is_empty() {
        base_snapshot.clone()
    } else {
        let mut sandbox_bus = TransactionBus::new(
            (*base_snapshot).clone(),
            HistoryConfig::new(2)?,
            host.registry(),
        )?;
        let mut alloc = base_snapshot.id_allocator.clone();
        let tx_id = alloc
            .allocate_transaction()
            .map_err(|err| McpError::Bus(err.into()))?;
        let tx = Transaction {
            id: tx_id,
            actor: Actor::Agent,
            label: NonEmptyString::new(format!(
                "Sandbox preview proposal {}",
                args.proposal_id.get()
            ))
            .map_err(|err| McpError::Internal(err.to_string()))?,
            commands: commands.clone(),
        };
        sandbox_bus.dispatch(tx, host.registry())?;
        sandbox_bus.snapshot()
    };

    let seed = RenderSeed::new(args.render_seed);
    let baseline_report = render_project_detailed_report(
        &base_snapshot,
        sample_rate,
        seed,
        tick_range,
        host.max_render_duration_secs(),
        host.registry(),
    )?;
    let candidate_report = render_project_detailed_report(
        &candidate_snapshot,
        sample_rate,
        seed,
        tick_range,
        host.max_render_duration_secs(),
        host.registry(),
    )?;

    let baseline_verdict = evaluate_acoustic_gate(&baseline_report, &args.policy);
    let candidate_verdict = evaluate_acoustic_gate(&candidate_report, &args.policy);
    let baseline_summary =
        ExportAcousticSummary::from_detailed_report(&baseline_report, &baseline_verdict);
    let candidate_summary =
        ExportAcousticSummary::from_detailed_report(&candidate_report, &candidate_verdict);
    let delta = compute_acoustic_delta(&baseline_report, &candidate_report);

    let mut findings = candidate_verdict.findings.clone();
    let mut gate_passed = candidate_verdict.passed();
    if let Some(ceiling) = mastering_ceiling
        && candidate_report.true_peak_dbtp > ceiling + 0.05
    {
        gate_passed = false;
        findings.push(GateFinding {
            code: "mastering_true_peak_ceiling_exceeded".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "true_peak_dbtp".to_string(),
            actual: candidate_report.true_peak_dbtp,
            limit: ceiling,
            message: format!(
                "candidate true peak {:.2} dBTP exceeds mastering ceiling {:.2} dBTP",
                candidate_report.true_peak_dbtp, ceiling
            ),
        });
    }

    let (sim_before, sim_after) = match host.get_reference_profile(&reference_hash) {
        Some(ref_prof) => (
            compute_spectral_similarity(
                spectral_profile_from_report(&baseline_report),
                ref_prof.spectral_profile,
            ),
            compute_spectral_similarity(
                spectral_profile_from_report(&candidate_report),
                ref_prof.spectral_profile,
            ),
        ),
        None => (0.0, 0.0),
    };

    let preview_mounted = if args.mount_preview_session {
        let label = NonEmptyString::new(format!("Proposal {} A/B preview", args.proposal_id.get()))
            .map_err(|err| McpError::Internal(err.to_string()))?;
        host.mount_proposal_preview(args.proposal_id, label, commands)?
    } else {
        false
    };

    let metrics = ProposalAbPreviewMetrics {
        proposal_id: args.proposal_id,
        baseline: baseline_summary,
        candidate: candidate_summary,
        delta,
        gate_passed,
        findings,
    };

    let proposal = host.get_proposal_mut(args.proposal_id)?;
    proposal.status = ProposalStatus::Previewed;
    proposal.preview_metrics = Some(metrics.clone());
    proposal.spectral_similarity_before = Some(sim_before);
    proposal.spectral_similarity_after = Some(sim_after);

    debug_assert_eq!(
        Arc::as_ptr(&base_snapshot),
        Arc::as_ptr(&host.bus().snapshot())
    );

    Ok(json!({
        "proposal_id": args.proposal_id,
        "kind": kind,
        "status": ProposalStatus::Previewed,
        "metrics": metrics,
        "spectral_similarity_before": sim_before,
        "spectral_similarity_after": sim_after,
        "preview_mounted": preview_mounted,
    }))
}

pub fn arrangement_preview_ab(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    run_proposal_preview_ab(host, ProposalKind::Arrangement, arguments)
}

pub fn mastering_preview_ab(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    run_proposal_preview_ab(host, ProposalKind::Mastering, arguments)
}

pub fn proposal_commit(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ProposalCommitArgs = parse_args(arguments)?;
    let _allow_warning = args.allow_gate_warning;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.commit_proposal(args.proposal_id, args.expected_revision, label)
}

pub fn proposal_rollback(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: ProposalRollbackArgs = parse_args(arguments)?;
    let label = match args.label {
        Some(raw) => Some(
            NonEmptyString::new(raw)
                .map_err(|err| McpError::invalid_field("label", err.to_string()))?,
        ),
        None => None,
    };
    host.rollback_proposal(args.proposal_id, args.expected_revision, label)
}
