use std::collections::BTreeMap;

use crate::arranger_track::{
    ArrangerSection, ArrangerSectionId, ArrangerTrackDocument, load_arranger_track,
    store_arranger_track,
};
use crate::model::{MidiClip, MidiNote, Project};
use crate::patch::NonEmptyString;
use crate::tempo_map::{TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{PPQ, Tick, TickDuration};

use super::ripple::snapshot_project;
use super::types::{
    ArrangementErgonomicsError, ArrangementHistory, ArrangementUndoRecord, ArrangerChainPlan,
    ArrangerFlattenReport, ArrangerPlaybackStep,
};

pub fn resolve_playback_position(
    steps: &[ArrangerPlaybackStep],
    virtual_tick: Tick,
) -> Option<(usize, Tick)> {
    let target = virtual_tick.get();
    for step in steps {
        let start = step.flattened_start_tick.get();
        let end = start.saturating_add(step.flattened_duration_ticks.get());
        if target >= start && target < end {
            let local_offset = target - start;
            let source_tick = step.source_start_tick.get().saturating_add(local_offset);
            return Some((step.step_index, Tick::new(source_tick)));
        }
    }
    None
}

fn ticks_to_frames(ticks: u64, sample_rate_hz: u32, bpm_milli: u32) -> u64 {
    let bpm = f64::from(bpm_milli).max(20_000.0) / 1_000.0;
    let seconds = (ticks as f64) * 60.0 / (f64::from(PPQ as u32) * bpm);
    (seconds * f64::from(sample_rate_hz)).round().max(0.0) as u64
}

pub fn flatten_arranger_chain(
    project: &mut Project,
    plan: &ArrangerChainPlan,
    history: Option<&mut ArrangementHistory>,
) -> Result<ArrangerFlattenReport, ArrangementErgonomicsError> {
    let source_doc = load_arranger_track(project)?;
    let steps = plan.build_playback_sequence(&source_doc)?;
    let before = snapshot_project(project)?;

    let mut working = project.clone();
    let source_tracks = project.tracks.clone();
    let source_lanes = project.automation_lanes.clone();
    let source_tempo_map = project.effective_tempo_map();
    let bpm_milli = project.timebase.bpm_milli().get();

    for track in working.tracks.values_mut() {
        track.clips.clear();
        track.audio_clips.clear();
    }
    for lane in working.automation_lanes.values_mut() {
        lane.points.clear();
    }

    let mut midi_clips_written = 0usize;
    let mut audio_clips_written = 0usize;
    let mut automation_points_written = 0usize;

    let mut new_tempo_points: Vec<TempoPoint> = Vec::new();
    let mut new_sig_points: Vec<TimeSignaturePoint> = Vec::new();
    let mut new_sections: Vec<ArrangerSection> = Vec::new();

    for step in &steps {
        let sec_start = step.source_start_tick.get();
        let sec_end = sec_start
            .checked_add(step.source_duration_ticks.get())
            .ok_or(ArrangementErgonomicsError::TickOverflow)?;
        let dst_start = step.flattened_start_tick.get();

        for (&track_id, src_track) in &source_tracks {
            let Some(dst_track) = working.tracks.get_mut(&track_id) else {
                continue;
            };

            for src_clip in src_track.clips.values() {
                let c_start = src_clip.start.get();
                let c_end = c_start.saturating_add(src_clip.duration.get());
                let ov_start = c_start.max(sec_start);
                let ov_end = c_end.min(sec_end);
                if ov_start >= ov_end {
                    continue;
                }
                let new_clip_id = working.id_allocator.allocate_clip()?;
                let new_dur = TickDuration::new(ov_end - ov_start)?;
                let new_start = Tick::new(dst_start + (ov_start - sec_start));
                let clip_trim_offset = ov_start - c_start;

                let mut new_notes = BTreeMap::new();
                for note in src_clip.notes.values() {
                    let n_abs_start = c_start + note.start_offset.get();
                    let n_abs_end = n_abs_start + note.duration.get();
                    let n_ov_start = n_abs_start.max(ov_start);
                    let n_ov_end = n_abs_end.min(ov_end);
                    if n_ov_start >= n_ov_end {
                        continue;
                    }
                    let new_note_id = working.id_allocator.allocate_note()?;
                    let local_start = n_ov_start - (c_start + clip_trim_offset);
                    let local_dur = TickDuration::new(n_ov_end - n_ov_start)?;
                    new_notes.insert(
                        new_note_id,
                        MidiNote {
                            id: new_note_id,
                            start_offset: Tick::new(local_start),
                            duration: local_dur,
                            pitch: note.pitch,
                            velocity: note.velocity,
                            extra_fields: note.extra_fields.clone(),
                        },
                    );
                }

                dst_track.clips.insert(
                    new_clip_id,
                    MidiClip {
                        id: new_clip_id,
                        name: src_clip.name.clone(),
                        start: new_start,
                        duration: new_dur,
                        notes: new_notes,
                        extra_fields: src_clip.extra_fields.clone(),
                    },
                );
                midi_clips_written += 1;
            }

            for src_audio in src_track.audio_clips.values() {
                let c_start = src_audio.start.get();
                let c_end = c_start.saturating_add(src_audio.duration.get());
                let ov_start = c_start.max(sec_start);
                let ov_end = c_end.min(sec_end);
                if ov_start >= ov_end {
                    continue;
                }
                let new_audio_id = working.id_allocator.allocate_audio_clip()?;
                let new_dur_ticks = ov_end - ov_start;
                let new_dur = TickDuration::new(new_dur_ticks)?;
                let new_start = Tick::new(dst_start + (ov_start - sec_start));
                let trim_ticks = ov_start - c_start;
                let sample_rate = project
                    .audio_assets
                    .get(&src_audio.asset_id)
                    .map_or(48_000, |asset| asset.sample_rate_hz);
                let extra_frames = ticks_to_frames(trim_ticks, sample_rate, bpm_milli);
                let mut cloned = src_audio.clone();
                cloned.id = new_audio_id;
                cloned.start = new_start;
                cloned.duration = new_dur;
                cloned.source_offset_frames =
                    cloned.source_offset_frames.saturating_add(extra_frames);
                if let Some(asset) = project.audio_assets.get(&cloned.asset_id)
                    && cloned.source_offset_frames >= asset.frame_count
                {
                    cloned.source_offset_frames = asset.frame_count.saturating_sub(1);
                }
                if cloned.fade_in_ticks.saturating_add(cloned.fade_out_ticks) > new_dur_ticks {
                    let half = new_dur_ticks / 2;
                    cloned.fade_in_ticks = cloned.fade_in_ticks.min(half);
                    cloned.fade_out_ticks = cloned.fade_out_ticks.min(half);
                }
                dst_track.audio_clips.insert(new_audio_id, cloned);
                audio_clips_written += 1;
            }
        }

        for (&lane_id, src_lane) in &source_lanes {
            let Some(dst_lane) = working.automation_lanes.get_mut(&lane_id) else {
                continue;
            };
            for pt in src_lane.points.values() {
                let t = pt.tick.get();
                if t >= sec_start && t < sec_end {
                    let new_pt_id = working.id_allocator.allocate_automation_point()?;
                    let mut cloned = pt.clone();
                    cloned.id = new_pt_id;
                    cloned.tick = Tick::new(dst_start + (t - sec_start));
                    dst_lane.points.insert(new_pt_id, cloned);
                    automation_points_written += 1;
                }
            }
        }

        let active_tempo_at_start = source_tempo_map
            .tempo_points
            .iter()
            .rev()
            .find(|pt| pt.tick.get() <= sec_start)
            .copied()
            .unwrap_or(TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: project.timebase.bpm_milli(),
                curve: crate::tempo_map::TempoCurve::Step,
            });
        let has_exact_start_tempo = source_tempo_map
            .tempo_points
            .iter()
            .any(|pt| pt.tick.get() == sec_start);
        if !has_exact_start_tempo {
            new_tempo_points.push(TempoPoint {
                tick: Tick::new(dst_start),
                bpm_milli: active_tempo_at_start.bpm_milli,
                curve: active_tempo_at_start.curve,
            });
        }
        for pt in &source_tempo_map.tempo_points {
            let t = pt.tick.get();
            if t >= sec_start && t < sec_end {
                new_tempo_points.push(TempoPoint {
                    tick: Tick::new(dst_start + (t - sec_start)),
                    bpm_milli: pt.bpm_milli,
                    curve: pt.curve,
                });
            }
        }

        let active_sig_at_start = source_tempo_map
            .time_signature_points
            .iter()
            .rev()
            .find(|pt| pt.tick.get() <= sec_start)
            .copied()
            .unwrap_or(TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: project.timebase.time_signature(),
            });
        let has_exact_start_sig = source_tempo_map
            .time_signature_points
            .iter()
            .any(|pt| pt.tick.get() == sec_start);
        if !has_exact_start_sig {
            new_sig_points.push(TimeSignaturePoint {
                tick: Tick::new(dst_start),
                time_signature: active_sig_at_start.time_signature,
            });
        }
        for pt in &source_tempo_map.time_signature_points {
            let t = pt.tick.get();
            if t >= sec_start && t < sec_end {
                new_sig_points.push(TimeSignaturePoint {
                    tick: Tick::new(dst_start + (t - sec_start)),
                    time_signature: pt.time_signature,
                });
            }
        }

        let new_sec_id = ArrangerSectionId::new((step.step_index as u64) + 1);
        let label = if step.repeat_total > 1 {
            format!("{} {}", step.section_name, step.repeat_iteration)
        } else {
            step.section_name.clone()
        };
        let color_index = source_doc
            .section(step.section_id)
            .map_or(step.section_kind.default_color_index(), |s| s.color_index);
        new_sections.push(ArrangerSection {
            id: new_sec_id,
            name: NonEmptyString::new(label)?,
            kind: step.section_kind,
            start_tick: step.flattened_start_tick,
            duration_ticks: step.flattened_duration_ticks,
            color_index,
            extra_fields: BTreeMap::new(),
        });
    }

    new_tempo_points.sort_by_key(|pt| pt.tick);
    new_tempo_points.dedup_by_key(|pt| pt.tick);
    if new_tempo_points
        .first()
        .is_none_or(|pt| pt.tick != Tick::ZERO)
    {
        new_tempo_points.insert(
            0,
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: project.timebase.bpm_milli(),
                curve: crate::tempo_map::TempoCurve::Step,
            },
        );
    }

    new_sig_points.sort_by_key(|pt| pt.tick);
    new_sig_points.dedup_by_key(|pt| pt.tick);
    if new_sig_points
        .first()
        .is_none_or(|pt| pt.tick != Tick::ZERO)
    {
        new_sig_points.insert(
            0,
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: project.timebase.time_signature(),
            },
        );
    }

    let tempo_points_written = new_tempo_points.len();
    let time_signature_points_written = new_sig_points.len();
    working.tempo_map = Some(TempoMap {
        tempo_points: new_tempo_points,
        time_signature_points: new_sig_points,
    });

    let sections_written = new_sections.len();
    let mut flattened_doc = ArrangerTrackDocument::new();
    flattened_doc.next_section_id = (sections_written as u64) + 1;
    flattened_doc.sections = new_sections;
    store_arranger_track(&mut working, &flattened_doc)?;

    let total_ticks = steps.last().map_or(0, |s| {
        s.flattened_start_tick.get() + s.flattened_duration_ticks.get()
    });

    let after = snapshot_project(&working)?;
    *project = working;

    if let Some(hist) = history {
        hist.push_record(ArrangementUndoRecord {
            label: "展平编曲链".to_string(),
            before,
            after,
        });
    }

    Ok(ArrangerFlattenReport {
        steps,
        total_ticks,
        midi_clips_written,
        audio_clips_written,
        automation_points_written,
        tempo_points_written,
        time_signature_points_written,
        sections_written,
    })
}
