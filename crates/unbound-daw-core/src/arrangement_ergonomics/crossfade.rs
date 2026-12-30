use std::f64::consts::{FRAC_PI_2, PI};

use crate::audio_clip::AudioFadeCurve;
use crate::id::TrackId;
use crate::model::Project;
use crate::timebase::{PPQ, Tick, TickRange};

use super::ripple::snapshot_project;
use super::types::{
    ArrangementErgonomicsError, ArrangementHistory, ArrangementUndoRecord, AudioCrossfadeZone,
    AutoCrossfadeConfig, ClickFreeVerificationReport, CrossfadeCurveKind, CrossfadeGainSample,
    MAX_CENTER_BIAS, MAX_CROSSFADE_TENSION, MIN_CENTER_BIAS, MIN_CROSSFADE_TENSION,
};

fn ms_to_ticks(ms: f64, bpm_milli: u32) -> u64 {
    let bpm = f64::from(bpm_milli).max(20_000.0) / 1_000.0;
    let ticks_per_ms = (f64::from(PPQ as u32) * bpm) / 60_000.0;
    (ms * ticks_per_ms).round().max(1.0) as u64
}

fn ticks_to_seconds(ticks: u64, bpm_milli: u32) -> f64 {
    let bpm = f64::from(bpm_milli).max(20_000.0) / 1_000.0;
    (ticks as f64) * 60.0 / (f64::from(PPQ as u32) * bpm)
}

fn warp_position(position: f64, tension: f64, center_bias: f64) -> f64 {
    let p = position.clamp(0.0, 1.0);
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let bias = center_bias.clamp(MIN_CENTER_BIAS, MAX_CENTER_BIAS);
    let bias_exp = (1.0 - bias * 0.75).max(0.2);
    let biased = p.powf(bias_exp);
    let t = tension.clamp(MIN_CROSSFADE_TENSION, MAX_CROSSFADE_TENSION);
    let tension_exp = 2.0_f64.powf(-t * 0.75);
    biased.powf(tension_exp).clamp(0.0, 1.0)
}

