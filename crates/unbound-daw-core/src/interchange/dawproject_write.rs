use std::collections::{BTreeMap, BTreeSet};

use crate::arranger_track::{ArrangerSectionKind, load_arranger_track};
use crate::automation::{AutomationCurve, AutomationLane, AutomationTarget};
use crate::folder_vca::{
    FolderMember, ProjectFolderVcaState, TrackFolderId, load_project_folder_vca,
};
use crate::id::TrackId;
use crate::model::{Project, Track};
use crate::tempo_map::TempoCurve;
use crate::timebase::PPQ;

use super::types::{
    DAWPROJECT_FORMAT_VERSION, DawprojectExportOptions, DawprojectExportOutput, InterchangeCounts,
    InterchangeDiagnostic, InterchangeDirection, InterchangeError, InterchangeFormat,
    InterchangeReport, TrackInterchangeSummary, color_index_to_hex,
};
use super::xml::XmlWriter;

pub(crate) fn export_project_to_xml(
    project: &Project,
    options: &DawprojectExportOptions,
    format: InterchangeFormat,
) -> Result<DawprojectExportOutput, InterchangeError> {
    let folder_state = load_project_folder_vca(project)?;
    let arranger = load_arranger_track(project)?;
    let tempo_map = project.effective_tempo_map();

    let mut counts = InterchangeCounts {
        tempo_points: tempo_map.tempo_points.len(),
        time_signature_points: tempo_map.time_signature_points.len(),
        ..InterchangeCounts::default()
    };
    let mut diagnostics = Vec::new();
    let mut track_summaries = BTreeMap::<TrackId, TrackInterchangeSummary>::new();

    let mut folder_owned_tracks = BTreeSet::new();
    for folder in folder_state.folders.values() {
        for member in &folder.members {
            if let FolderMember::Track(track_id) = member {
                folder_owned_tracks.insert(*track_id);
            }
        }
    }

    let mut track_parent_name = BTreeMap::<TrackId, String>::new();
    for folder in folder_state.folders.values() {
        for member in &folder.members {
            if let FolderMember::Track(track_id) = member {
                track_parent_name.insert(*track_id, folder.name.as_str().to_owned());
            }
        }
    }

    for track in project.tracks.values() {
        let mut degraded = Vec::new();
        if !track.audio_clips.is_empty() {
            let msg = format!(
                "轨道「{}」包含 {} 个音频片段，当前跨 DAW 互换仅保留 MIDI 与基础混音参数",
                track.name.as_str(),
                track.audio_clips.len()
            );
            degraded.push("音频片段未导出".to_owned());
            diagnostics.push(InterchangeDiagnostic::warning(
                "export.audio_clips_skipped",
                Some(track.name.as_str().to_owned()),
                msg,
            ));
        }
        if !track.sends.is_empty() {
            let msg = format!(
                "轨道「{}」包含 {} 条发送路由，跨宿主互换已跳过",
                track.name.as_str(),
                track.sends.len()
            );
            degraded.push("发送路由未导出".to_owned());
            diagnostics.push(InterchangeDiagnostic::warning(
                "export.sends_skipped",
                Some(track.name.as_str().to_owned()),
                msg,
            ));
        }
        let note_count: usize = track.clips.values().map(|clip| clip.notes.len()).sum();
        counts.tracks += 1;
        counts.midi_clips += track.clips.len();
        counts.midi_notes += note_count;
        track_summaries.insert(
            track.id,
            TrackInterchangeSummary {
                track_name: track.name.as_str().to_owned(),
                parent_folder_name: track_parent_name.get(&track.id).cloned(),
                clip_count: track.clips.len(),
                note_count,
                automation_lane_count: 0,
                degraded_features: degraded,
            },
        );
    }

    if !project.buses.is_empty() {
        diagnostics.push(InterchangeDiagnostic::warning(
            "export.buses_skipped",
            None,
            format!(
                "工程包含 {} 条独立母线/效果返回轨，跨宿主互换已跳过",
                project.buses.len()
            ),
        ));
    }
    if !project.modulators.is_empty() || !project.modulation_routes.is_empty() {
        diagnostics.push(InterchangeDiagnostic::warning(
            "export.modulation_skipped",
            None,
            format!(
                "工程包含 {} 个调制源与 {} 条调制路由，DAWproject 基础互换已跳过",
                project.modulators.len(),
                project.modulation_routes.len()
            ),
        ));
    }

    let mut xml = XmlWriter::new();
    xml.open_tag(
        "Project",
        &[("version", DAWPROJECT_FORMAT_VERSION.to_owned())],
    );
    xml.empty_tag(
        "Application",
        &[
            ("name", options.application_name.clone()),
            ("version", options.application_version.clone()),
        ],
    );

    xml.open_tag("Transport", &[]);
    let initial_bpm = f64::from(project.timebase.bpm_milli().get()) / 1_000.0;
    let initial_ts = project.timebase.time_signature();
    xml.empty_tag(
        "Tempo",
        &[
            ("id", "tempo".to_owned()),
            ("max", "400".to_owned()),
            ("min", "20".to_owned()),
            ("unit", "bpm".to_owned()),
            ("value", format_f64_clean(initial_bpm)),
        ],
    );
    xml.empty_tag(
        "TimeSignature",
        &[
            (
                "denominator",
                initial_ts.beat_unit().denominator().to_string(),
            ),
            ("id", "timesig".to_owned()),
            ("numerator", initial_ts.numerator().to_string()),
        ],
    );
    xml.close_tag("Transport");

    xml.open_tag("Structure", &[]);
    let mut visited_folders = BTreeSet::new();
    for (&folder_id, folder) in &folder_state.folders {
        if folder.parent_folder_id.is_none() {
            write_folder_recursive(
                &mut xml,
                project,
                &folder_state,
                folder_id,
                &mut visited_folders,
                &mut counts,
            );
        }
    }
    for track in project.tracks.values() {
        if !folder_owned_tracks.contains(&track.id) {
            write_track_element(&mut xml, track);
        }
    }
    xml.open_tag(
        "Track",
        &[
            ("contentType", "audio".to_owned()),
            ("id", "master".to_owned()),
            ("loaded", "true".to_owned()),
            ("name", "Master".to_owned()),
        ],
    );
    xml.empty_tag(
        "Channel",
        &[
            ("audioChannels", "2".to_owned()),
            ("id", "master-ch".to_owned()),
            ("role", "master".to_owned()),
        ],
    );
    xml.close_tag("Track");
    xml.close_tag("Structure");

    xml.open_tag("Arrangement", &[("id", "arrangement".to_owned())]);
    xml.open_tag(
        "TimeSignatureAutomation",
        &[("target", "timesig".to_owned())],
    );
    for point in &tempo_map.time_signature_points {
        xml.empty_tag(
            "TimeSignaturePoint",
            &[
                (
                    "denominator",
                    point.time_signature.beat_unit().denominator().to_string(),
                ),
                ("numerator", point.time_signature.numerator().to_string()),
                ("time", ticks_to_beats_string(point.tick.get())),
            ],
        );
    }
    xml.close_tag("TimeSignatureAutomation");

    xml.open_tag("TempoAutomation", &[("target", "tempo".to_owned())]);
    for point in &tempo_map.tempo_points {
        let interp = match point.curve {
            TempoCurve::Step => "hold",
            TempoCurve::Linear => "linear",
        };
        let bpm = f64::from(point.bpm_milli.get()) / 1_000.0;
        xml.empty_tag(
            "RealPoint",
            &[
                ("interpolation", interp.to_owned()),
                ("time", ticks_to_beats_string(point.tick.get())),
                ("value", format_f64_clean(bpm)),
            ],
        );
    }
    xml.close_tag("TempoAutomation");

    if options.include_markers && !arranger.sections.is_empty() {
        xml.open_tag("Markers", &[]);
        for section in &arranger.sections {
            let comment = format!(
                "unbound_kind={};unbound_duration_ticks={}",
                section_kind_to_token(section.kind),
                section.duration_ticks.get()
            );
            xml.empty_tag(
                "Marker",
                &[
                    ("color", color_index_to_hex(section.color_index).to_owned()),
                    ("comment", comment),
                    ("name", section.name.as_str().to_owned()),
                    ("time", ticks_to_beats_string(section.start_tick.get())),
                ],
            );
            counts.markers += 1;
        }
        xml.close_tag("Markers");
    }

    let mut lanes_by_track = BTreeMap::<TrackId, Vec<&AutomationLane>>::new();
    if options.include_automation {
        for lane in project.automation_lanes.values() {
            if !lane.enabled {
                diagnostics.push(InterchangeDiagnostic::info(
                    "export.disabled_automation_skipped",
                    None,
                    "已跳过处于停用状态的自动化轨道",
                ));
                continue;
            }
            match &lane.target {
                AutomationTarget::TrackGainDb { track_id }
                | AutomationTarget::TrackPan { track_id } => {
                    lanes_by_track.entry(*track_id).or_default().push(lane);
                }
                _ => {
                    diagnostics.push(InterchangeDiagnostic::warning(
                        "export.unsupported_automation_target",
                        None,
                        "检测到非基础音量/声像自动化目标（如节点参数或母线自动化），跨宿主互换已降级跳过",
                    ));
                }
            }
        }
    }

    xml.open_tag("Lanes", &[("timeUnit", "beats".to_owned())]);
    for track in project.tracks.values() {
        let track_lanes = lanes_by_track.get(&track.id);
        let has_clips = !track.clips.is_empty();
        let has_lanes = track_lanes.is_some_and(|list| !list.is_empty());
        if !has_clips && !has_lanes {
            continue;
        }

        xml.open_tag("Lanes", &[("track", format!("track-{}", track.id.get()))]);
        if has_clips {
            xml.open_tag("Clips", &[]);
            let mut ordered_clips: Vec<_> = track.clips.values().collect();
            ordered_clips.sort_by_key(|clip| (clip.start.get(), clip.id.get()));
            for clip in ordered_clips {
                xml.open_tag(
                    "Clip",
                    &[
                        ("duration", ticks_to_beats_string(clip.duration.get())),
                        ("name", clip.name.as_str().to_owned()),
                        ("time", ticks_to_beats_string(clip.start.get())),
                    ],
                );
                xml.open_tag("Notes", &[]);
                let mut ordered_notes: Vec<_> = clip.notes.values().collect();
                ordered_notes
                    .sort_by_key(|note| (note.start_offset.get(), note.pitch.get(), note.id.get()));
                for note in ordered_notes {
                    let vel = f64::from(note.velocity.get()) / 127.0;
                    xml.empty_tag(
                        "Note",
                        &[
                            ("duration", ticks_to_beats_string(note.duration.get())),
                            ("key", note.pitch.get().to_string()),
                            ("time", ticks_to_beats_string(note.start_offset.get())),
                            ("vel", format_f64_clean(vel)),
                        ],
                    );
                }
                xml.close_tag("Notes");
                xml.close_tag("Clip");
            }
            xml.close_tag("Clips");
        }

        if let Some(lanes) = track_lanes {
            for lane in lanes {
                let (target_id, unit, is_pan) = match &lane.target {
                    AutomationTarget::TrackGainDb { track_id } => {
                        (format!("track-{}-vol", track_id.get()), "decibel", false)
                    }
                    AutomationTarget::TrackPan { track_id } => {
                        (format!("track-{}-pan", track_id.get()), "normalized", true)
                    }
                    _ => continue,
                };
                xml.open_tag(
                    "Points",
                    &[("target", target_id), ("unit", unit.to_owned())],
                );
                let mut ordered_points: Vec<_> = lane.points.values().collect();
                ordered_points.sort_by_key(|pt| (pt.tick.get(), pt.id.get()));
                let mut has_exp_curve = false;
                for point in ordered_points {
                    let interp = match point.curve {
                        AutomationCurve::Step => "hold",
                        AutomationCurve::Linear => "linear",
                        AutomationCurve::Exponential { .. } => {
                            has_exp_curve = true;
                            "linear"
                        }
                    };
                    let val = if is_pan {
                        (point.value.get() + 1.0) * 0.5
                    } else {
                        point.value.get()
                    };
                    xml.empty_tag(
                        "RealPoint",
                        &[
                            ("interpolation", interp.to_owned()),
                            ("time", ticks_to_beats_string(point.tick.get())),
                            ("value", format_f64_clean(val)),
                        ],
                    );
                    counts.automation_points += 1;
                }
                xml.close_tag("Points");
                counts.automation_lanes += 1;
                if let Some(summary) = track_summaries.get_mut(&track.id) {
                    summary.automation_lane_count += 1;
                    if has_exp_curve {
                        summary
                            .degraded_features
                            .push("指数自动化曲线已降级为线性插值".to_owned());
                    }
                }
                if has_exp_curve {
                    diagnostics.push(InterchangeDiagnostic::warning(
                        "export.exponential_curve_degraded",
                        Some(track.name.as_str().to_owned()),
                        format!(
                            "轨道「{}」的指数型自动化曲线在 DAWproject 1.0 中已降级为线性插值",
                            track.name.as_str()
                        ),
                    ));
                }
            }
        }

        xml.close_tag("Lanes");
    }
    xml.close_tag("Lanes");
    xml.close_tag("Arrangement");
    xml.close_tag("Project");

    let metadata_xml = if options.include_metadata {
        Some(build_metadata_xml(project.name.as_str()))
    } else {
        None
    };

    let report = InterchangeReport::finalize(
        InterchangeDirection::Export,
        format,
        DAWPROJECT_FORMAT_VERSION.to_owned(),
        project.name.as_str().to_owned(),
        counts,
        track_summaries.into_values().collect(),
        diagnostics,
    );

    Ok(DawprojectExportOutput {
        project_xml: xml.finish(),
        metadata_xml,
        report,
    })
}

