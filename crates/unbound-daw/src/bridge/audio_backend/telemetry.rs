use unbound_daw_audio::EngineSnapshot as AudioEngineSnapshot;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::SILENCE_DBFS;

use crate::bridge::types::{NotePreview, TrackSummary};
use crate::views::meters::{BusMeterReading, TrackMeterReading, WorkspaceTelemetry};

pub(crate) fn dbfs_to_linear(dbfs: f32) -> f32 {
    if !dbfs.is_finite() || dbfs <= SILENCE_DBFS as f32 + 1.0 {
        return 0.0;
    }
    10.0_f32.powf(dbfs / 20.0).clamp(0.0, 2.0)
}

pub(crate) fn build_workspace_telemetry(snap: AudioEngineSnapshot) -> WorkspaceTelemetry {
    let track_count = (snap.track_meter_count as usize).min(snap.track_meters.len());
    let bus_count = (snap.bus_meter_count as usize).min(snap.bus_meters.len());
    let track_meters = snap.track_meters[..track_count]
        .iter()
        .map(|slot| TrackMeterReading {
            track_id: slot.id,
            peak_l: dbfs_to_linear(slot.peak_dbfs_l),
            peak_r: dbfs_to_linear(slot.peak_dbfs_r),
            rms_l: dbfs_to_linear(slot.rms_dbfs_l),
            rms_r: dbfs_to_linear(slot.rms_dbfs_r),
            clipped: slot.clipped,
        })
        .collect();
    let bus_meters = snap.bus_meters[..bus_count]
        .iter()
        .map(|slot| BusMeterReading {
            bus_id: slot.id,
            peak_l: dbfs_to_linear(slot.peak_dbfs_l),
            peak_r: dbfs_to_linear(slot.peak_dbfs_r),
            rms_l: dbfs_to_linear(slot.rms_dbfs_l),
            rms_r: dbfs_to_linear(slot.rms_dbfs_r),
            clipped: slot.clipped,
        })
        .collect();
    WorkspaceTelemetry {
        dsp_load_percent: (snap.cpu_load_ratio * 100.0).clamp(0.0, 100.0),
        xrun_count: snap.xrun_count,
        swap_deferred_count: snap.swap_deferred_count,
        track_meters,
        bus_meters,
    }
}

pub(super) fn summarize_tracks(project: &Project) -> Vec<TrackSummary> {
    let mut tracks = Vec::with_capacity(project.tracks.len());
    for track in project.tracks.values() {
        let mut notes = Vec::new();
        for clip in track.clips.values() {
            for note in clip.notes.values() {
                notes.push(NotePreview {
                    start_tick: clip.start.get() + note.start_offset.get(),
                    duration_ticks: note.duration.get(),
                    pitch: note.pitch.get(),
                    velocity: note.velocity.get(),
                });
            }
        }
        notes.sort_by_key(|n| (n.start_tick, n.pitch));
        tracks.push(TrackSummary {
            id: track.id.get(),
            name: track.name.as_str().to_string(),
            gain_db: track.gain_db.get(),
            pan: track.pan.get(),
            mute: track.mute,
            solo: track.solo,
            notes,
        });
    }
    tracks
}
