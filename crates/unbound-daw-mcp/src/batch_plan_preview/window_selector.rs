use std::collections::BTreeSet;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::sandbox::SandboxHunk;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};

use super::types::{
    BatchPlanError, HARD_MAX_PREVIEW_WINDOW_SECS, PreviewWindowBounds, PreviewWindowPolicy,
};

pub fn select_preview_window(
    project: &Project,
    hunks: &[SandboxHunk],
    policy: &PreviewWindowPolicy,
    sample_rate_hz: u32,
) -> Result<PreviewWindowBounds, BatchPlanError> {
    let sample_rate =
        SampleRate::new(sample_rate_hz).map_err(|err| BatchPlanError::Timebase(err.to_string()))?;
    let timebase = project.timebase;
    let hard_max_samples =
        ((HARD_MAX_PREVIEW_WINDOW_SECS * f64::from(sample_rate_hz)).round() as u64).max(1);

    let (raw_start_tick, raw_end_tick, policy_max_samples) = match *policy {
        PreviewWindowPolicy::ExplicitRange {
            start_tick,
            end_tick,
        } => (start_tick, end_tick, hard_max_samples),
        PreviewWindowPolicy::AutoAffectedWindow { max_duration_secs } => {
            let capped_secs = max_duration_secs.min(HARD_MAX_PREVIEW_WINDOW_SECS);
            let max_samples = ((capped_secs * f64::from(sample_rate_hz)).round() as u64).max(1);
            let (start_tick, end_tick) =
                infer_affected_tick_span(project, hunks, max_samples, sample_rate)?;
            (start_tick, end_tick, max_samples)
        }
    };

    let start_sample = timebase
        .tick_to_sample(Tick::new(raw_start_tick), sample_rate, RoundingMode::Floor)
        .map_err(|err| BatchPlanError::Timebase(err.to_string()))?;
    let mut end_sample = timebase
        .tick_to_sample(Tick::new(raw_end_tick), sample_rate, RoundingMode::Ceil)
        .map_err(|err| BatchPlanError::Timebase(err.to_string()))?;

    if end_sample.get() <= start_sample.get() {
        end_sample = SampleFrame::new(start_sample.get().saturating_add(u64::from(sample_rate_hz)));
    }

    let effective_cap = policy_max_samples.min(hard_max_samples);
    let mut clamped = false;
    if end_sample.get().saturating_sub(start_sample.get()) > effective_cap {
        end_sample = SampleFrame::new(start_sample.get().saturating_add(effective_cap));
        clamped = true;
    }

    let final_end_tick = if clamped {
        timebase
            .sample_to_tick(end_sample, sample_rate, RoundingMode::Floor)
            .map_err(|err| BatchPlanError::Timebase(err.to_string()))?
            .get()
            .max(raw_start_tick.saturating_add(1))
    } else {
        raw_end_tick
    };

    let sample_len = end_sample.get().saturating_sub(start_sample.get());
    let duration_secs = (sample_len as f64) / f64::from(sample_rate_hz);

    Ok(PreviewWindowBounds {
        start_tick: raw_start_tick,
        end_tick: final_end_tick,
        start_sample: start_sample.get(),
        end_sample: end_sample.get(),
        duration_secs,
        clamped_to_hard_cap: clamped,
    })
}

fn infer_affected_tick_span(
    project: &Project,
    hunks: &[SandboxHunk],
    max_samples: u64,
    sample_rate: SampleRate,
) -> Result<(u64, u64), BatchPlanError> {
    let mut min_tick: Option<u64> = None;
    let mut max_tick: Option<u64> = None;
    let mut affected_tracks: BTreeSet<TrackId> = BTreeSet::new();

    for hunk in hunks {
        if let Some(track_id) = hunk.track_id {
            affected_tracks.insert(track_id);
        }
        if let Some(range) = hunk.tick_range {
            let s = range.start().get();
            let e = range.end().get();
            min_tick = Some(min_tick.map_or(s, |cur| cur.min(s)));
            max_tick = Some(max_tick.map_or(e, |cur| cur.max(e)));
        }
    }

    if min_tick.is_none() && !affected_tracks.is_empty() {
        for track_id in &affected_tracks {
            if let Some(track) = project.tracks.get(track_id) {
                accumulate_track_clips(track, &mut min_tick, &mut max_tick);
            }
        }
    }

    if min_tick.is_none() {
        for track in project.tracks.values() {
            accumulate_track_clips(track, &mut min_tick, &mut max_tick);
        }
    }

    match (min_tick, max_tick) {
        (Some(s), Some(e)) if e > s => Ok((s, e)),
        _ => {
            let fallback_samples = max_samples.min(u64::from(sample_rate.get()).saturating_mul(2));
            let end_tick = project
                .timebase
                .sample_to_tick(
                    SampleFrame::new(fallback_samples.max(1)),
                    sample_rate,
                    RoundingMode::Ceil,
                )
                .map_err(|err| BatchPlanError::Timebase(err.to_string()))?
                .get()
                .max(1);
            Ok((0, end_tick))
        }
    }
}

fn accumulate_track_clips(
    track: &unbound_daw_core::model::Track,
    min_tick: &mut Option<u64>,
    max_tick: &mut Option<u64>,
) {
    for clip in track.clips.values() {
        let s = clip.start.get();
        let e = s.saturating_add(clip.duration.get());
        *min_tick = Some(min_tick.map_or(s, |cur| cur.min(s)));
        *max_tick = Some(max_tick.map_or(e, |cur| cur.max(e)));
    }
    for clip in track.audio_clips.values() {
        let s = clip.start.get();
        let e = s.saturating_add(clip.duration.get());
        *min_tick = Some(min_tick.map_or(s, |cur| cur.min(s)));
        *max_tick = Some(max_tick.map_or(e, |cur| cur.max(e)));
    }
}