fn write_folder_recursive(
    xml: &mut XmlWriter,
    project: &Project,
    folder_state: &ProjectFolderVcaState,
    folder_id: TrackFolderId,
    visited: &mut BTreeSet<TrackFolderId>,
    counts: &mut InterchangeCounts,
) {
    if !visited.insert(folder_id) {
        return;
    }
    let Some(folder) = folder_state.folders.get(&folder_id) else {
        return;
    };
    counts.folders += 1;
    xml.open_tag(
        "Track",
        &[
            ("color", color_index_to_hex(folder.color_index).to_owned()),
            ("contentType", "tracks".to_owned()),
            ("id", format!("folder-{}", folder.id.get())),
            ("loaded", "true".to_owned()),
            ("name", folder.name.as_str().to_owned()),
        ],
    );
    xml.empty_tag(
        "Channel",
        &[
            ("audioChannels", "2".to_owned()),
            ("id", format!("folder-{}-ch", folder.id.get())),
            ("role", "group".to_owned()),
        ],
    );
    for member in &folder.members {
        match member {
            FolderMember::Folder(child_folder_id) => {
                write_folder_recursive(
                    xml,
                    project,
                    folder_state,
                    *child_folder_id,
                    visited,
                    counts,
                );
            }
            FolderMember::Track(track_id) => {
                if let Some(track) = project.tracks.get(track_id) {
                    write_track_element(xml, track);
                }
            }
        }
    }
    xml.close_tag("Track");
}

