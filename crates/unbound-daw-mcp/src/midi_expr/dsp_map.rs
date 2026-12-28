use serde_json::{Value, json};
use unbound_daw_core::automation::AutomationTarget;
use unbound_daw_core::id::{AutomationLaneId, ClipId, TrackId};
use unbound_daw_core::model::{MAX_TRACK_PAN, MIN_TRACK_PAN, Project, Track};
use unbound_daw_core::patch::{NodeRegistry, ParamKey, ParamSpec};
use unbound_daw_core::timebase::{SampleRate, Tick, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, RenderSeed};

use crate::error::McpError;
use crate::midi_expr::model::{
    MIDI_CC_VALUE_MAX, MIDI_PITCH_BEND_MAX, MidiExprKind, parse_lane_meta,
};
use crate::midi_expr::ops::AcousticVerifyOptions;
use crate::service::McpSessionHost;
use crate::telemetry_gate::{
    DEFAULT_MAX_RENDER_DURATION_SECS, DetailedAcousticReport, ExportAcousticSummary,
};
use crate::tools::ExecutionMode;
use crate::tools::telemetry::RenderTarget;

pub(crate) fn find_existing_expr_lane_id(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
    kind: MidiExprKind,
    cc: Option<u8>,
) -> Option<AutomationLaneId> {
    project
        .automation_lanes
        .iter()
        .find_map(|(&lane_id, lane)| {
            let meta = parse_lane_meta(lane)?;
            if meta.track_id == track_id.get()
                && meta.clip_id == clip_id.get()
                && meta.kind == kind
                && meta.cc == cc
            {
                Some(lane_id)
            } else {
                None
            }
        })
}

fn is_target_available(
    project: &Project,
    target: &AutomationTarget,
    reuse_lane_id: Option<AutomationLaneId>,
) -> bool {
    !project
        .automation_lanes
        .iter()
        .any(|(&id, lane)| lane.enabled && Some(id) != reuse_lane_id && &lane.target == target)
}

fn candidate_param_keys(kind: MidiExprKind, cc: Option<u8>) -> &'static [&'static str] {
    match kind {
        MidiExprKind::PitchBend => &["detune_cents", "glide_ms", "cutoff_hz", "gain", "gain_db"],
        MidiExprKind::Cc => match cc.unwrap_or(1) {
            7 | 11 => &["gain_db", "gain", "sustain", "cutoff_hz"],
            64 => &["release_ms", "sustain", "decay_ms", "gain_db"],
            74 => &["cutoff_hz", "filter_cutoff_hz", "resonance", "gain_db"],
            1 => &[
                "detune_cents",
                "cutoff_hz",
                "resonance",
                "sustain",
                "gain_db",
            ],
            _ => &["cutoff_hz", "detune_cents", "sustain", "gain", "gain_db"],
        },
    }
}

pub(crate) fn resolve_expression_target(
    project: &Project,
    track: &Track,
    registry: &DspNodeRegistry,
    kind: MidiExprKind,
    cc: Option<u8>,
    reuse_lane_id: Option<AutomationLaneId>,
) -> Result<(AutomationTarget, f64, f64, bool), McpError> {
    if kind == MidiExprKind::Cc && cc == Some(10) {
        let pan_target = AutomationTarget::TrackPan { track_id: track.id };
        if is_target_available(project, &pan_target, reuse_lane_id) {
            return Ok((pan_target, MIN_TRACK_PAN, MAX_TRACK_PAN, true));
        }
    }

    let mut fallback: Option<(AutomationTarget, f64, f64)> = None;
    let preferred_keys = candidate_param_keys(kind, cc);

    for preferred in preferred_keys {
        for (&node_id, node) in &track.patch.nodes {
            let Some(spec) = NodeRegistry::lookup(registry, &node.kind) else {
                continue;
            };
            let Ok(param_key) = ParamKey::new(*preferred) else {
                continue;
            };
            let Some(ParamSpec::Float { min, max, .. }) = spec.params.get(&param_key) else {
                continue;
            };
            let target = AutomationTarget::TrackNodeParam {
                track_id: track.id,
                node_id,
                param_key,
            };
            if fallback.is_none() {
                fallback = Some((target.clone(), min.get(), max.get()));
            }
            if is_target_available(project, &target, reuse_lane_id) {
                return Ok((target, min.get(), max.get(), true));
            }
        }
    }

    for (&node_id, node) in &track.patch.nodes {
        let Some(spec) = NodeRegistry::lookup(registry, &node.kind) else {
            continue;
        };
        for (param_key, param_spec) in &spec.params {
            let ParamSpec::Float { min, max, .. } = param_spec else {
                continue;
            };
            let target = AutomationTarget::TrackNodeParam {
                track_id: track.id,
                node_id,
                param_key: param_key.clone(),
            };
            if fallback.is_none() {
                fallback = Some((target.clone(), min.get(), max.get()));
            }
            if is_target_available(project, &target, reuse_lane_id) {
                return Ok((target, min.get(), max.get(), true));
            }
        }
    }

    if let Some((target, min_v, max_v)) = fallback {
        return Ok((target, min_v, max_v, false));
    }

    Ok((
        AutomationTarget::TrackPan { track_id: track.id },
        MIN_TRACK_PAN,
        MAX_TRACK_PAN,
        false,
    ))
}

