use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::automation::{AutomationLane, AutomationPoint};
use unbound_daw_core::bus::{BusError, Command};
use unbound_daw_core::id::{ClipId, NoteId, ProjectRevision, TrackId};
use unbound_daw_core::model::{MidiClip, MidiVelocity, Project, Track};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString};
use unbound_daw_core::timebase::Tick;

use crate::error::McpError;
use crate::midi_expr::dsp_map::{
    find_existing_expr_lane_id, map_cc_to_param, map_pitch_bend_to_param,
    resolve_expression_target, run_acoustic_verification,
};
use crate::midi_expr::model::{
    ClipMidiExpressionView, MAX_HUMANIZE_TIMING_TICKS, MAX_HUMANIZE_VELOCITY_DELTA,
    MIDI_EXPR_EXTRA_KEY, MidiCcPoint, MidiExprInterpolation, MidiExprKind, MidiExprLaneMeta,
    MidiPitchBendPoint, SplitMix64, collect_clip_expression_view, encode_lane_meta,
    interpolate_cc_curve, interpolate_pitch_bend_curve, validate_bend_range, validate_cc_number,
    validate_cc_points, validate_pitch_bend_points, validate_tension, write_note_humanize_meta,
};
use crate::service::McpSessionHost;
use crate::telemetry_gate::AcousticGatePolicy;
use crate::tools::ExecutionMode;
use crate::tools::telemetry::DEFAULT_SAMPLE_RATE_HZ;

#[derive(Debug, Clone)]
pub struct MidiExprReadRequest {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone)]
pub struct AcousticVerifyOptions {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: Option<u64>,
    pub end_tick: Option<u64>,
    pub max_duration_secs: Option<f64>,
    pub policy: AcousticGatePolicy,
    pub compare_preview: bool,
}

