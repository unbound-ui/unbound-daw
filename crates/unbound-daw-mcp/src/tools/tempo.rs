use serde::Deserialize;
use serde_json::{Value, json};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{AudioClipId, ProjectRevision, TrackId};
use unbound_daw_core::model::ModelError;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli, TempoMap};
use unbound_daw_core::tempo_ops::{
    TempoMapWriteDiff, TempoMapWriteSummary, TempoWriteOp, TimeSignatureWriteOp, validate_write_bpm,
};
use unbound_daw_core::timebase::{BpmMilli, Tick};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::tools::{ExecutionMode, parse_args};

const MAX_QUERY_TICKS: usize = 64;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TempoMapGetArgs {
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    query_ticks: Option<Vec<u64>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TempoMapSetPointsArgs {
    ops: Vec<TempoWriteOp>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct TimeSignatureSetPointsArgs {
    ops: Vec<TimeSignatureWriteOp>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipSetStretchModeArgs {
    track_id: TrackId,
    clip_id: AudioClipId,
    stretch_mode: AudioStretchMode,
    #[serde(default)]
    stretch_ratio_milli: Option<u32>,
    #[serde(default)]
    source_bpm_milli: Option<u32>,
    #[serde(default)]
    mode: ExecutionMode,
    #[serde(default)]
    expected_revision: Option<ProjectRevision>,
    #[serde(default)]
    label: Option<String>,
}

fn serialize_tempo_points(map: &TempoMap) -> Vec<Value> {
    map.tempo_points
        .iter()
        .map(|point| {
            json!({
                "tick": point.tick.get(),
                "bpm_milli": point.bpm_milli.get(),
                "bpm": f64::from(point.bpm_milli.get()) / 1_000.0,
                "curve": point.curve,
            })
        })
        .collect()
}

fn serialize_time_signature_points(map: &TempoMap) -> Vec<Value> {
    map.time_signature_points
        .iter()
        .map(|point| {
            let bbt = map.tick_to_bar_beat_tick(point.tick);
            json!({
                "tick": point.tick.get(),
                "bar": bbt.bar,
                "numerator": point.time_signature.numerator(),
                "beat_unit": point.time_signature.beat_unit(),
            })
        })
        .collect()
}

fn parse_optional_label(raw: Option<String>, fallback: &str) -> Result<NonEmptyString, McpError> {
    let text = raw.unwrap_or_else(|| fallback.to_string());
    NonEmptyString::new(text).map_err(|err| McpError::invalid_field("label", err.to_string()))
}

pub fn tempo_map_get(host: &mut McpSessionHost, arguments: Value) -> Result<Value, McpError> {
    let args: TempoMapGetArgs = parse_args(arguments)?;
    if let Some(ref ticks) = args.query_ticks
        && ticks.len() > MAX_QUERY_TICKS
    {
        return Err(McpError::invalid_field(
            "query_ticks",
            format!("query_ticks supports at most {MAX_QUERY_TICKS} entries"),
        ));
    }

    let snapshot = host.working_snapshot(args.mode);
    let tempo_map = snapshot.effective_tempo_map();
    let tempo_points = serialize_tempo_points(&tempo_map);
    let time_signature_points = serialize_time_signature_points(&tempo_map);

    let queries = args.query_ticks.map(|ticks| {
        ticks
            .into_iter()
            .map(|raw_tick| {
                let tick = Tick::new(raw_tick);
                let ts = tempo_map.time_signature_at(tick);
                let bbt = tempo_map.tick_to_bar_beat_tick(tick);
                json!({
                    "tick": raw_tick,
                    "bpm": tempo_map.bpm_at(tick),
                    "time_signature": {
                        "numerator": ts.numerator(),
                        "beat_unit": ts.beat_unit(),
                    },
                    "bar_beat_tick": bbt,
                    "seconds": tempo_map.tick_to_seconds(tick),
                })
            })
            .collect::<Vec<Value>>()
    });

    let mut payload = json!({
        "revision": snapshot.revision,
        "mode": args.mode,
        "is_constant": tempo_map.is_constant(),
        "tempo_points": tempo_points,
        "time_signature_points": time_signature_points,
    });
    if let Some(items) = queries
        && let Some(obj) = payload.as_object_mut()
    {
        obj.insert("queries".to_string(), Value::Array(items));
    }
    Ok(payload)
}

pub fn tempo_map_set_points(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: TempoMapSetPointsArgs = parse_args(arguments)?;
    if args.ops.is_empty() {
        return Err(McpError::invalid_field("ops", "ops must not be empty"));
    }
    let label = parse_optional_label(args.label, "Update tempo map points")?;
    let before = host.working_snapshot(args.mode);
    let mut exec_result = host.execute_commands(
        label,
        vec![Command::ApplyTempoWriteOps { ops: args.ops }],
        args.expected_revision,
        args.mode,
    )?;
    let after = host.working_snapshot(args.mode);
    let after_map = after.effective_tempo_map();
    let tempo_diff = TempoMapWriteDiff::compute(before.effective_tempo_map(), after_map.clone());
    let summary = TempoMapWriteSummary::from_project(&after);

    if let Some(obj) = exec_result.as_object_mut() {
        obj.insert(
            "tempo_diff".to_string(),
            serde_json::to_value(&tempo_diff).map_err(McpError::Serde)?,
        );
        obj.insert(
            "summary".to_string(),
            serde_json::to_value(summary).map_err(McpError::Serde)?,
        );
        obj.insert(
            "tempo_points".to_string(),
            Value::Array(serialize_tempo_points(&after_map)),
        );
        obj.insert(
            "time_signature_points".to_string(),
            Value::Array(serialize_time_signature_points(&after_map)),
        );
    }
    Ok(exec_result)
}

pub fn time_signature_set_points(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: TimeSignatureSetPointsArgs = parse_args(arguments)?;
    if args.ops.is_empty() {
        return Err(McpError::invalid_field("ops", "ops must not be empty"));
    }
    let label = parse_optional_label(args.label, "Update time signature points")?;
    let before = host.working_snapshot(args.mode);
    let mut exec_result = host.execute_commands(
        label,
        vec![Command::ApplyTimeSignatureWriteOps { ops: args.ops }],
        args.expected_revision,
        args.mode,
    )?;
    let after = host.working_snapshot(args.mode);
    let after_map = after.effective_tempo_map();
    let tempo_diff = TempoMapWriteDiff::compute(before.effective_tempo_map(), after_map.clone());
    let summary = TempoMapWriteSummary::from_project(&after);

    if let Some(obj) = exec_result.as_object_mut() {
        obj.insert(
            "tempo_diff".to_string(),
            serde_json::to_value(&tempo_diff).map_err(McpError::Serde)?,
        );
        obj.insert(
            "summary".to_string(),
            serde_json::to_value(summary).map_err(McpError::Serde)?,
        );
        obj.insert(
            "tempo_points".to_string(),
            Value::Array(serialize_tempo_points(&after_map)),
        );
        obj.insert(
            "time_signature_points".to_string(),
            Value::Array(serialize_time_signature_points(&after_map)),
        );
    }
    Ok(exec_result)
}

pub fn clip_set_stretch_mode(
    host: &mut McpSessionHost,
    arguments: Value,
) -> Result<Value, McpError> {
    let args: ClipSetStretchModeArgs = parse_args(arguments)?;
    let stretch_ratio_milli = match args.stretch_ratio_milli {
        Some(raw) => Some(StretchRatioMilli::new(raw).map_err(ModelError::TempoMap)?),
        None => None,
    };
    let source_bpm_milli = match args.source_bpm_milli {
        Some(raw) => {
            let bpm = BpmMilli::new(raw).map_err(ModelError::Timebase)?;
            validate_write_bpm(bpm)
                .map_err(|err| McpError::Bus(unbound_daw_core::bus::BusError::TempoWrite(err)))?;
            Some(bpm)
        }
        None => None,
    };
    let label = parse_optional_label(
        args.label,
        &format!(
            "Set stretch mode on track {} clip {}",
            args.track_id.get(),
            args.clip_id.get()
        ),
    )?;

    let mut exec_result = host.execute_commands(
        label,
        vec![Command::SetAudioClipStretchMode {
            track_id: args.track_id,
            clip_id: args.clip_id,
            stretch_mode: args.stretch_mode,
            stretch_ratio_milli,
            source_bpm_milli,
        }],
        args.expected_revision,
        args.mode,
    )?;

    let after = host.working_snapshot(args.mode);
    if let Some(clip) = after
        .tracks
        .get(&args.track_id)
        .and_then(|track| track.audio_clips.get(&args.clip_id))
        && let Some(obj) = exec_result.as_object_mut()
    {
        obj.insert(
            "clip".to_string(),
            json!({
                "track_id": args.track_id.get(),
                "clip_id": clip.id.get(),
                "stretch_mode": clip.stretch_mode,
                "stretch_ratio_milli": clip.stretch_ratio_milli.get(),
                "source_bpm_milli": clip.source_bpm_milli.map(|b| b.get()),
            }),
        );
    }

    Ok(exec_result)
}
