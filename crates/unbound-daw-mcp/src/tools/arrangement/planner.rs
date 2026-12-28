use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::acoustic::BandEnergyDeltas;
use unbound_daw_core::arrangement::{
    ArrangementAction, ArrangementProposalDiff, ArrangementTrackSuggestion, ProposalKind,
    ProposalStatus, ReferenceAcousticProfile,
};
use unbound_daw_core::automix::{AutoMixTrackRole, SpectralBandKind};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{GainDb, MAX_TRACK_GAIN_DB, MIN_TRACK_GAIN_DB, Track};
use unbound_daw_core::patch::{FiniteF64, ParamKey, ParamValue};
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::{
    NODE_KIND_DRUM_KIT, NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD, RenderSeed,
};

use crate::error::McpError;
use crate::service::{McpSessionHost, StoredProposal};
use crate::tools::arrangement::{render_project_detailed_report, resolve_reference_profile};
use crate::tools::parse_args;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

const DEFAULT_MAX_GAIN_DELTA_DB: f64 = 4.0;
const MIN_MAX_GAIN_DELTA_DB: f64 = 0.5;
const MAX_MAX_GAIN_DELTA_DB: f64 = 6.0;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrangementProposePlanArgs {
    #[serde(default)]
    reference_hash: Option<String>,
    #[serde(default)]
    reference_profile: Option<ReferenceAcousticProfile>,
    start_tick: u64,
    end_tick: u64,
    #[serde(default)]
    track_ids: Option<Vec<TrackId>>,
    #[serde(default)]
    locked_track_ids: Option<Vec<TrackId>>,
    #[serde(default)]
    track_roles: Option<BTreeMap<String, AutoMixTrackRole>>,
    #[serde(default = "default_max_gain_delta_db")]
    max_gain_delta_db: f64,
    #[serde(default = "default_sample_rate")]
    sample_rate_hz: u32,
    #[serde(default)]
    render_seed: u64,
}

fn default_max_gain_delta_db() -> f64 {
    DEFAULT_MAX_GAIN_DELTA_DB
}

fn default_sample_rate() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

fn infer_track_role(
    track: &Track,
    explicit_roles: Option<&BTreeMap<String, AutoMixTrackRole>>,
) -> AutoMixTrackRole {
    if let Some(map) = explicit_roles
        && let Some(&role) = map.get(&track.id.get().to_string())
    {
        return role;
    }
    for node in track.patch.nodes.values() {
        match node.kind.as_str() {
            NODE_KIND_DRUM_KIT => return AutoMixTrackRole::Drums,
            NODE_KIND_SYNTH_BASS => return AutoMixTrackRole::Bass,
            NODE_KIND_SYNTH_LEAD => return AutoMixTrackRole::Lead,
            NODE_KIND_SYNTH_PAD => return AutoMixTrackRole::Pad,
            _ => {}
        }
    }
    let lower = track.name.as_str().to_ascii_lowercase();
    if lower.contains("drum") || lower.contains("kick") || lower.contains("perc") {
        AutoMixTrackRole::Drums
    } else if lower.contains("bass") || lower.contains("sub") {
        AutoMixTrackRole::Bass
    } else if lower.contains("lead") || lower.contains("melody") {
        AutoMixTrackRole::Lead
    } else if lower.contains("vocal") || lower.contains("vox") {
        AutoMixTrackRole::Vocal
    } else if lower.contains("pad") || lower.contains("string") {
        AutoMixTrackRole::Pad
    } else if lower.contains("fx") || lower.contains("riser") {
        AutoMixTrackRole::Fx
    } else {
        AutoMixTrackRole::Other
    }
}

fn role_band_delta(
    role: AutoMixTrackRole,
    low_delta: f64,
    mid_delta: f64,
    high_delta: f64,
) -> (f64, SpectralBandKind, &'static str) {
    match role {
        AutoMixTrackRole::Bass => (low_delta, SpectralBandKind::Bass, "low_gain_db"),
        AutoMixTrackRole::Drums => (
            0.5 * (low_delta + high_delta),
            SpectralBandKind::SubBass,
            "low_gain_db",
        ),
        AutoMixTrackRole::Lead | AutoMixTrackRole::Vocal => {
            (mid_delta, SpectralBandKind::Presence, "mid_gain_db")
        }
        AutoMixTrackRole::Pad | AutoMixTrackRole::Harmony => {
            (0.6 * mid_delta, SpectralBandKind::LowMid, "mid_gain_db")
        }
        AutoMixTrackRole::Fx | AutoMixTrackRole::Other => {
            (high_delta, SpectralBandKind::Brilliance, "high_gain_db")
        }
    }
}