impl Default for AcousticVerifyOptions {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            seed: 0,
            start_tick: None,
            end_tick: None,
            max_duration_secs: None,
            policy: AcousticGatePolicy::default(),
            compare_preview: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WriteCcCurveRequest {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub cc: u8,
    pub points: Vec<MidiCcPoint>,
    pub interpolation: MidiExprInterpolation,
    pub tension: f64,
    pub sample_steps: Option<usize>,
    pub expected_revision: Option<ProjectRevision>,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: AcousticVerifyOptions,
}

#[derive(Debug, Clone)]
pub struct WritePitchBendRequest {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub points: Vec<MidiPitchBendPoint>,
    pub bend_range_semitones: f64,
    pub interpolation: MidiExprInterpolation,
    pub tension: f64,
    pub sample_steps: Option<usize>,
    pub expected_revision: Option<ProjectRevision>,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: AcousticVerifyOptions,
}

#[derive(Debug, Clone)]
pub struct HumanizeClipRequest {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub seed: u64,
    pub timing_range_ticks: u64,
    pub velocity_range: u8,
    pub note_ids: Option<Vec<NoteId>>,
    pub expected_revision: Option<ProjectRevision>,
    pub mode: ExecutionMode,
    pub label: NonEmptyString,
    pub verify_acoustics: bool,
    pub acoustic_options: AcousticVerifyOptions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanizeNoteDelta {
    pub note_id: NoteId,
    pub old_start_offset: u64,
    pub new_start_offset: u64,
    pub timing_delta_ticks: i64,
    pub old_velocity: u8,
    pub new_velocity: u8,
    pub velocity_delta: i16,
}

fn find_track_and_clip(
    project: &Project,
    track_id: TrackId,
    clip_id: ClipId,
) -> Result<(&Track, &MidiClip), McpError> {
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(McpError::Bus(BusError::TrackNotFound(track_id)))?;
    let clip = track
        .clips
        .get(&clip_id)
        .ok_or(McpError::Bus(BusError::ClipNotFound { track_id, clip_id }))?;
    Ok((track, clip))
}

fn check_write_preconditions(
    host: &McpSessionHost,
    track: &Track,
    expected_revision: Option<ProjectRevision>,
    mode: ExecutionMode,
) -> Result<(), McpError> {
    if mode == ExecutionMode::Commit
        && let Some(exp) = expected_revision
        && exp != host.bus().revision()
    {
        return Err(McpError::Bus(BusError::RevisionConflict(
            host.bus().build_revision_conflict(exp, &[]),
        )));
    }
    if track.freeze_state.is_frozen() {
        return Err(McpError::Bus(BusError::TrackFrozenWriteProtected {
            track_id: track.id,
        }));
    }
    Ok(())
}

pub fn execute_read_midi_expression(
    host: &McpSessionHost,
    req: MidiExprReadRequest,
) -> Result<ClipMidiExpressionView, McpError> {
    let snapshot = host.working_snapshot(req.mode);
    let (_, clip) = find_track_and_clip(&snapshot, req.track_id, req.clip_id)?;
    Ok(collect_clip_expression_view(&snapshot, req.track_id, clip))
}

pub fn execute_write_cc_curve(
    host: &mut McpSessionHost,
    req: WriteCcCurveRequest,
) -> Result<Value, McpError> {
    let cc = validate_cc_number(req.cc)?;
    let tension = validate_tension(req.tension)?;
    let curve = req.interpolation.to_automation_curve(tension)?;
    let raw_points = validate_cc_points(&req.points, None)?;
    let sampled_points =
        interpolate_cc_curve(&raw_points, req.interpolation, tension, req.sample_steps)?;

    let base = host.working_snapshot(req.mode);
    let (track, clip) = find_track_and_clip(&base, req.track_id, req.clip_id)?;
    let clip_start = clip.start.get();
    let clip_duration = clip.duration.get();
    let validated_points = validate_cc_points(&sampled_points, Some(clip_duration))?;
    check_write_preconditions(host, track, req.expected_revision, req.mode)?;

    let existing_lane_id =
        find_existing_expr_lane_id(&base, req.track_id, req.clip_id, MidiExprKind::Cc, Some(cc));
    let (target, min_v, max_v, enabled) = resolve_expression_target(
        &base,
        track,
        host.registry(),
        MidiExprKind::Cc,
        Some(cc),
        existing_lane_id,
    )?;

    let mut alloc = base.id_allocator.clone();
    let lane_id = match existing_lane_id {
        Some(id) => id,
        None => alloc
            .allocate_automation_lane()
            .map_err(|err| McpError::Bus(err.into()))?,
    };

    let mut lane_points = BTreeMap::new();
    for pt in &validated_points {
        let point_id = alloc
            .allocate_automation_point()
            .map_err(|err| McpError::Bus(err.into()))?;
        let mapped = map_cc_to_param(cc, pt.value, min_v, max_v, &target);
        let finite = FiniteF64::new(mapped)
            .map_err(|err| McpError::invalid_field("points", err.to_string()))?;
        lane_points.insert(
            point_id,
            AutomationPoint {
                id: point_id,
                tick: Tick::new(clip_start.saturating_add(pt.tick)),
                value: finite,
                curve,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let meta = MidiExprLaneMeta {
        schema_version: 1,
        track_id: req.track_id.get(),
        clip_id: req.clip_id.get(),
        kind: MidiExprKind::Cc,
        cc: Some(cc),
        bend_range_semitones: None,
        interpolation: req.interpolation,
        tension,
        cc_points: validated_points.clone(),
        pitch_bend_points: Vec::new(),
    };
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(MIDI_EXPR_EXTRA_KEY.to_string(), encode_lane_meta(&meta)?);

    let lane = AutomationLane {
        id: lane_id,
        target,
        enabled,
        points: lane_points,
        extra_fields,
    };

    let mut result = host.execute_commands(
        req.label,
        vec![Command::UpsertAutomationLane { lane }],
        req.expected_revision,
        req.mode,
    )?;

    let acoustic_verification = if req.verify_acoustics {
        Some(run_acoustic_verification(
            host,
            clip_start,
            clip_duration,
            req.mode,
            &req.acoustic_options,
        )?)
    } else {
        None
    };

    if let Some(obj) = result.as_object_mut() {
        obj.insert("track_id".to_string(), json!(req.track_id));
        obj.insert("clip_id".to_string(), json!(req.clip_id));
        obj.insert("lane_id".to_string(), json!(lane_id));
        obj.insert("cc".to_string(), json!(cc));
        obj.insert("interpolation".to_string(), json!(req.interpolation));
        obj.insert("tension".to_string(), json!(tension));
        obj.insert("dsp_mapped".to_string(), json!(enabled));
        obj.insert("point_count".to_string(), json!(validated_points.len()));
        obj.insert("points".to_string(), json!(validated_points));
        if let Some(verif) = acoustic_verification {
            obj.insert("acoustic_verification".to_string(), verif);
        }
    }
    Ok(result)
}

pub fn execute_write_pitch_bend(
    host: &mut McpSessionHost,
    req: WritePitchBendRequest,
) -> Result<Value, McpError> {
    let bend_range = validate_bend_range(req.bend_range_semitones)?;
    let tension = validate_tension(req.tension)?;
    let curve = req.interpolation.to_automation_curve(tension)?;
    let raw_points = validate_pitch_bend_points(&req.points, None)?;
    let sampled_points =
        interpolate_pitch_bend_curve(&raw_points, req.interpolation, tension, req.sample_steps)?;

    let base = host.working_snapshot(req.mode);
    let (track, clip) = find_track_and_clip(&base, req.track_id, req.clip_id)?;
    let clip_start = clip.start.get();
    let clip_duration = clip.duration.get();
    let validated_points = validate_pitch_bend_points(&sampled_points, Some(clip_duration))?;
    check_write_preconditions(host, track, req.expected_revision, req.mode)?;

    let existing_lane_id = find_existing_expr_lane_id(
        &base,
        req.track_id,
        req.clip_id,
        MidiExprKind::PitchBend,
        None,
    );
    let (target, min_v, max_v, enabled) = resolve_expression_target(
        &base,
        track,
        host.registry(),
        MidiExprKind::PitchBend,
        None,
        existing_lane_id,
    )?;

    let mut alloc = base.id_allocator.clone();
    let lane_id = match existing_lane_id {
        Some(id) => id,
        None => alloc
            .allocate_automation_lane()
            .map_err(|err| McpError::Bus(err.into()))?,
    };

    let mut lane_points = BTreeMap::new();
    for pt in &validated_points {
        let point_id = alloc
            .allocate_automation_point()
            .map_err(|err| McpError::Bus(err.into()))?;
        let mapped = map_pitch_bend_to_param(pt.value, bend_range, min_v, max_v, &target);
        let finite = FiniteF64::new(mapped)
            .map_err(|err| McpError::invalid_field("points", err.to_string()))?;
        lane_points.insert(
            point_id,
            AutomationPoint {
                id: point_id,
                tick: Tick::new(clip_start.saturating_add(pt.tick)),
                value: finite,
                curve,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let meta = MidiExprLaneMeta {
        schema_version: 1,
        track_id: req.track_id.get(),
        clip_id: req.clip_id.get(),
        kind: MidiExprKind::PitchBend,
        cc: None,
        bend_range_semitones: Some(bend_range),
        interpolation: req.interpolation,
        tension,
        cc_points: Vec::new(),
        pitch_bend_points: validated_points.clone(),
    };
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(MIDI_EXPR_EXTRA_KEY.to_string(), encode_lane_meta(&meta)?);

    let lane = AutomationLane {
        id: lane_id,
        target,
        enabled,
        points: lane_points,
        extra_fields,
    };

    let mut result = host.execute_commands(
        req.label,
        vec![Command::UpsertAutomationLane { lane }],
        req.expected_revision,
        req.mode,
    )?;

    let acoustic_verification = if req.verify_acoustics {
        Some(run_acoustic_verification(
            host,
            clip_start,
            clip_duration,
            req.mode,
            &req.acoustic_options,
        )?)
    } else {
        None
    };

    if let Some(obj) = result.as_object_mut() {
        obj.insert("track_id".to_string(), json!(req.track_id));
        obj.insert("clip_id".to_string(), json!(req.clip_id));
        obj.insert("lane_id".to_string(), json!(lane_id));
        obj.insert("bend_range_semitones".to_string(), json!(bend_range));
        obj.insert("interpolation".to_string(), json!(req.interpolation));
        obj.insert("tension".to_string(), json!(tension));
        obj.insert("dsp_mapped".to_string(), json!(enabled));
        obj.insert("point_count".to_string(), json!(validated_points.len()));
        obj.insert("points".to_string(), json!(validated_points));
        if let Some(verif) = acoustic_verification {
            obj.insert("acoustic_verification".to_string(), verif);
        }
    }
    Ok(result)
}

pub fn execute_humanize_clip(
    host: &mut McpSessionHost,
    req: HumanizeClipRequest,
) -> Result<Value, McpError> {
    if req.timing_range_ticks > MAX_HUMANIZE_TIMING_TICKS {
        return Err(McpError::invalid_field(
            "timing_range_ticks",
            format!("timing_range_ticks must be in 0..={MAX_HUMANIZE_TIMING_TICKS}"),
        ));
    }
    if req.velocity_range > MAX_HUMANIZE_VELOCITY_DELTA {
        return Err(McpError::invalid_field(
            "velocity_range",
            format!("velocity_range must be in 0..={MAX_HUMANIZE_VELOCITY_DELTA}"),
        ));
    }
    if req.timing_range_ticks == 0 && req.velocity_range == 0 {
        return Err(McpError::invalid_params(
            "at least one of timing_range_ticks or velocity_range must be greater than zero",
        ));
    }

    let base = host.working_snapshot(req.mode);
    let (track, clip) = find_track_and_clip(&base, req.track_id, req.clip_id)?;
    let clip_start = clip.start.get();
    let clip_duration = clip.duration.get();
    check_write_preconditions(host, track, req.expected_revision, req.mode)?;

    let filter: Option<BTreeSet<NoteId>> = match req.note_ids {
        Some(ids) => {
            if ids.is_empty() {
                return Err(McpError::invalid_field(
                    "note_ids",
                    "note_ids must contain at least one note_id when specified",
                ));
            }
            for &id in &ids {
                if !clip.notes.contains_key(&id) {
                    return Err(McpError::Bus(BusError::NoteNotFound {
                        track_id: req.track_id,
                        clip_id: req.clip_id,
                        note_id: id,
                    }));
                }
            }
            Some(ids.into_iter().collect())
        }
        None => None,
    };

    if clip.notes.is_empty() {
        return Err(McpError::invalid_params(
            "cannot humanize a MIDI clip with no notes",
        ));
    }

    let mut commands = Vec::new();
    let mut deltas = Vec::new();

    for (&note_id, note) in &clip.notes {
        if let Some(allowed) = &filter
            && !allowed.contains(&note_id)
        {
            continue;
        }
        let mixed_seed = req.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ req.track_id.get().wrapping_mul(0xbf58_476d_1ce4_e5b9)
            ^ req.clip_id.get().wrapping_mul(0x94d0_49bb_1331_11eb)
            ^ note_id.get();
        let mut rng = SplitMix64::new(mixed_seed);

        let raw_timing_delta = rng.next_signed_range(req.timing_range_ticks as i64);
        let raw_vel_delta = rng.next_signed_range(i64::from(req.velocity_range));

        let max_start = clip_duration.saturating_sub(note.duration.get());
        let old_start = note.start_offset.get();
        let new_start = ((old_start as i64) + raw_timing_delta).clamp(0, max_start as i64) as u64;
        let applied_timing_delta = (new_start as i64) - (old_start as i64);

        let old_vel = note.velocity.get();
        let new_vel = (i64::from(old_vel) + raw_vel_delta).clamp(1, 127) as u8;
        let applied_vel_delta = i16::from(new_vel) - i16::from(old_vel);

        let mut updated = note.clone();
        updated.start_offset = Tick::new(new_start);
        updated.velocity = MidiVelocity::new(new_vel)
            .map_err(|err| McpError::invalid_field("velocity_range", err.to_string()))?;
        write_note_humanize_meta(
            &mut updated.extra_fields,
            applied_timing_delta,
            applied_vel_delta,
            req.seed,
        );

        deltas.push(HumanizeNoteDelta {
            note_id,
            old_start_offset: old_start,
            new_start_offset: new_start,
            timing_delta_ticks: applied_timing_delta,
            old_velocity: old_vel,
            new_velocity: new_vel,
            velocity_delta: applied_vel_delta,
        });
        commands.push(Command::UpdateMidiNote {
            track_id: req.track_id,
            clip_id: req.clip_id,
            note: updated,
        });
    }

    let mut result = host.execute_commands(req.label, commands, req.expected_revision, req.mode)?;

    let acoustic_verification = if req.verify_acoustics {
        Some(run_acoustic_verification(
            host,
            clip_start,
            clip_duration,
            req.mode,
            &req.acoustic_options,
        )?)
    } else {
        None
    };

    if let Some(obj) = result.as_object_mut() {
        obj.insert("track_id".to_string(), json!(req.track_id));
        obj.insert("clip_id".to_string(), json!(req.clip_id));
        obj.insert("seed".to_string(), json!(req.seed));
        obj.insert(
            "timing_range_ticks".to_string(),
            json!(req.timing_range_ticks),
        );
        obj.insert("velocity_range".to_string(), json!(req.velocity_range));
        obj.insert("humanized_note_count".to_string(), json!(deltas.len()));
        obj.insert("note_deltas".to_string(), json!(deltas));
        if let Some(verif) = acoustic_verification {
            obj.insert("acoustic_verification".to_string(), verif);
        }
    }
    Ok(result)
}

pub fn execute_verify_acoustics(
    host: &mut McpSessionHost,
    track_id: TrackId,
    clip_id: ClipId,
    mode: ExecutionMode,
    options: &AcousticVerifyOptions,
) -> Result<Value, McpError> {
    let snapshot = host.working_snapshot(mode);
    let (_, clip) = find_track_and_clip(&snapshot, track_id, clip_id)?;
    let clip_start = clip.start.get();
    let clip_duration = clip.duration.get();
    let mut payload = run_acoustic_verification(host, clip_start, clip_duration, mode, options)?;
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("track_id".to_string(), json!(track_id));
        obj.insert("clip_id".to_string(), json!(clip_id));
    }
    Ok(payload)
}