fn write_track_element(xml: &mut XmlWriter, track: &Track) {
    let tid = track.id.get();
    xml.open_tag(
        "Track",
        &[
            ("color", color_index_to_hex(track.color_index).to_owned()),
            ("contentType", "notes".to_owned()),
            ("id", format!("track-{tid}")),
            ("loaded", "true".to_owned()),
            ("name", track.name.as_str().to_owned()),
        ],
    );
    xml.open_tag(
        "Channel",
        &[
            ("audioChannels", "2".to_owned()),
            ("id", format!("track-{tid}-ch")),
            ("mute", track.mute.to_string()),
            ("role", "regular".to_owned()),
            ("solo", track.solo.to_string()),
        ],
    );
    xml.empty_tag(
        "Mute",
        &[
            ("id", format!("track-{tid}-mute")),
            ("value", track.mute.to_string()),
        ],
    );
    xml.empty_tag(
        "Volume",
        &[
            ("id", format!("track-{tid}-vol")),
            ("unit", "decibel".to_owned()),
            ("value", format_f64_clean(track.gain_db.get())),
        ],
    );
    let pan_norm = (track.pan.get() + 1.0) * 0.5;
    xml.empty_tag(
        "Pan",
        &[
            ("id", format!("track-{tid}-pan")),
            ("unit", "normalized".to_owned()),
            ("value", format_f64_clean(pan_norm)),
        ],
    );
    xml.close_tag("Channel");
    xml.close_tag("Track");
}

fn build_metadata_xml(project_name: &str) -> String {
    let mut xml = XmlWriter::new();
    xml.open_tag("MetaData", &[]);
    xml.text_tag("Title", &[], project_name);
    xml.close_tag("MetaData");
    xml.finish()
}

pub(crate) fn ticks_to_beats_string(ticks: u64) -> String {
    let beats = (ticks as f64) / (PPQ as f64);
    format_f64_clean(beats)
}

pub(crate) fn format_f64_clean(value: f64) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let formatted = format!("{normalized:.9}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn section_kind_to_token(kind: ArrangerSectionKind) -> &'static str {
    match kind {
        ArrangerSectionKind::Intro => "intro",
        ArrangerSectionKind::Verse => "verse",
        ArrangerSectionKind::PreChorus => "pre_chorus",
        ArrangerSectionKind::Chorus => "chorus",
        ArrangerSectionKind::Bridge => "bridge",
        ArrangerSectionKind::Outro => "outro",
        ArrangerSectionKind::Custom => "custom",
    }
}
