use std::collections::BTreeMap;

use crate::arranger_track::{
    ArrangerSection, ArrangerSectionId, ArrangerSectionKind, ArrangerTrackDocument,
    store_arranger_track,
};
use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::folder_vca::{
    FolderMember, ProjectFolderVcaState, TrackFolder, TrackFolderId, store_project_folder_vca,
};
use crate::id::TrackId;
use crate::midi_record::TrackRecordArm;
use crate::model::{
    BusTarget, GainDb, MAX_TRACK_COLOR_INDEX, MAX_TRACK_GAIN_DB, MAX_TRACK_PAN, MIN_TRACK_GAIN_DB,
    MIN_TRACK_PAN, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{FiniteF64, NonEmptyString, PatchGraph, PatchNode};
use crate::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{
    BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, Tick, TickDuration, TimeSignature,
    Timebase,
};

use super::types::{
    DAWPROJECT_FORMAT_VERSION, DawprojectImportOptions, DawprojectImportOutput, InterchangeCounts,
    InterchangeDiagnostic, InterchangeDirection, InterchangeError, InterchangeFormat,
    InterchangeReport, TrackInterchangeSummary, hex_to_color_index,
};
use super::xml::{XmlElement, parse_xml};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoundParamKind {
    Volume,
    Pan,
}

struct ImportContext {
    project: Project,
    folder_state: ProjectFolderVcaState,
    track_id_map: BTreeMap<String, TrackId>,
    param_map: BTreeMap<String, (TrackId, BoundParamKind)>,
    track_summaries: BTreeMap<TrackId, TrackInterchangeSummary>,
    counts: InterchangeCounts,
    diagnostics: Vec<InterchangeDiagnostic>,
    total_automation_points: usize,
}

pub(crate) fn import_project_from_xml(
    project_xml: &str,
    metadata_xml: Option<&str>,
    options: &DawprojectImportOptions,
    format: InterchangeFormat,
) -> Result<DawprojectImportOutput, InterchangeError> {
    options.limits.validate()?;
    let root = parse_xml(project_xml, &options.limits)?;
    if root.name != "Project" {
        return Err(InterchangeError::InvalidProjectStructure {
            reason: format!("根节点必须为 <Project>，实际为 <{}>", root.name),
        });
    }

    let format_version = root
        .attr("version")
        .unwrap_or(DAWPROJECT_FORMAT_VERSION)
        .trim()
        .to_owned();
    let major = format_version.split('.').next().unwrap_or("");
    if major != "1" {
        return Err(InterchangeError::UnsupportedFormatVersion {
            version: format_version,
        });
    }

    let project_title = metadata_xml
        .and_then(|meta| extract_metadata_title(meta, options).ok().flatten())
        .or_else(|| {
            root.attr("name")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| options.fallback_project_name.clone());
    let project_name = NonEmptyString::new(project_title).unwrap_or_else(|_| {
        match NonEmptyString::new("导入工程") {
            Ok(name) => name,
            Err(_) => unreachable!(),
        }
    });

    let mut diagnostics = Vec::new();
    let timebase = parse_transport(root.child("Transport"), &mut diagnostics)?;
    let project = Project::new(project_name.clone(), timebase);

    let mut ctx = ImportContext {
        project,
        folder_state: ProjectFolderVcaState::default(),
        track_id_map: BTreeMap::new(),
        param_map: BTreeMap::new(),
        track_summaries: BTreeMap::new(),
        counts: InterchangeCounts::default(),
        diagnostics,
        total_automation_points: 0,
    };

    if let Some(structure) = root.child("Structure") {
        for child in &structure.children {
            if child.name == "Track" {
                parse_structure_track(child, None, None, options, &mut ctx)?;
            } else {
                ctx.diagnostics.push(InterchangeDiagnostic::info(
                    "import.unknown_structure_element",
                    None,
                    format!("结构区包含未识别元素 <{}>，已安全忽略", child.name),
                ));
            }
        }
    }

    if let Some(arrangement) = root.child("Arrangement") {
        parse_arrangement(arrangement, options, &mut ctx)?;
    } else {
        ctx.counts.tempo_points = 1;
        ctx.counts.time_signature_points = 1;
    }

    if !ctx.folder_state.is_empty() {
        store_project_folder_vca(&mut ctx.project, &ctx.folder_state)?;
    }

    let report = InterchangeReport::finalize(
        InterchangeDirection::Import,
        format,
        format_version,
        project_name.as_str().to_owned(),
        ctx.counts,
        ctx.track_summaries.into_values().collect(),
        ctx.diagnostics,
    );

    Ok(DawprojectImportOutput {
        project: ctx.project,
        report,
    })
}

fn extract_metadata_title(
    metadata_xml: &str,
    options: &DawprojectImportOptions,
) -> Result<Option<String>, InterchangeError> {
    let root = parse_xml(metadata_xml, &options.limits)?;
    if root.name != "MetaData" {
        return Ok(None);
    }
    let title = root
        .child("Title")
        .map(|el| el.text.trim().to_owned())
        .filter(|s| !s.is_empty());
    Ok(title)
}

fn parse_transport(
    transport: Option<&XmlElement>,
    diagnostics: &mut Vec<InterchangeDiagnostic>,
) -> Result<Timebase, InterchangeError> {
    let mut bpm_milli = BpmMilli::new(120_000)?;
    let mut time_sig = TimeSignature::new(4, BeatUnit::Quarter)?;

    let Some(el) = transport else {
        diagnostics.push(InterchangeDiagnostic::warning(
            "import.missing_transport",
            None,
            "缺少 Transport 节拍信息，已回退至 120 BPM 与 4/4 拍",
        ));
        return Ok(Timebase::new(bpm_milli, time_sig));
    };

    if let Some(tempo_el) = el.child("Tempo")
        && let Some(raw_val) = tempo_el.attr("value")
    {
        if let Some(parsed) = parse_finite_f64(raw_val) {
            let clamped_milli = clamp_bpm_to_milli(parsed, diagnostics);
            bpm_milli = BpmMilli::new(clamped_milli)?;
        } else {
            diagnostics.push(InterchangeDiagnostic::warning(
                "import.invalid_tempo",
                None,
                format!("Transport 速度值「{raw_val}」无效，已回退至 120 BPM"),
            ));
        }
    }

    if let Some(ts_el) = el.child("TimeSignature") {
        let num = ts_el
            .attr("numerator")
            .and_then(|s| s.trim().parse::<u8>().ok());
        let den = ts_el
            .attr("denominator")
            .and_then(|s| s.trim().parse::<u8>().ok());
        match (num, den.and_then(BeatUnit::from_denominator)) {
            (Some(n), Some(unit)) if n > 0 => {
                time_sig = TimeSignature::new(n, unit)?;
            }
            _ => {
                diagnostics.push(InterchangeDiagnostic::warning(
                    "import.invalid_time_signature",
                    None,
                    "Transport 拍号无效或不受支持，已回退至 4/4 拍",
                ));
            }
        }
    }

    Ok(Timebase::new(bpm_milli, time_sig))
}

fn parse_structure_track(
    el: &XmlElement,
    parent_folder_id: Option<TrackFolderId>,
    parent_folder_name: Option<&str>,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let channel = el.child("Channel");
    let role = channel.and_then(|ch| ch.attr("role")).unwrap_or("regular");
    if role == "master" {
        return Ok(());
    }

    let child_tracks: Vec<&XmlElement> = el.children_named("Track").collect();
    let content_type = el.attr("contentType").unwrap_or("notes");
    let is_folder = content_type == "tracks" || !child_tracks.is_empty();

    let raw_name = el.attr("name").unwrap_or("").trim();
    let color_index = el
        .attr("color")
        .and_then(hex_to_color_index)
        .unwrap_or_else(|| (ctx.counts.tracks % (usize::from(MAX_TRACK_COLOR_INDEX) + 1)) as u8);

    if is_folder {
        let folder_id = ctx.folder_state.allocate_folder_id()?;
        let folder_name = non_empty_or_fallback(raw_name, &format!("文件夹 {}", folder_id.get()))?;
        let folder_name_str = folder_name.as_str().to_owned();
        let folder = TrackFolder {
            id: folder_id,
            name: folder_name,
            color_index,
            collapsed: false,
            parent_folder_id,
            members: Vec::new(),
            extra_fields: BTreeMap::new(),
        };
        ctx.folder_state.folders.insert(folder_id, folder);
        if let Some(pid) = parent_folder_id
            && let Some(parent) = ctx.folder_state.folders.get_mut(&pid)
        {
            parent.members.push(FolderMember::Folder(folder_id));
        }
        ctx.counts.folders += 1;

        for child_track in child_tracks {
            parse_structure_track(
                child_track,
                Some(folder_id),
                Some(&folder_name_str),
                options,
                ctx,
            )?;
        }
        return Ok(());
    }

    if ctx.counts.tracks >= options.limits.max_tracks {
        return Err(InterchangeError::LimitExceeded {
            kind: "轨道",
            actual: ctx.counts.tracks + 1,
            limit: options.limits.max_tracks,
        });
    }

    let track_id = ctx.project.id_allocator.allocate_track()?;
    let node_id = ctx.project.id_allocator.allocate_patch_node()?;
    let track_name = non_empty_or_fallback(raw_name, &format!("轨道 {}", track_id.get()))?;
    let track_name_str = track_name.as_str().to_owned();

    let mut mute = false;
    let mut solo = false;
    let mut gain_db = GainDb::new(0.0)?;
    let mut pan = Pan::new(0.0)?;
    let mut degraded = Vec::new();

    if let Some(ch) = channel {
        if let Some(m) = ch.attr("mute").and_then(parse_bool) {
            mute = m;
        }
        if let Some(m_el) = ch.child("Mute")
            && let Some(m) = m_el.attr("value").and_then(parse_bool)
        {
            mute = m;
        }
        if let Some(s) = ch.attr("solo").and_then(parse_bool) {
            solo = s;
        }
        if let Some(s_el) = ch.child("Solo")
            && let Some(s) = s_el.attr("value").and_then(parse_bool)
        {
            solo = s;
        }

        if let Some(vol_el) = ch.child("Volume") {
            if let Some(vol_id) = vol_el.attr("id") {
                ctx.param_map
                    .insert(vol_id.to_owned(), (track_id, BoundParamKind::Volume));
            }
            if let Some(raw_val) = vol_el.attr("value")
                && let Some(parsed) = parse_finite_f64(raw_val)
            {
                let unit = vol_el.attr("unit").unwrap_or("linear");
                let db = parse_volume_to_db(parsed, unit, &track_name_str, &mut ctx.diagnostics);
                gain_db = GainDb::new(db)?;
            }
        }

        if let Some(pan_el) = ch.child("Pan") {
            if let Some(pan_id) = pan_el.attr("id") {
                ctx.param_map
                    .insert(pan_id.to_owned(), (track_id, BoundParamKind::Pan));
            }
            if let Some(raw_val) = pan_el.attr("value")
                && let Some(parsed) = parse_finite_f64(raw_val)
            {
                let unit = pan_el.attr("unit").unwrap_or("normalized");
                let p = parse_pan_value(parsed, unit, &track_name_str, &mut ctx.diagnostics);
                pan = Pan::new(p)?;
            }
        }

        if ch.child("Devices").is_some() {
            degraded.push("第三方插件或设备链已跳过".to_owned());
            ctx.diagnostics.push(InterchangeDiagnostic::warning(
                "import.devices_skipped",
                Some(track_name_str.clone()),
                format!(
                    "轨道「{track_name_str}」包含跨宿主插件或设备链，已跳过并保留默认合成器与音符数据"
                ),
            ));
        }
        if ch.child("Sends").is_some() {
            degraded.push("发送路由已跳过".to_owned());
            ctx.diagnostics.push(InterchangeDiagnostic::warning(
                "import.sends_skipped",
                Some(track_name_str.clone()),
                format!("轨道「{track_name_str}」包含发送路由，跨宿主基础互换已跳过"),
            ));
        }
    }

    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind: options.default_instrument_kind.clone(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });

    let track = Track {
        id: track_id,
        name: track_name,
        mute,
        solo,
        gain_db,
        pan,
        color_index,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch,
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    };

    ctx.project.tracks.insert(track_id, track);
    if let Some(ext_id) = el.attr("id") {
        ctx.track_id_map.insert(ext_id.to_owned(), track_id);
    }
    if let Some(pid) = parent_folder_id
        && let Some(parent) = ctx.folder_state.folders.get_mut(&pid)
    {
        parent.members.push(FolderMember::Track(track_id));
    }

    ctx.counts.tracks += 1;
    ctx.track_summaries.insert(
        track_id,
        TrackInterchangeSummary {
            track_name: track_name_str,
            parent_folder_name: parent_folder_name.map(ToOwned::to_owned),
            clip_count: 0,
            note_count: 0,
            automation_lane_count: 0,
            degraded_features: degraded,
        },
    );

    Ok(())
}

fn parse_arrangement(
    arrangement: &XmlElement,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    parse_tempo_and_timesig_automation(arrangement, ctx)?;
    if let Some(markers_el) = arrangement.child("Markers") {
        parse_markers(markers_el, options, ctx)?;
    }
    if let Some(lanes_el) = arrangement.child("Lanes") {
        parse_lanes_recursive(lanes_el, None, options, ctx)?;
    }
    Ok(())
}

fn parse_tempo_and_timesig_automation(
    arrangement: &XmlElement,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let mut tempo_by_tick = BTreeMap::<u64, TempoPoint>::new();
    tempo_by_tick.insert(
        0,
        TempoPoint {
            tick: Tick::ZERO,
            bpm_milli: ctx.project.timebase.bpm_milli(),
            curve: TempoCurve::Step,
        },
    );

    if let Some(tempo_auto) = arrangement.child("TempoAutomation") {
        for point in tempo_auto.children_named("RealPoint") {
            let Some(beats) = point.attr("time").and_then(parse_finite_f64) else {
                continue;
            };
            let Some(tick_val) = beats_to_ticks(beats) else {
                continue;
            };
            let Some(bpm) = point.attr("value").and_then(parse_finite_f64) else {
                continue;
            };
            let bpm_milli = BpmMilli::new(clamp_bpm_to_milli(bpm, &mut ctx.diagnostics))?;
            let curve = match point.attr("interpolation") {
                Some("linear") => TempoCurve::Linear,
                _ => TempoCurve::Step,
            };
            tempo_by_tick.insert(
                tick_val,
                TempoPoint {
                    tick: Tick::new(tick_val),
                    bpm_milli,
                    curve,
                },
            );
        }
    }

    let mut ts_by_tick = BTreeMap::<u64, TimeSignaturePoint>::new();
    ts_by_tick.insert(
        0,
        TimeSignaturePoint {
            tick: Tick::ZERO,
            time_signature: ctx.project.timebase.time_signature(),
        },
    );

    if let Some(ts_auto) = arrangement.child("TimeSignatureAutomation") {
        for point in ts_auto.children_named("TimeSignaturePoint") {
            let Some(beats) = point.attr("time").and_then(parse_finite_f64) else {
                continue;
            };
            let Some(tick_val) = beats_to_ticks(beats) else {
                continue;
            };
            let num = point
                .attr("numerator")
                .and_then(|s| s.trim().parse::<u8>().ok());
            let den = point
                .attr("denominator")
                .and_then(|s| s.trim().parse::<u8>().ok());
            if let (Some(n), Some(unit)) = (num, den.and_then(BeatUnit::from_denominator))
                && n > 0
            {
                ts_by_tick.insert(
                    tick_val,
                    TimeSignaturePoint {
                        tick: Tick::new(tick_val),
                        time_signature: TimeSignature::new(n, unit)?,
                    },
                );
            }
        }
    }

    let tempo_points: Vec<TempoPoint> = tempo_by_tick.into_values().collect();
    let mut ts_points = Vec::<TimeSignaturePoint>::new();
    for candidate in ts_by_tick.into_values() {
        if let Some(prev) = ts_points.last() {
            let delta = candidate.tick.get().saturating_sub(prev.tick.get());
            let bar_ticks = prev.time_signature.ticks_per_bar();
            if delta % bar_ticks != 0 {
                ctx.diagnostics.push(InterchangeDiagnostic::warning(
                    "import.unaligned_time_signature",
                    None,
                    format!(
                        "位于 tick {} 的拍号变更未对齐小节边界，已安全跳过",
                        candidate.tick.get()
                    ),
                ));
                continue;
            }
        }
        ts_points.push(candidate);
    }

    if let (Some(first_tempo), Some(first_ts)) = (tempo_points.first(), ts_points.first()) {
        ctx.project.timebase = Timebase::new(first_tempo.bpm_milli, first_ts.time_signature);
    }
    ctx.counts.tempo_points = tempo_points.len();
    ctx.counts.time_signature_points = ts_points.len();

    if tempo_points.len() > 1 || ts_points.len() > 1 {
        let tempo_map = TempoMap::new(tempo_points, ts_points)?;
        ctx.project.tempo_map = Some(tempo_map);
    }
    Ok(())
}

fn parse_markers(
    markers_el: &XmlElement,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let mut raw_markers: Vec<(u64, String, u8, ArrangerSectionKind, Option<u64>)> = Vec::new();
    for marker in markers_el.children_named("Marker") {
        if raw_markers.len() >= options.limits.max_markers {
            return Err(InterchangeError::LimitExceeded {
                kind: "编曲标记",
                actual: raw_markers.len() + 1,
                limit: options.limits.max_markers,
            });
        }
        let Some(beats) = marker.attr("time").and_then(parse_finite_f64) else {
            continue;
        };
        let Some(tick) = beats_to_ticks(beats) else {
            continue;
        };
        let name = marker
            .attr("name")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("标记")
            .to_owned();
        let (kind, duration_opt) = marker
            .attr("comment")
            .map(parse_marker_comment_metadata)
            .unwrap_or((ArrangerSectionKind::Custom, None));
        let color = marker
            .attr("color")
            .and_then(hex_to_color_index)
            .unwrap_or_else(|| kind.default_color_index());
        raw_markers.push((tick, name, color, kind, duration_opt));
    }

    if raw_markers.is_empty() {
        return Ok(());
    }

    raw_markers.sort_by_key(|item| item.0);
    let default_bar_ticks = ctx.project.timebase.time_signature().ticks_per_bar();
    let mut doc = ArrangerTrackDocument::new();
    let mut inferred_duration_count = 0usize;

    for idx in 0..raw_markers.len() {
        let (start_tick, ref name, color_index, kind, explicit_dur) = raw_markers[idx];
        let duration_ticks = if let Some(dur) = explicit_dur.filter(|&d| d > 0) {
            dur
        } else {
            inferred_duration_count += 1;
            let next_start = raw_markers.get(idx + 1).map(|next| next.0);
            match next_start {
                Some(ns) if ns > start_tick => ns - start_tick,
                _ => default_bar_ticks.saturating_mul(4).max(PPQ),
            }
        };

        let section_id = ArrangerSectionId::new(doc.next_section_id);
        doc.next_section_id += 1;
        doc.sections.push(ArrangerSection {
            id: section_id,
            name: non_empty_or_fallback(name, "标记")?,
            kind,
            start_tick: Tick::new(start_tick),
            duration_ticks: TickDuration::new(duration_ticks)?,
            color_index,
            extra_fields: BTreeMap::new(),
        });
        ctx.counts.markers += 1;
    }

    if inferred_duration_count > 0 {
        ctx.diagnostics.push(InterchangeDiagnostic::info(
            "import.marker_duration_inferred",
            None,
            format!("已为 {inferred_duration_count} 个外部点状编曲标记自动补全段落区间长度"),
        ));
    }

    store_arranger_track(&mut ctx.project, &doc)?;
    Ok(())
}

fn parse_lanes_recursive(
    lanes_el: &XmlElement,
    inherited_track: Option<TrackId>,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let resolved_track = match lanes_el.attr("track") {
        Some(ext_id) => ctx.track_id_map.get(ext_id).copied(),
        None => inherited_track,
    };

    for child in &lanes_el.children {
        match child.name.as_str() {
            "Lanes" => {
                parse_lanes_recursive(child, resolved_track, options, ctx)?;
            }
            "Clips" => {
                if let Some(track_id) = resolved_track {
                    parse_clips(child, track_id, options, ctx)?;
                }
            }
            "Points" => {
                parse_automation_points(child, options, ctx)?;
            }
            "Audio" => {
                let target = resolved_track
                    .and_then(|id| ctx.project.tracks.get(&id))
                    .map(|t| t.name.as_str().to_owned());
                ctx.diagnostics.push(InterchangeDiagnostic::warning(
                    "import.audio_lane_skipped",
                    target,
                    "检测到音频波形轨内容，当前跨宿主基础互换已跳过",
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_clips(
    clips_el: &XmlElement,
    track_id: TrackId,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let track_name = ctx
        .project
        .tracks
        .get(&track_id)
        .map(|t| t.name.as_str().to_owned())
        .unwrap_or_default();

    let mut parsed_clips: Vec<(u64, u64, String, &XmlElement)> = Vec::new();
    for clip_el in clips_el.children_named("Clip") {
        if parsed_clips.len() >= options.limits.max_clips_per_track {
            return Err(InterchangeError::LimitExceeded {
                kind: "单轨 MIDI 片段",
                actual: parsed_clips.len() + 1,
                limit: options.limits.max_clips_per_track,
            });
        }
        let Some(start_beats) = clip_el.attr("time").and_then(parse_finite_f64) else {
            continue;
        };
        let Some(dur_beats) = clip_el.attr("duration").and_then(parse_finite_f64) else {
            continue;
        };
        let Some(start_tick) = beats_to_ticks(start_beats) else {
            continue;
        };
        let Some(dur_ticks) = beats_to_ticks(dur_beats).filter(|&d| d > 0) else {
            continue;
        };
        let name = clip_el
            .attr("name")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("MIDI 片段")
            .to_owned();
        parsed_clips.push((start_tick, dur_ticks, name, clip_el));
    }

    parsed_clips.sort_by_key(|item| item.0);
    let mut last_clip_end = 0u64;

    for (raw_start, mut dur_ticks, clip_name, clip_el) in parsed_clips {
        let start_tick = if raw_start < last_clip_end {
            ctx.diagnostics.push(InterchangeDiagnostic::warning(
                "import.overlapping_clip_shifted",
                Some(track_name.clone()),
                format!(
                    "轨道「{track_name}」的片段「{clip_name}」与前一片段重叠，已自动顺延至 tick {last_clip_end}"
                ),
            ));
            last_clip_end
        } else {
            raw_start
        };

        let clip_id = ctx.project.id_allocator.allocate_clip()?;
        let mut notes = BTreeMap::new();
        let mut trimmed_note_count = 0usize;

        if let Some(notes_el) = clip_el.child("Notes") {
            for note_el in notes_el.children_named("Note") {
                if notes.len() >= options.limits.max_notes_per_clip {
                    return Err(InterchangeError::LimitExceeded {
                        kind: "单片段音符",
                        actual: notes.len() + 1,
                        limit: options.limits.max_notes_per_clip,
                    });
                }
                let Some(n_start_beats) = note_el.attr("time").and_then(parse_finite_f64) else {
                    continue;
                };
                let Some(n_dur_beats) = note_el.attr("duration").and_then(parse_finite_f64) else {
                    continue;
                };
                let Some(n_start_tick) = beats_to_ticks(n_start_beats) else {
                    continue;
                };
                let Some(mut n_dur_tick) = beats_to_ticks(n_dur_beats).filter(|&d| d > 0) else {
                    continue;
                };
                let Some(key_raw) = note_el
                    .attr("key")
                    .and_then(|s| s.trim().parse::<u8>().ok())
                else {
                    continue;
                };
                if key_raw > 127 {
                    continue;
                }
                let vel_raw = note_el
                    .attr("vel")
                    .and_then(parse_finite_f64)
                    .unwrap_or(0.8);
                let velocity_u8 = if vel_raw <= 1.0 {
                    (vel_raw * 127.0).round().clamp(1.0, 127.0) as u8
                } else {
                    vel_raw.round().clamp(1.0, 127.0) as u8
                };

                if n_start_tick >= dur_ticks {
                    dur_ticks = n_start_tick.saturating_add(n_dur_tick);
                    trimmed_note_count += 1;
                } else if n_start_tick.saturating_add(n_dur_tick) > dur_ticks {
                    n_dur_tick = dur_ticks - n_start_tick;
                    trimmed_note_count += 1;
                }
                if n_dur_tick == 0 {
                    continue;
                }

                let note_id = ctx.project.id_allocator.allocate_note()?;
                notes.insert(
                    note_id,
                    MidiNote {
                        id: note_id,
                        start_offset: Tick::new(n_start_tick),
                        duration: TickDuration::new(n_dur_tick)?,
                        pitch: MidiPitch::new(key_raw)?,
                        velocity: MidiVelocity::new(velocity_u8)?,
                        extra_fields: BTreeMap::new(),
                    },
                );
            }
        }

        if clip_el.child("Audio").is_some() {
            ctx.diagnostics.push(InterchangeDiagnostic::warning(
                "import.audio_clip_skipped",
                Some(track_name.clone()),
                format!(
                    "轨道「{track_name}」的片段「{clip_name}」包含外部音频素材，当前仅导入 MIDI 内容"
                ),
            ));
            if notes.is_empty() {
                continue;
            }
        }

        if trimmed_note_count > 0 {
            ctx.diagnostics.push(InterchangeDiagnostic::warning(
                "import.notes_clamped_to_clip",
                Some(track_name.clone()),
                format!(
                    "轨道「{track_name}」片段「{clip_name}」中有 {trimmed_note_count} 个音符越界，已安全对齐片段边界"
                ),
            ));
        }

        let note_count = notes.len();
        let clip = MidiClip {
            id: clip_id,
            name: non_empty_or_fallback(&clip_name, "MIDI 片段")?,
            start: Tick::new(start_tick),
            duration: TickDuration::new(dur_ticks)?,
            notes,
            extra_fields: BTreeMap::new(),
        };

        last_clip_end = start_tick.saturating_add(dur_ticks);
        if let Some(track) = ctx.project.tracks.get_mut(&track_id) {
            track.clips.insert(clip_id, clip);
        }
        ctx.counts.midi_clips += 1;
        ctx.counts.midi_notes += note_count;
        if let Some(summary) = ctx.track_summaries.get_mut(&track_id) {
            summary.clip_count += 1;
            summary.note_count += note_count;
        }
    }

    Ok(())
}

fn parse_automation_points(
    points_el: &XmlElement,
    options: &DawprojectImportOptions,
    ctx: &mut ImportContext,
) -> Result<(), InterchangeError> {
    let Some(target_param_id) = points_el.attr("target") else {
        return Ok(());
    };
    let Some(&(track_id, param_kind)) = ctx.param_map.get(target_param_id) else {
        ctx.diagnostics.push(InterchangeDiagnostic::warning(
            "import.unknown_automation_target",
            Some(target_param_id.to_owned()),
            format!("自动化目标「{target_param_id}」未匹配到基础音量/声像参数，已安全跳过"),
        ));
        return Ok(());
    };

    let track_name = ctx
        .project
        .tracks
        .get(&track_id)
        .map(|t| t.name.as_str().to_owned())
        .unwrap_or_default();
    let unit = points_el.attr("unit").unwrap_or(match param_kind {
        BoundParamKind::Volume => "linear",
        BoundParamKind::Pan => "normalized",
    });

    let target = match param_kind {
        BoundParamKind::Volume => AutomationTarget::TrackGainDb { track_id },
        BoundParamKind::Pan => AutomationTarget::TrackPan { track_id },
    };

    if ctx
        .project
        .automation_lanes
        .values()
        .any(|lane| lane.enabled && lane.target == target)
    {
        ctx.diagnostics.push(InterchangeDiagnostic::warning(
            "import.duplicate_automation_target",
            Some(track_name.clone()),
            format!("轨道「{track_name}」存在重复的自动化目标，已保留首个定义"),
        ));
        return Ok(());
    }

    let mut points = BTreeMap::new();
    for pt_el in points_el.children_named("RealPoint") {
        if ctx.total_automation_points >= options.limits.max_automation_points {
            return Err(InterchangeError::LimitExceeded {
                kind: "自动化控制点",
                actual: ctx.total_automation_points + 1,
                limit: options.limits.max_automation_points,
            });
        }
        let Some(beats) = pt_el.attr("time").and_then(parse_finite_f64) else {
            continue;
        };
        let Some(tick_val) = beats_to_ticks(beats) else {
            continue;
        };
        let Some(raw_val) = pt_el.attr("value").and_then(parse_finite_f64) else {
            continue;
        };

        let converted = match param_kind {
            BoundParamKind::Volume => {
                parse_volume_to_db(raw_val, unit, &track_name, &mut ctx.diagnostics)
            }
            BoundParamKind::Pan => {
                parse_pan_value(raw_val, unit, &track_name, &mut ctx.diagnostics)
            }
        };
        let curve = match pt_el.attr("interpolation") {
            Some("hold") => AutomationCurve::Step,
            _ => AutomationCurve::Linear,
        };
        let point_id = ctx.project.id_allocator.allocate_automation_point()?;
        points.insert(
            point_id,
            AutomationPoint {
                id: point_id,
                tick: Tick::new(tick_val),
                value: FiniteF64::new(converted)?,
                curve,
                extra_fields: BTreeMap::new(),
            },
        );
        ctx.total_automation_points += 1;
        ctx.counts.automation_points += 1;
    }

    if points.is_empty() {
        return Ok(());
    }

    let lane_id = ctx.project.id_allocator.allocate_automation_lane()?;
    ctx.project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target,
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );
    ctx.counts.automation_lanes += 1;
    if let Some(summary) = ctx.track_summaries.get_mut(&track_id) {
        summary.automation_lane_count += 1;
    }
    Ok(())
}

fn parse_finite_f64(raw: &str) -> Option<f64> {
    let val = raw.trim().parse::<f64>().ok()?;
    if val.is_finite() { Some(val) } else { None }
}

fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn beats_to_ticks(beats: f64) -> Option<u64> {
    if !beats.is_finite() || beats < 0.0 {
        return None;
    }
    let scaled = (beats * (PPQ as f64)).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled > (u64::MAX as f64) {
        return None;
    }
    Some(scaled as u64)
}

fn clamp_bpm_to_milli(bpm: f64, diagnostics: &mut Vec<InterchangeDiagnostic>) -> u32 {
    let raw_milli = (bpm * 1_000.0).round();
    let clamped = raw_milli.clamp(f64::from(MIN_BPM_MILLI), f64::from(MAX_BPM_MILLI)) as u32;
    if (raw_milli - f64::from(clamped)).abs() >= 1.0 {
        diagnostics.push(InterchangeDiagnostic::warning(
            "import.bpm_clamped",
            None,
            format!(
                "速度值 {bpm:.2} BPM 超出允许范围，已自动钳位至 {:.3} BPM",
                f64::from(clamped) / 1_000.0
            ),
        ));
    }
    clamped
}

fn parse_volume_to_db(
    value: f64,
    unit: &str,
    track_name: &str,
    diagnostics: &mut Vec<InterchangeDiagnostic>,
) -> f64 {
    let db = match unit {
        "decibel" | "dB" | "db" => value,
        _ => {
            if value <= 0.0 {
                MIN_TRACK_GAIN_DB
            } else {
                20.0 * value.log10()
            }
        }
    };
    let clamped = db.clamp(MIN_TRACK_GAIN_DB, MAX_TRACK_GAIN_DB);
    if (db - clamped).abs() > 1e-6 {
        diagnostics.push(InterchangeDiagnostic::warning(
            "import.gain_clamped",
            Some(track_name.to_owned()),
            format!("轨道「{track_name}」增益 {db:.2} dB 超出范围，已钳位至 {clamped:.2} dB"),
        ));
    }
    clamped
}

fn parse_pan_value(
    value: f64,
    unit: &str,
    track_name: &str,
    diagnostics: &mut Vec<InterchangeDiagnostic>,
) -> f64 {
    let raw_pan = match unit {
        "linear" => value,
        _ => value * 2.0 - 1.0,
    };
    let clamped = raw_pan.clamp(MIN_TRACK_PAN, MAX_TRACK_PAN);
    if (raw_pan - clamped).abs() > 1e-6 {
        diagnostics.push(InterchangeDiagnostic::warning(
            "import.pan_clamped",
            Some(track_name.to_owned()),
            format!("轨道「{track_name}」声像 {raw_pan:.3} 超出范围，已钳位至 {clamped:.3}"),
        ));
    }
    clamped
}

fn parse_marker_comment_metadata(comment: &str) -> (ArrangerSectionKind, Option<u64>) {
    let mut kind = ArrangerSectionKind::Custom;
    let mut duration = None;
    for part in comment.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            match k.trim() {
                "unbound_kind" => {
                    kind = match v.trim() {
                        "intro" => ArrangerSectionKind::Intro,
                        "verse" => ArrangerSectionKind::Verse,
                        "pre_chorus" => ArrangerSectionKind::PreChorus,
                        "chorus" => ArrangerSectionKind::Chorus,
                        "bridge" => ArrangerSectionKind::Bridge,
                        "outro" => ArrangerSectionKind::Outro,
                        _ => ArrangerSectionKind::Custom,
                    };
                }
                "unbound_duration_ticks" => {
                    duration = v.trim().parse::<u64>().ok();
                }
                _ => {}
            }
        }
    }
    (kind, duration)
}

fn non_empty_or_fallback(raw: &str, fallback: &str) -> Result<NonEmptyString, InterchangeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(NonEmptyString::new(fallback)?)
    } else {
        Ok(NonEmptyString::new(trimmed)?)
    }
}