pub fn evaluate_crossfade_gains(
    position: f64,
    curve: CrossfadeCurveKind,
    tension: f64,
    center_bias: f64,
) -> CrossfadeGainSample {
    let p = position.clamp(0.0, 1.0);
    let u = warp_position(p, tension, center_bias);
    let (outgoing_gain, incoming_gain) = match curve {
        CrossfadeCurveKind::EqualPower => {
            let angle = u * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurveKind::Linear => (1.0 - u, u),
        CrossfadeCurveKind::SCurve => {
            let s = 0.5 - 0.5 * (u * PI).cos();
            (1.0 - s, s)
        }
    };
    let power_sum = outgoing_gain * outgoing_gain + incoming_gain * incoming_gain;
    CrossfadeGainSample {
        position: p,
        outgoing_gain,
        incoming_gain,
        power_sum,
    }
}

pub fn sample_crossfade_curve(zone: &AudioCrossfadeZone, steps: usize) -> Vec<CrossfadeGainSample> {
    let count = steps.max(2);
    let denom = (count - 1) as f64;
    (0..count)
        .map(|idx| {
            let pos = (idx as f64) / denom;
            evaluate_crossfade_gains(pos, zone.curve, zone.tension, zone.center_bias)
        })
        .collect()
}

pub fn verify_crossfade_click_free(
    zone: &AudioCrossfadeZone,
    sample_rate_hz: u32,
    bpm_milli: u32,
    frequency_hz: f64,
) -> ClickFreeVerificationReport {
    let sr = f64::from(sample_rate_hz.max(8_000));
    let dur_sec = ticks_to_seconds(zone.duration_ticks().max(1), bpm_milli).max(0.001);
    let sample_count = ((dur_sec * sr).round() as usize).clamp(32, 96_000);
    let omega = 2.0 * PI * frequency_hz.clamp(20.0, 4_000.0) / sr;
    let dc_value = 0.5;

    let first_sample = evaluate_crossfade_gains(0.0, zone.curve, zone.tension, zone.center_bias);
    let last_sample = evaluate_crossfade_gains(1.0, zone.curve, zone.tension, zone.center_bias);
    let endpoint_continuity_ok = (first_sample.outgoing_gain - 1.0).abs() < 1e-6
        && first_sample.incoming_gain.abs() < 1e-6
        && last_sample.outgoing_gain.abs() < 1e-6
        && (last_sample.incoming_gain - 1.0).abs() < 1e-6;

    let mut max_adjacent_delta = 0.0_f64;
    let mut max_dc_step = 0.0_f64;
    let mut max_equal_power_error = 0.0_f64;
    let mut prev_mixed = 0.0_f64;
    let mut prev_dc_mixed = dc_value;

    let denom = (sample_count - 1) as f64;
    for i in 0..sample_count {
        let pos = (i as f64) / denom;
        let g = evaluate_crossfade_gains(pos, zone.curve, zone.tension, zone.center_bias);
        if zone.curve == CrossfadeCurveKind::EqualPower {
            max_equal_power_error = max_equal_power_error.max((g.power_sum - 1.0).abs());
        }
        let phase = (i as f64) * omega;
        let sig_a = phase.sin();
        let sig_b = phase.sin();
        let mixed = sig_a * g.outgoing_gain + sig_b * g.incoming_gain;
        let dc_mixed = dc_value * g.outgoing_gain + dc_value * g.incoming_gain;
        if i > 0 {
            max_adjacent_delta = max_adjacent_delta.max((mixed - prev_mixed).abs());
            max_dc_step = max_dc_step.max((dc_mixed - prev_dc_mixed).abs());
        }
        prev_mixed = mixed;
        prev_dc_mixed = dc_mixed;
    }

    let expected_sine_step = omega * 1.5;
    let max_allowed_audio_step = expected_sine_step.max(0.08);
    let equal_power_ok =
        zone.curve != CrossfadeCurveKind::EqualPower || max_equal_power_error < 1e-4;
    let click_free = endpoint_continuity_ok
        && equal_power_ok
        && max_dc_step < 0.05
        && max_adjacent_delta <= max_allowed_audio_step;

    ClickFreeVerificationReport {
        sample_count,
        max_adjacent_delta,
        max_dc_step,
        max_equal_power_error,
        endpoint_continuity_ok,
        click_free,
    }
}

pub fn detect_track_crossfades(
    project: &Project,
    track_id: TrackId,
    config: &AutoCrossfadeConfig,
) -> Result<Vec<AudioCrossfadeZone>, ArrangementErgonomicsError> {
    config.validate()?;
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(ArrangementErgonomicsError::TrackNotFound(track_id))?;
    if !config.enabled {
        return Ok(Vec::new());
    }

    let min_overlap_ticks = ms_to_ticks(config.min_overlap_ms, project.timebase.bpm_milli().get());
    let mut clips: Vec<_> = track.audio_clips.values().collect();
    clips.sort_by_key(|c| (c.start.get(), c.id.get()));

    let mut zones = Vec::new();
    for pair in clips.windows(2) {
        let out_clip = pair[0];
        let in_clip = pair[1];
        let out_end = out_clip.start.get().saturating_add(out_clip.duration.get());
        let in_start = in_clip.start.get();
        let in_end = in_start.saturating_add(in_clip.duration.get());
        if out_end > in_start {
            let overlap_end = out_end.min(in_end);
            let overlap_ticks = overlap_end.saturating_sub(in_start);
            if overlap_ticks >= min_overlap_ticks {
                zones.push(AudioCrossfadeZone {
                    track_id,
                    outgoing_clip_id: out_clip.id,
                    incoming_clip_id: in_clip.id,
                    start_tick: Tick::new(in_start),
                    end_tick: Tick::new(overlap_end),
                    curve: config.default_curve,
                    tension: config.default_tension,
                    center_bias: 0.0,
                    is_micro_fade: false,
                });
            }
        }
    }

    Ok(zones)
}

pub fn detect_project_crossfades(
    project: &Project,
    config: &AutoCrossfadeConfig,
) -> Result<Vec<AudioCrossfadeZone>, ArrangementErgonomicsError> {
    config.validate()?;
    let mut all = Vec::new();
    for &track_id in project.tracks.keys() {
        let mut track_zones = detect_track_crossfades(project, track_id, config)?;
        all.append(&mut track_zones);
    }
    Ok(all)
}

fn to_audio_fade_curve(curve: CrossfadeCurveKind) -> AudioFadeCurve {
    match curve {
        CrossfadeCurveKind::EqualPower => AudioFadeCurve::EqualPower,
        CrossfadeCurveKind::Linear => AudioFadeCurve::Linear,
        CrossfadeCurveKind::SCurve => AudioFadeCurve::Exponential,
    }
}

pub fn apply_auto_crossfades_to_project(
    project: &mut Project,
    config: &AutoCrossfadeConfig,
    history: Option<&mut ArrangementHistory>,
) -> Result<Vec<AudioCrossfadeZone>, ArrangementErgonomicsError> {
    config.validate()?;
    let before = snapshot_project(project)?;
    let zones = detect_project_crossfades(project, config)?;
    let mut working = project.clone();

    for track in working.tracks.values_mut() {
        for clip in track.audio_clips.values_mut() {
            clip.fade_in_ticks = 0;
            clip.fade_out_ticks = 0;
        }
    }

    for zone in &zones {
        let dur = zone.duration_ticks();
        let fade_curve = to_audio_fade_curve(zone.curve);
        if let Some(track) = working.tracks.get_mut(&zone.track_id) {
            if let Some(out_clip) = track.audio_clips.get_mut(&zone.outgoing_clip_id) {
                out_clip.fade_out_ticks = dur.min(out_clip.duration.get());
                out_clip.fade_curve = fade_curve;
            }
            if let Some(in_clip) = track.audio_clips.get_mut(&zone.incoming_clip_id) {
                in_clip.fade_in_ticks = dur.min(in_clip.duration.get());
                in_clip.fade_curve = fade_curve;
            }
        }
    }

    let after = snapshot_project(&working)?;
    *project = working;

    if let Some(hist) = history {
        hist.push_record(ArrangementUndoRecord {
            label: "自动交叉淡化".to_string(),
            before,
            after,
        });
    }

    Ok(zones)
}

pub fn adjust_crossfade_boundary(
    zone: &mut AudioCrossfadeZone,
    clip_a_range: TickRange,
    clip_b_range: TickRange,
    new_start_tick: Tick,
    new_end_tick: Tick,
    center_bias: f64,
) -> Result<(), ArrangementErgonomicsError> {
    if !center_bias.is_finite() || !(MIN_CENTER_BIAS..=MAX_CENTER_BIAS).contains(&center_bias) {
        return Err(ArrangementErgonomicsError::InvalidCenterBias(format!(
            "{center_bias:.3}"
        )));
    }
    let overlap_start = clip_a_range.start().get().max(clip_b_range.start().get());
    let overlap_end = clip_a_range.end().get().min(clip_b_range.end().get());
    if overlap_start >= overlap_end {
        return Err(ArrangementErgonomicsError::InvalidFadePair {
            first: zone.outgoing_clip_id,
            second: zone.incoming_clip_id,
        });
    }
    let clamped_start = new_start_tick
        .get()
        .clamp(overlap_start, overlap_end.saturating_sub(1));
    let clamped_end = new_end_tick
        .get()
        .clamp(clamped_start.saturating_add(1), overlap_end);
    zone.start_tick = Tick::new(clamped_start);
    zone.end_tick = Tick::new(clamped_end);
    zone.center_bias = center_bias;
    Ok(())
}

pub fn apply_micro_crossfade_at_abutments(
    project: &mut Project,
    track_id: TrackId,
    config: &AutoCrossfadeConfig,
    history: Option<&mut ArrangementHistory>,
) -> Result<Vec<AudioCrossfadeZone>, ArrangementErgonomicsError> {
    config.validate()?;
    if !project.tracks.contains_key(&track_id) {
        return Err(ArrangementErgonomicsError::TrackNotFound(track_id));
    }

    let before = snapshot_project(project)?;
    let micro_ticks = ms_to_ticks(
        config.default_micro_fade_ms,
        project.timebase.bpm_milli().get(),
    );
    let half_micro = (micro_ticks / 2).max(1);

    let mut working = project.clone();
    let mut created_zones = Vec::new();

    if let Some(track) = working.tracks.get_mut(&track_id) {
        let mut order: Vec<(u64, u64, crate::id::AudioClipId)> = track
            .audio_clips
            .values()
            .map(|c| (c.start.get(), c.duration.get(), c.id))
            .collect();
        order.sort_by_key(|&(start, _, id)| (start, id.get()));

        for pair in order.windows(2) {
            let (a_start, a_dur, a_id) = pair[0];
            let (b_start, b_dur, b_id) = pair[1];
            let a_end = a_start.saturating_add(a_dur);
            if a_end.abs_diff(b_start) <= 1 {
                let fade_a = half_micro.min(a_dur / 2).max(1);
                let fade_b = half_micro.min(b_dur / 2).max(1);
                if let Some(clip_a) = track.audio_clips.get_mut(&a_id) {
                    clip_a.fade_out_ticks = fade_a;
                    clip_a.fade_curve = AudioFadeCurve::EqualPower;
                }
                if let Some(clip_b) = track.audio_clips.get_mut(&b_id) {
                    clip_b.fade_in_ticks = fade_b;
                    clip_b.fade_curve = AudioFadeCurve::EqualPower;
                }
                created_zones.push(AudioCrossfadeZone {
                    track_id,
                    outgoing_clip_id: a_id,
                    incoming_clip_id: b_id,
                    start_tick: Tick::new(a_end.saturating_sub(fade_a)),
                    end_tick: Tick::new(b_start.saturating_add(fade_b)),
                    curve: CrossfadeCurveKind::EqualPower,
                    tension: 0.0,
                    center_bias: 0.0,
                    is_micro_fade: true,
                });
            }
        }
    }

    let after = snapshot_project(&working)?;
    *project = working;

    if let Some(hist) = history {
        hist.push_record(ArrangementUndoRecord {
            label: "防咔哒微淡化".to_string(),
            before,
            after,
        });
    }

    Ok(created_zones)
}