pub fn arrangement_propose_plan(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ArrangementProposePlanArgs = parse_args(arguments)?;
    if !args.max_gain_delta_db.is_finite()
        || !(MIN_MAX_GAIN_DELTA_DB..=MAX_MAX_GAIN_DELTA_DB).contains(&args.max_gain_delta_db)
    {
        return Err(McpError::invalid_field(
            "max_gain_delta_db",
            format!(
                "max_gain_delta_db must be within {MIN_MAX_GAIN_DELTA_DB}..={MAX_MAX_GAIN_DELTA_DB}"
            ),
        ));
    }

    let profile = resolve_reference_profile(host, args.reference_hash, args.reference_profile)?;
    let sample_rate = SampleRate::new(args.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let tick_range = TickRange::new(Tick::new(args.start_tick), Tick::new(args.end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;

    let snapshot = host.bus().snapshot();
    let base_revision = snapshot.revision;
    let current_report = render_project_detailed_report(
        &snapshot,
        sample_rate,
        RenderSeed::new(args.render_seed),
        tick_range,
        host.max_render_duration_secs(),
        host.registry(),
    )?;

    let ref_low =
        0.5 * (profile.spectral_profile.sub_bass_dbfs + profile.spectral_profile.bass_dbfs);
    let ref_mid =
        0.5 * (profile.spectral_profile.low_mid_dbfs + profile.spectral_profile.high_mid_dbfs);
    let ref_high =
        0.5 * (profile.spectral_profile.presence_dbfs + profile.spectral_profile.brilliance_dbfs);

    let cur_bands = current_report.core.band_energies;
    let raw_low_delta = (ref_low - cur_bands.low_dbfs).clamp(-6.0, 6.0);
    let raw_mid_delta = (ref_mid - cur_bands.mid_dbfs).clamp(-6.0, 6.0);
    let raw_high_delta = (ref_high - cur_bands.high_dbfs).clamp(-6.0, 6.0);

    let locked: BTreeSet<TrackId> = args
        .locked_track_ids
        .unwrap_or_default()
        .into_iter()
        .collect();
    let target_ids: Vec<TrackId> = match args.track_ids {
        Some(ids) => {
            for &id in &ids {
                if !snapshot.tracks.contains_key(&id) {
                    return Err(McpError::EntityNotFound(format!(
                        "track {} not found",
                        id.get()
                    )));
                }
            }
            ids
        }
        None => snapshot.tracks.keys().copied().collect(),
    };

    let mut suggestions = Vec::new();
    let mut commands = Vec::new();
    let mut exp_low = 0.0_f64;
    let mut exp_mid = 0.0_f64;
    let mut exp_high = 0.0_f64;

    for track_id in target_ids {
        if locked.contains(&track_id) {
            continue;
        }
        let Some(track) = snapshot.tracks.get(&track_id) else {
            continue;
        };
        let role = infer_track_role(track, args.track_roles.as_ref());
        let (band_delta, band_kind, eq_key) =
            role_band_delta(role, raw_low_delta, raw_mid_delta, raw_high_delta);
        let gain_delta = (band_delta * 0.4).clamp(-args.max_gain_delta_db, args.max_gain_delta_db);
        let gain_delta = (gain_delta * 10.0).round() / 10.0;

        let mut actions = Vec::new();
        if gain_delta.abs() >= 0.1 {
            let new_gain =
                (track.gain_db.get() + gain_delta).clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
            let actual_delta = new_gain - track.gain_db.get();
            if actual_delta.abs() >= 0.05 {
                let gain_db = GainDb::new(new_gain)?;
                actions.push(ArrangementAction::AdjustTrackGainDb {
                    delta_db: actual_delta,
                });
                commands.push(Command::SetTrackParams {
                    track_id,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(gain_db),
                    pan: None,
                });
                match role {
                    AutoMixTrackRole::Bass | AutoMixTrackRole::Drums => {
                        exp_low += actual_delta * 0.5
                    }
                    AutoMixTrackRole::Lead
                    | AutoMixTrackRole::Vocal
                    | AutoMixTrackRole::Pad
                    | AutoMixTrackRole::Harmony => exp_mid += actual_delta * 0.5,
                    AutoMixTrackRole::Fx | AutoMixTrackRole::Other => {
                        exp_high += actual_delta * 0.5
                    }
                }
            }
        }

        if let Some((&eq_node_id, _)) = track
            .patch
            .nodes
            .iter()
            .find(|(_, node)| node.kind.as_str() == NODE_KIND_FX_PARAMETRIC_EQ)
        {
            let eq_delta = (band_delta * 0.25).clamp(-3.0, 3.0);
            let eq_delta = (eq_delta * 10.0).round() / 10.0;
            if eq_delta.abs() >= 0.2 {
                let key = ParamKey::new(eq_key)?;
                let value = ParamValue::Float(FiniteF64::new(eq_delta)?);
                actions.push(ArrangementAction::CarveSpectralBand {
                    band: band_kind,
                    gain_delta_db: eq_delta,
                });
                commands.push(Command::SetPatchNodeParam {
                    track_id,
                    node_id: eq_node_id,
                    key,
                    value,
                });
            }
        }

        if !actions.is_empty() {
            suggestions.push(ArrangementTrackSuggestion {
                track_id,
                role,
                actions,
                rationale: format!(
                    "align {:?} track {} toward reference profile {}",
                    role,
                    track_id.get(),
                    profile.source_hash
                ),
            });
        }
    }

    let proposal_id = host.allocate_proposal_id()?;
    let diff = ArrangementProposalDiff {
        proposal_id,
        base_revision,
        reference_hash: profile.source_hash.clone(),
        suggestions,
        commands: commands.clone(),
        expected_band_deltas: BandEnergyDeltas {
            low_dbfs: exp_low,
            mid_dbfs: exp_mid,
            high_dbfs: exp_high,
        },
        safety_findings: Vec::new(),
    };

    host.store_proposal(StoredProposal {
        id: proposal_id,
        kind: ProposalKind::Arrangement,
        status: ProposalStatus::Draft,
        base_revision,
        reference_hash: profile.source_hash,
        tick_range,
        commands,
        arrangement_diff: Some(diff.clone()),
        mastering_diff: None,
        preview_metrics: None,
        spectral_similarity_before: None,
        spectral_similarity_after: None,
        committed_revision: None,
    });

    Ok(json!({
        "status": ProposalStatus::Draft,
        "kind": ProposalKind::Arrangement,
        "proposal": diff,
    }))
}