pub(crate) fn map_cc_to_param(
    cc: u8,
    value: u8,
    min_v: f64,
    max_v: f64,
    target: &AutomationTarget,
) -> f64 {
    let norm = f64::from(value) / f64::from(MIDI_CC_VALUE_MAX);
    if matches!(
        target,
        AutomationTarget::TrackNodeParam { param_key, .. } if param_key.as_str() == "gain_db"
    ) && (cc == 7 || cc == 11)
    {
        let db = -24.0 + norm * 24.0;
        return db.clamp(min_v, max_v);
    }
    (min_v + norm * (max_v - min_v)).clamp(min_v, max_v)
}

pub(crate) fn map_pitch_bend_to_param(
    value: i16,
    bend_range_semitones: f64,
    min_v: f64,
    max_v: f64,
    target: &AutomationTarget,
) -> f64 {
    let norm = (f64::from(value) / f64::from(MIDI_PITCH_BEND_MAX)).clamp(-1.0, 1.0);
    if matches!(
        target,
        AutomationTarget::TrackNodeParam { param_key, .. } if param_key.as_str() == "detune_cents"
    ) {
        return (norm * bend_range_semitones * 100.0).clamp(min_v, max_v);
    }
    let unit = (norm + 1.0) * 0.5;
    (min_v + unit * (max_v - min_v)).clamp(min_v, max_v)
}

fn dynamic_range_db(report: &DetailedAcousticReport) -> f64 {
    report
        .acoustic_features
        .as_ref()
        .map(|f| f.envelope_profile.crest_factor_db)
        .unwrap_or_else(|| (report.core.peak_dbfs - report.core.rms_dbfs).max(0.0))
}

pub(crate) fn run_acoustic_verification(
    host: &mut McpSessionHost,
    clip_start: u64,
    clip_duration: u64,
    mode: ExecutionMode,
    options: &AcousticVerifyOptions,
) -> Result<Value, McpError> {
    options.policy.validate()?;
    let sample_rate = SampleRate::new(options.sample_rate_hz)
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid sample_rate_hz: {err}")))?;
    let start_tick = options.start_tick.unwrap_or(clip_start);
    let end_tick = options
        .end_tick
        .unwrap_or_else(|| clip_start.saturating_add(clip_duration));
    let tick_range = TickRange::new(Tick::new(start_tick), Tick::new(end_tick))
        .map_err(|err| McpError::TelemetryInvalid(format!("invalid tick range: {err}")))?;
    let max_secs = options
        .max_duration_secs
        .unwrap_or(DEFAULT_MAX_RENDER_DURATION_SECS);
    if !max_secs.is_finite() || max_secs <= 0.0 {
        return Err(McpError::TelemetryInvalid(
            "max_duration_secs must be finite and greater than zero".to_string(),
        ));
    }

    if options.compare_preview && host.active_preview().is_some() {
        let comparison = host.compare_preview_acoustics(
            sample_rate,
            RenderSeed::new(options.seed),
            tick_range,
            max_secs,
            &options.policy,
        )?;
        let baseline_dynamic_range_db = dynamic_range_db(&comparison.baseline_a);
        let candidate_dynamic_range_db = dynamic_range_db(&comparison.candidate_b);
        return Ok(json!({
            "kind": "preview_ab_comparison",
            "baseline_dynamic_range_db": baseline_dynamic_range_db,
            "candidate_dynamic_range_db": candidate_dynamic_range_db,
            "dynamic_range_delta_db": candidate_dynamic_range_db - baseline_dynamic_range_db,
            "comparison": comparison,
        }));
    }

    let target = match mode {
        ExecutionMode::Commit => RenderTarget::Current,
        ExecutionMode::Preview => {
            if host.active_preview().is_some() {
                RenderTarget::PreviewB
            } else {
                RenderTarget::Current
            }
        }
    };
    let outcome = host.render_telemetry(
        target,
        sample_rate,
        RenderSeed::new(options.seed),
        tick_range,
        max_secs,
        &options.policy,
    )?;
    let dyn_range = dynamic_range_db(&outcome.report);
    let export_summary =
        ExportAcousticSummary::from_detailed_report(&outcome.report, &outcome.verdict);
    Ok(json!({
        "kind": "single_render",
        "target": outcome.target,
        "dynamic_range_db": dyn_range,
        "integrated_lufs": outcome.report.integrated_lufs,
        "true_peak_dbtp": outcome.report.true_peak_dbtp,
        "verdict": outcome.verdict,
        "export_summary": export_summary,
        "outcome": outcome,
    }))
}
